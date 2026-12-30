// Dev only: a stand-in for the hub's order acts, so the Order screen runs its real code
// on sample data. The format itself is `crates/fleetor-core/src/order_page.rs`.

import { emit } from "@tauri-apps/api/event";
import type { Amendment, OrderView } from "../order/types";

const code = (text?: string) => (text ? `\`${text}\`` : "");
const bullets = (list: string[] | undefined, empty: string) => (list?.length ? list.join("\n") : empty);

export function pageOf({ intent, body }: Pick<OrderView, "intent" | "body">): string {
  const limits = body.limits ?? {};
  const sections = {
    "Done when": intent.end_state ?? "",
    Check: code(body.check),
    Situation: body.situation ?? "",
    Assumptions: bullets(body.assumptions?.map((a) => `- ${a.text}${a.check ? `\n  - Check: ${code(a.check)}` : ""}`), "- "),
    Approach: [body.approach ?? "", (body.options ?? []).map((o) => `- [${o.chosen ? "x" : " "}] ${o.text}`).join("\n")].filter(Boolean).join("\n\n"),
    Blocks: bullets(
      body.blocks?.map((b, i) => `${i + 1}. ${b.outcome}${b.check ? `\n   - Check: ${code(b.check)}` : ""}${b.kill ? `\n   - Kill: ${b.kill}` : ""}`),
      "1. ",
    ),
    "Predicted result": body.predicted ?? "",
    Limits: `- Spend: ${limits.spend_usd != null ? `$${limits.spend_usd}` : ""}\n- Time: ${limits.time_min != null ? `${limits.time_min} min` : ""}\n- Attempts: ${limits.attempts != null ? `${limits.attempts} per block` : ""}`,
    "What needs you": bullets(body.triggers?.map((t) => `- ${t}`), "- "),
  };
  return `# ${intent.purpose ?? ""}${Object.entries(sections).map(([name, text]) => `\n\n## ${name}\n\n${text}`).join("")}\n`;
}

const NAMES = ["Done when", "Check", "Situation", "Assumptions", "Approach", "Blocks", "Predicted result", "Limits", "What needs you"];

type Act = { action: string; revision?: number; text?: string; end_state?: string; n?: number; accept?: boolean };

/// Reads back only what the screen shows outside the page: the title, "Done when" and the check.
export class SampleHub {
  constructor(private view: OrderView) {}

  act(a: Act): OrderView {
    const v = this.view;
    switch (a.action) {
      case "edit": {
        if (a.revision !== v.revision) throw "the order changed since this page was read";
        const lines = a.text!.split("\n");
        const odd = lines.findIndex((l) => /^## /.test(l) && !NAMES.includes(l.slice(3).trim()));
        if (odd >= 0) throw `line ${odd + 1}: \`${lines[odd]}\` is not a section, and \`## ${NAMES.find((name) => !lines.includes(`## ${name}`)) ?? "?"}\` is missing`;
        const gone = NAMES.find((name) => !lines.includes(`## ${name}`));
        if (gone) throw `line ${lines.length - 1}: the \`## ${gone}\` heading is missing. Put it back; it can be empty`;
        const part = (name: string) => a.text!.split(`\n## ${name}\n`)[1].split("\n## ")[0].trim();
        const next = {
          ...v,
          page: a.text!,
          intent: { purpose: lines[0].slice(1).trim() || null, end_state: part("Done when") || null },
          body: { ...v.body, check: part("Check").replace(/^`|`$/g, "") || undefined },
        };
        if (v.status !== "approved") return this.put({ ...next, draft: (v.draft ?? 0) + 1 });
        return this.put({ ...next, amendments: [...v.amendments, this.amendment({ from: "operator", note: "The operator changed the order.", status: "accepted" })] });
      }
      case "intent":
        return this.fresh({ intent: { ...v.intent, end_state: a.end_state ?? null } });
      case "approve":
        return this.put({ ...v, status: "approved", approved: { draft: v.draft ?? 1, at: Date.now() } });
      case "decide": {
        const chosen = v.amendments.find((x) => x.n === a.n);
        return this.fresh({
          body: (a.accept && chosen?.body) || v.body,
          amendments: v.amendments.map((x) => (x.n === a.n ? { ...x, status: a.accept ? "accepted" : "rejected" } : x)),
        });
      }
      case "shelve":
        return this.put({ ...v, status: "shelved" });
    }
    return v;
  }

  /// What orch would do: a new draft, or an amendment once approved.
  orch(): void {
    const v = this.view;
    const body = { ...v.body, situation: `${v.body.situation ?? ""}\n\norch read the repo again at ${new Date().toLocaleTimeString()}.`.trim() };
    if (v.status !== "approved") this.fresh({ body, draft: (v.draft ?? 0) + 1 });
    else this.put({ ...v, amendments: [...v.amendments, this.amendment({ from: "orch", seats: ["worker-2"], note: "The situation changed.", body })] });
    void emit("fleet://event", { type: "order-drafted" });
  }

  private amendment(a: Partial<Amendment>): Amendment {
    const n = Math.max(0, ...this.view.amendments.map((x) => x.n)) + 1;
    return { n, from: "orch", seats: [], note: "", status: "pending", at: Date.now(), body: null, intent: null, ...a };
  }

  private fresh(patch: Partial<OrderView>): OrderView {
    const next = { ...this.view, ...patch };
    return this.put({ ...next, page: pageOf(next) });
  }

  private put(next: OrderView): OrderView {
    this.view = { ...next, revision: this.view.revision + 1 };
    return this.view;
  }
}
