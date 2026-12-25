// The render probe behind `tests/palette_renders.rs` (D-460). Renders the real
// palette on built commands and prints; it asserts nothing (C24).

import { renderToStaticMarkup } from "react-dom/server";
import { CommandPalette, matchCommands } from "../../../ui/src/shell/CommandPalette";
import { paletteCommands, type PaletteContext } from "../../../ui/src/shell/paletteCommands";
import type { RunRecord } from "../../../ui/src/fleet/types";

const noop = () => {};
const run = (id: string, label: string, state: RunRecord["state"], sessions = id) =>
  ({ id, label, state, sessions, target: "billing", started_ms: 1 }) as unknown as RunRecord;
const calls: string[] = [];
const ctx = (over: Partial<PaletteContext> = {}): PaletteContext => ({
  runs: [run("a2", "billing — Invoices download as PDF", "running", "A"), run("a1", "billing — Invoices download as PDF", "archived", "A"), run("c1", "billing — Webhook retries back off", "archived", "C")],
  roster: ["orch", "worker-1"],
  sbOff: false,
  rpOff: true,
  theme: "dark",
  go: (v) => calls.push(`go:${v}`),
  openReview: (r) => calls.push(`review:${r.id}`),
  openSeat: (p) => calls.push(`seat:${p}`),
  panelTab: (t) => calls.push(`panel:${t}`),
  stripTab: (t) => calls.push(`strip:${t}`),
  newFleet: () => calls.push("new-fleet"),
  askStop: () => calls.push("ask-stop"),
  toggleSidebar: () => calls.push("sidebar"),
  togglePanel: () => calls.push("panel"),
  toggleTheme: () => calls.push("theme"),
  ...over,
});
const cmds = paletteCommands(ctx());
for (const c of cmds) c.run();
const idle = paletteCommands(ctx({ runs: [], roster: [], askStop: undefined }));
const draw = (q: string) => renderToStaticMarkup(<CommandPalette commands={cmds} onClose={noop} initialQuery={q} />);

process.stdout.write(
  JSON.stringify({
    labels: cmds.map((c) => `${c.label} | ${c.hint ?? ""}`),
    calls,
    idle: idle.map((c) => c.label),
    match_words: matchCommands(cmds, "side hide").map((c) => c.label),
    match_case: matchCommands(cmds, "WEBHOOK").map((c) => c.label),
    open: draw(""),
    filtered: draw("feed"),
    none: draw("zzz"),
  }),
);
