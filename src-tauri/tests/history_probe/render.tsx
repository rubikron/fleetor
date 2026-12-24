// The render probe behind `tests/history_row_renders.rs` (WP-27 S2; R8, R19).
//
// It imports the **real** `RunHistory` out of `ui/src/components/RunHistory.tsx`
// and renders it through React's own server renderer against synthetic past
// sessions. Nothing here knows what the markup looks like; every string the Rust
// test asserts on has to come out of the component.
//
// **This is not a JavaScript test runner and must not become one** (C24). It
// renders and prints; it asserts nothing — the same shape as
// `tests/pane_probe/render.tsx`.

import { renderToStaticMarkup } from "react-dom/server";
import { RunHistory } from "../../../ui/src/components/RunHistory";
import type { RunRecord } from "../../../ui/src/fleet/types";
import type { RunsView } from "../../../ui/src/fleet/useRuns";

/// A session that reopens.
const OPENS: RunRecord = {
  id: "2026-09-10T10-00-00Z-aaaa",
  label: "parser rewrite",
  target: "/work/logstat",
  started_ms: 1_789_000_000_000,
  ended_ms: 1_789_003_600_000,
  events: 40,
  messages: 12,
  tasks: 3,
  bytes: 46_618,
  transcripts: 5,
  sessions: "2026-09-10T10-00-00Z-aaaa",
  reopened: 0,
  state: "archived",
};

/// The fleet that is up, and the run the last launch left behind (D-099).
const RUNNING: RunRecord = { ...OPENS, id: "2026-09-10T12-00-00Z-dddd", sessions: "dddd", label: "live work", state: "running" };
const ARCHIVING: RunRecord = { ...OPENS, id: "2026-09-10T11-30-00Z-eeee", sessions: "eeee", label: "just left", state: "archiving" };
/// A reopen of OPENS: the same goal, one sitting older.
const OLDER: RunRecord = { ...OPENS, id: "2026-09-09T10-00-00Z-ffff", label: "parser rewrite, first sitting" };

/// A session one seat of which has lost its transcript since (R19).
const BLOCKED: RunRecord = {
  ...OPENS,
  id: "2026-09-10T11-00-00Z-bbbb",
  sessions: "bbbb",
  label: "flaky tests",
  cannot_reopen: "worker-2’s session is no longer on disk, so there is nothing to resume",
};

/// A session archived before sessions were recorded at all.
const LEGACY: RunRecord = {
  ...OPENS,
  id: "2026-09-01T09-00-00Z-cccc",
  label: "before sessions",
  sessions: undefined,
  cannot_reopen: "archived before sessions were recorded",
};

const view = (runs: RunRecord[]): RunsView => ({
  runs,
  error: null,
  refresh: () => {},
  rename: async () => {},
  remove: async () => {},
  save: async () => null,
  saved: null,
});

const noop = () => {};

process.stdout.write(
  JSON.stringify({
    // A reopened goal's second line, in the project and out of it.
    meta: renderToStaticMarkup(
      <RunHistory
        runs={view([{ ...OPENS, reopened: 1, landed: { into: "main", before: "a", after: "b", commits: 3, at_ms: 0 } }])}
        launching={false}
        project="/work/logstat"
        initialCounts={{ [OPENS.id]: { done: 9, open: 2, dropped: 0, receipts_passed: 9 } }}
        onOpen={noop}
        onShowFleet={noop}
        onReview={noop}
      />,
    ),
    one_goal: renderToStaticMarkup(
      <RunHistory runs={view([OPENS, OLDER])} launching={false} onOpen={noop} onShowFleet={noop} onReview={noop} />,
    ),
    elsewhere: renderToStaticMarkup(
      <RunHistory runs={view([OPENS])} launching={false} project="/work/other" onOpen={noop} onShowFleet={noop} onReview={noop} />,
    ),
    // One row that opens beside one that cannot.
    mixed: renderToStaticMarkup(
      <RunHistory runs={view([OPENS, BLOCKED])} launching={false} onOpen={noop} onShowFleet={noop} />,
    ),
    // One row in each state.
    states: renderToStaticMarkup(
      <RunHistory runs={view([RUNNING, ARCHIVING, OPENS])} launching={false} onOpen={noop} onShowFleet={noop} />,
    ),
    // Every row blocked, for different causes.
    nothing_opens: renderToStaticMarkup(
      <RunHistory runs={view([BLOCKED, LEGACY])} launching={false} onOpen={noop} onShowFleet={noop} />,
    ),
  }),
);
