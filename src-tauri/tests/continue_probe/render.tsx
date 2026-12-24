// The render probe behind `tests/continue_renders.rs` (WP-46). Renders the real
// components on the dev fixtures and prints; it asserts nothing (C24).

import { renderToStaticMarkup } from "react-dom/server";
import { DeleteSheet } from "../../../ui/src/components/DeleteSheet";
import { LastRunCard } from "../../../ui/src/components/LastRunCard";
import { ReturningHome } from "../../../ui/src/components/ReturningHome";
import { buildDraft } from "../../../ui/src/fleet/continueRun";
import type { RunsView } from "../../../ui/src/fleet/useRuns";
import { CARD, PLAN, RUNS } from "../../../ui/src/dev/continueFixtures";

const noop = () => {};
const view: RunsView = {
  runs: RUNS,
  error: null,
  refresh: noop,
  rename: async () => {},
  remove: async () => {},
  save: async () => null,
  saved: null,
};
const card = (over = {}, running = false) =>
  renderToStaticMarkup(
    <LastRunCard card={{ ...CARD, ...over }} running={running} onContinue={noop} onNewGoal={noop} onShowFleet={noop} />,
  );

process.stdout.write(
  JSON.stringify({
    card: card(),
    with_review: renderToStaticMarkup(
      <LastRunCard card={CARD} onContinue={noop} onNewGoal={noop} onShowFleet={noop} onReview={noop} />,
    ),
    blocked: card({ cannot_reopen: "worker-2’s session is no longer on disk, so there is nothing to resume" }),
    running: card({}, true),
    home: renderToStaticMarkup(
      <ReturningHome runs={view} card={CARD} onContinue={noop} onNewGoal={noop} onShowFleet={noop} />,
    ),
    sheet: renderToStaticMarkup(<DeleteSheet label="Fuzz" plan={PLAN} onCancel={noop} onConfirm={noop} />),
    sheet_nothing_kept: renderToStaticMarkup(
      <DeleteSheet label="Fuzz" plan={{ ...PLAN, kept: [] }} onCancel={noop} onConfirm={noop} />,
    ),
    draft: buildDraft(CARD),
    draft_bare: buildDraft({ ...CARD, open_tasks: [], findings: [] }),
  }),
);
