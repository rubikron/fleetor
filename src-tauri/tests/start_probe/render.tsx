// The render probe behind `tests/start_panel_renders.rs` (WP-43, D-307). It mounts the real
// New fleet dialog in each state and prints the markup; it asserts nothing.

import { renderToStaticMarkup } from "react-dom/server";
import { NewFleetDialog, whyFor, type NewFleetDialogProps } from "../../../ui/src/components/NewFleet";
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
  repo: "ready",
  part: null,
  ...over,
});

const noop = () => {};
const pickers = { picks: {}, loading: false, setWorkerCount: noop, chooseHarness: noop, chooseModel: noop, recheck: noop, rechecking: false } as unknown as SeatPickers;
const dialog = (over: Partial<NewFleetDialogProps>) =>
  renderToStaticMarkup(
    <NewFleetDialog
      config={config({})}
      gate={GATE}
      pickers={pickers}
      setups={null}
      network={{ hosts: [], error: null, push: noop }}
      limits={{ spend_usd: 25, time_min: null, attempts: 3 }}
      onLimits={noop}
      folderError={null}
      errors={[]}
      launching={false}
      onChoose={noop}
      onNew={noop}
      onStart={noop}
      onClose={noop}
      {...over}
    />,
  );
const workers = (n: number): GateState => ({ ...GATE, seats: { orch: seat, workers: Array.from({ length: n }, () => seat) } });

process.stdout.write(
  JSON.stringify(
    {
      ready: dialog({}),
      dirty: dialog({ config: config({ dirty: 2 }) }),
      part: dialog({ config: config({ part: "apps/web" }) }),
      norepo: dialog({ config: config({ head: null, repo: "none" }) }),
      nocommit: dialog({ config: config({ head: null, repo: "empty", dirty: 3 }) }),
      advanced: dialog({ advanced: true, network: { hosts: ["docs.rs"], error: null, push: noop } }),
      nocli: dialog({ gate: GATE_NONE }),
      starting: dialog({ launching: true }),
      folderr: dialog({ folderError: "That folder isn't a git repository." }),
      nofolder: dialog({ config: config({ target_path: "", branch: "", head: null }) }),
      claude: dialog({ gate: GATE_CLAUDE, advanced: true }),
      four: dialog({ gate: workers(4) }),
      running: dialog({ running: 4 }),
      eight: dialog({ gate: workers(8) }),
      twenty: dialog({ gate: workers(20) }),
      why_kept: whyFor({ harness: "alpha-cli", model: null, why: "spread across your plans" }, seat) ?? "",
      why_changed: whyFor({ harness: "beta-cli", model: null, why: "spread across your plans" }, seat) ?? "",
      why_none: whyFor(undefined, seat) ?? "(none)",
    },
    null,
    2,
  ),
);
