// The Fleet view's sample runs (D-499): the design's own run (docs/notes/design/live-fleet/run.js)
// replayed as real events, and small ones for 3 and 20 workers and for before the first task.

import { readFileSync } from "node:fs";

const RUN = new Function(`${readFileSync(new URL("../../docs/notes/design/live-fleet/run.js", import.meta.url), "utf8")}; return RUN;`)();
const LINEAGE = "fleet-sample";
const HARNESS: Record<string, string> = { "Claude Code": "claude", codex: "codex", opencode: "opencode" };

function builder(start: number) {
  let seq = 0;
  let task = 0;
  let chainSeq = 0;
  const feed: any[] = [];
  const chain: any[] = [];
  const stamps: any[] = [];
  const sent: any[] = [];
  const stageGit: any[] = [];
  const attention: any[] = [];
  const at = (t: number) => start + Math.round(t * 1000);
  const event = (t: number, e: Record<string, unknown>) => {
    feed.push({ seq: ++seq, ...e });
    if (e.type === "message") sent.push({ seq, at: at(t), from: e.from, to: e.to });
    else stamps.push({ seq, at: at(t) });
  };
  const entry = (t: number, number: number, from: string, e: unknown) =>
    chain.push({ seq: ++chainSeq, type: "chain", task: number, from, at: at(t), run: LINEAGE, lineage: LINEAGE, entry: e });
  const api = {
    set: () => ({ start, feed, chain: chain.sort((a, b) => a.at - b.at || a.seq - b.seq).map((e, i) => ({ ...e, seq: i + 1 })), stageGit, activity: { attention, messages: sent, stamps } }),
    seat: (t: number, pane: string, harness: string) => {
      event(t, { type: "pane-state", pane, from: "dead", to: "spawning", harness });
      api.word(t, pane, "idle");
    },
    add: (t: number, pane: string, harness: string, reason: string) => {
      event(t, { type: "seat-added", pane, requested_by: "orch", reason, harness });
      api.seat(t, pane, harness);
    },
    mark: (t: number, e: Record<string, unknown>) => event(t, e),
    word: (t: number, pane: string, word: string) => attention.push({ ts: at(t), pane, word }),
    msg: (t: number, from: string, to: string, body: string, panes: string[]) => {
      if (to !== "all") return event(t, { type: "message", id: `m${seq}`, from, to, body, accepted: to !== "operator" });
      const group = `g${seq}`;
      for (const pane of panes.filter((p) => p !== from)) event(t, { type: "message", id: `m${seq}`, from, to: pane, body, group, accepted: true });
    },
    open: (t: number, from: string, kind: "goal" | "task", outcome: string, parent?: number, end?: string) => {
      entry(t, ++task, from, { entry: "opened", block: { kind, outcome, technical: [], vision: end ? [end] : [], parent } });
      return task;
    },
    take: (t: number, number: number, from: string, files: string[]) => {
      entry(t, number, from, { entry: "taken-up", files });
      api.word(t, from, "working");
    },
    drop: (t: number, number: number, from: string) => entry(t, number, from, { entry: "removed", reason: "no longer fits" }),
    check: (t: number, number: number, from: string, check: string, code: number, commit: string) =>
      entry(t, number, from, { entry: "receipt", check, status: `exit ${code}`, commit, accepted: code === 0 }),
    merge: (t: number, commit: string) => stageGit.push({ commit, known: true, in_integration: true, in_trunk: false, integration_at: at(t) }),
  };
  return api;
}

function sample(now: number) {
  const b = builder(now - RUN.length * 1000);
  const boot = ["orch", ...Array.from({ length: 8 }, (_, i) => `worker-${i + 1}`)];
  const panes = [...boot];
  for (const pane of boot) b.seat(0, pane, HARNESS[RUN.harness[pane]]);
  const who = (n: string) => (n === "user" ? "operator" : n);

  const goal = b.open(0.5, "operator", "goal", RUN.goal);
  const number = new Map<number, number>();
  const taskOf = (id: number) => RUN.tasks.find((t: any) => t.id === id) ?? RUN.events.find((e: any) => e.k === "add" && e.task.id === id).task;
  // orch's six parts; a later task is posted by the worker holding its part.
  RUN.parts.forEach((p: any, i: number) => number.set(i + 1, b.open(2.3 + i / 100, "orch", "task", p.name, goal, p.end)));
  b.mark(4, { type: "order-approved", draft: 1, from: "operator", at: 0 });
  const post = (t: number, id: number, by: string) => number.set(id, b.open(t, by, "task", taskOf(id).name, goal));
  const merged = new Map<number, string>();
  const claimer = new Map<number, string>();
  for (const e of RUN.events as any[]) {
    if (e.k === "msg") {
      const text = e.answer === "privacy" ? RUN.privacy.confirm[0] : e.reply ? RUN.privacy.confirm[1] : e.text;
      b.msg(e.t, who(e.from), who(e.to), text, panes);
    } else if (e.k === "claim") {
      claimer.set(e.task, e.who);
      if (e.task === 7) post(e.t - 0.1, 7, "worker-1");
      if (e.task === 8) post(e.t - 0.1, 8, "worker-3");
      // The email's claim declares the shared model, as the design's "Same file" says.
      b.take(e.t, number.get(e.task)!, e.who, e.task === 4 ? [...taskOf(4).files, "models/order.ts"] : taskOf(e.task).files);
    } else if (e.k === "add") {
      const by = { 9: "worker-1", 10: "worker-6", 11: "worker-8", 12: "worker-8", 13: "worker-4", 14: "worker-2" }[e.task.id as 9]!;
      // Posted while the poster still holds its part.
      post(e.task.id <= 10 ? e.t - 0.1 : e.t, e.task.id, by);
    } else if (e.k === "drop") {
      b.drop(e.t, number.get(e.task)!, e.who);
    } else if (e.k === "check" && e.task) {
      b.check(e.t, number.get(e.task)!, e.who, e.cmd, e.code, e.commit);
      if (!e.code) merged.set(e.task, e.commit);
    } else if (e.k === "merge") {
      b.merge(e.t, merged.get(e.task)!);
      b.word(e.t, claimer.get(e.task)!, "idle");
    } else if (e.k === "join") {
      panes.push(e.who);
      b.add(e.t, e.who, HARNESS[RUN.harness[e.who]], e.who === "worker-9" ? "worker-3 asked for bank retries" : "to help worker-4 with the email");
    } else if (e.k === "handoff") {
      b.mark(e.t, { type: "handoff", id: "h1", from: "orch", built: "Guest checkout", evidence: ["npm run test:checkout"] });
    }
  }
  return { ...b.set(), seats: boot, title: RUN.title, project: "online-shop" };
}

/// `n` workers over `parts` parts, each at a different stage, talking in pairs.
function sized(now: number, n: number, parts: number) {
  const b = builder(now - 90_000);
  const boot = ["orch", ...Array.from({ length: n }, (_, i) => `worker-${i + 1}`)];
  const harness = ["claude", "codex", "opencode"];
  boot.forEach((pane, i) => b.seat(0, pane, harness[i % 3]));
  const goal = b.open(1, "operator", "goal", "Ship the billing export with retries, a dead-letter table and a page for each");
  const names = [
    "Invoice PDF endpoint", "Export button on the invoice page", "Webhook retry schedule", "Dead-letter table", "Load test the export path", "Audit log for downloads",
    "Rate limit the export route", "Email a copy to the customer", "Archive exports after ninety days", "Localise amounts and dates", "Metrics for failed deliveries", "Docs for the export API",
  ];
  const roots = names.slice(0, parts).map((name, i) => b.open(2 + i / 100, "orch", "task", name, goal));
  for (let i = 0; i < n; i++) {
    const pane = `worker-${i + 1}`;
    const root = roots[i % parts];
    const number = i < parts ? root : b.open(5 + i / 10, `worker-${(i % parts) + 1}`, "task", `${names[i % parts]}, piece ${Math.floor(i / parts) + 1}`, goal);
    b.take(6 + i / 10, number, pane, [`src/part${i % parts}/file${i}.rs`]);
    if (i % 4 === 1) {
      const commit = `aa${String(1000 + i)}`;
      b.check(40 + i / 10, number, pane, "cargo test -p billing", 0, commit);
      if (i % 8 === 1) b.merge(50 + i / 10, commit);
    }
    if (i % 7 === 3) b.check(60 + i / 10, number, pane, "npm test -- export", 1, `bb${String(1000 + i)}`);
  }
  for (let i = 0; i + 1 < n; i += 2) b.msg(70 + i / 10, `worker-${i + 1}`, `worker-${i + 2}`, "I changed the shared type. Pull my commit before you build on it.", boot);
  b.msg(88.2, "worker-1", `worker-${n}`, "Can you take the empty-invoice case?", boot);
  b.msg(89, `worker-${Math.min(n, 3)}`, "orch", "The retry table is in place.", boot);
  return { ...b.set(), seats: boot, title: "Billing export", project: "ledgerline" };
}

/// A fleet with a goal stated and no task yet.
function early(now: number) {
  const b = builder(now - 8000);
  const boot = ["orch", "worker-1", "worker-2", "worker-3"];
  boot.forEach((pane) => b.seat(0, pane, "claude"));
  b.msg(2, "operator", "orch", RUN.goal, boot);
  return { ...b.set(), seats: boot, title: "Guest checkout", project: "online-shop" };
}

export const fleetSets = (now: number) => ({
  sample: sample(now),
  w3: sized(now, 3, 3),
  w20: sized(now, 20, 12),
  early: early(now),
});
