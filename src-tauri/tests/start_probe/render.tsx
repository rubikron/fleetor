// The render probe behind `tests/start_panel_renders.rs` (WP-43, D-360, D-362). It mounts
// the real `StartPanel` in each first-screen state and prints the markup; it asserts nothing.

import { renderToStaticMarkup } from "react-dom/server";
import { FleetSheet, StartPanel, whyFor, type StartPanelProps } from "../../../ui/src/components/Homepage";
import type { SeatPickers } from "../../../ui/src/ui/useSeatPickers";
import type { FleetConfig, GateState, HarnessOffer } from "../../../ui/src/fleet/types";

const RUNNABLE: HarnessOffer = {
  name: "alpha-cli",
  invoked: "alpha-cli",
  status: "logged-in",
  account: "Pro Plan",
  reason: null,
  caveat: null,
  guidance: null,
  version: "4.2.0",
  provider: "alpha-cloud",
  models: [],
  readings_agree: true,
  orchestrator: true,
  resolved: null,
};
const MISSING: HarnessOffer = {
  ...RUNNABLE,
  name: "eta-cli",
  invoked: "eta-cli",
  status: "not-installed",
  account: null,
  reason: "`eta-cli` is not on the PATH this app was launched with.",
};

const seat = { harness: RUNNABLE.name, model: null };
const GATE: GateState = {
  harnesses: [RUNNABLE],
  seats: { orch: seat, workers: [seat, seat, seat, null] },
  verdict: { refusals: [], cost: [], fallbacks: [], plan_seats: null },
  harnesses_with_a_login: [RUNNABLE.name],
  from_spec: false,
};
const GATE_NONE: GateState = {
  ...GATE,
  harnesses: [MISSING],
  seats: { orch: { harness: MISSING.name, model: null }, workers: [{ harness: MISSING.name, model: null }] },
  harnesses_with_a_login: [],
};

const CLAUDE: HarnessOffer = { ...RUNNABLE, name: "claude-code", invoked: "claude" };
const claudeSeat = { harness: "claude-code", model: null };
const GATE_CLAUDE: GateState = {
  ...GATE,
  harnesses: [CLAUDE],
  seats: { orch: claudeSeat, workers: [claudeSeat] },
  harnesses_with_a_login: ["claude-code"],
};

const config = (over: Partial<FleetConfig>): FleetConfig => ({
  target: "my-repo",
  target_path: "/Users/someone/code/my-repo",
  branch: "main",
  lead_model: "",
  gate: "",
  dirty: 0,
  head: "a3f9c21",
  ...over,
});

const noop = () => {};
const panel = (over: Partial<StartPanelProps>) =>
  renderToStaticMarkup(
    <StartPanel
      config={null}
      gate={GATE}
      loading={false}
      launching={false}
      errors={[]}
      onChoose={noop}
      onNew={noop}
      onChange={noop}
      onStart={noop}
      onRecheck={noop}
      rechecking={false}
      {...over}
    />,
  );

const pickers = { picks: {}, setWorkerCount: noop, chooseHarness: noop, chooseModel: noop, recheck: noop, rechecking: false } as unknown as SeatPickers;
const sheet = (workers: number) =>
  renderToStaticMarkup(
    <FleetSheet
      gate={{ ...GATE, seats: { orch: seat, workers: Array.from({ length: workers }, () => seat) } }}
      network={{ hosts: [], error: null, push: noop }}
      pickers={pickers}
      setups={null}
      onClose={noop}
    />,
  );

process.stdout.write(
  JSON.stringify(
    {
      no_folder: panel({ config: config({ target_path: "", branch: "" }) }),
      ready: panel({ config: config({}) }),
      dirty: panel({ config: config({ dirty: 2 }) }),
      none_installed: panel({ config: config({}), gate: GATE_NONE }),
      claude: panel({ config: config({}), gate: GATE_CLAUDE }),
      with_sheet: panel({ config: config({}), sheet: <section className="probe-sheet">seats</section> }),
      why_kept: whyFor({ harness: "alpha-cli", model: null, why: "spread across your plans" }, seat) ?? "",
      why_changed: whyFor({ harness: "beta-cli", model: null, why: "spread across your plans" }, seat) ?? "",
      why_none: whyFor(undefined, seat) ?? "(none)",
      sheet_four: sheet(4),
      sheet_eight: sheet(8),
    },
    null,
    2,
  ),
);
