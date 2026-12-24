// The render probe behind `tests/continue_renders.rs` (WP-46). Renders the real
// components on the dev fixtures and prints; it asserts nothing (C24).

import { renderToStaticMarkup } from "react-dom/server";
import { DeleteConfirm } from "../../../ui/src/components/DeleteConfirm";
import { LastRunCard } from "../../../ui/src/components/LastRunCard";
import { ReturningHome } from "../../../ui/src/components/ReturningHome";
import { buildDraft, continueRun } from "../../../ui/src/fleet/continueRun";
import type { RunsView } from "../../../ui/src/fleet/useRuns";
import { CARD, COUNTS, PLAN, RUNS } from "../../../ui/src/dev/continueFixtures";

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
const unlanded = renderToStaticMarkup(
  <LastRunCard card={CARD} unlanded={6} onContinue={noop} onNewGoal={noop} onShowFleet={noop} onReview={noop} />,
);

async function continued(opened: boolean | void, cardFails = false) {
  const steps: string[] = [];
  await continueRun("r", {
    card: async () => {
      steps.push("card");
      if (cardFails) throw new Error("gone");
      return CARD;
    },
    open: async () => {
      steps.push("open");
      return opened;
    },
    setDraft: () => steps.push("draft"),
  });
  return steps;
}

void Promise.all([continued(true), continued(false), continued(true, true)]).then(([ok, refused, noCard]) =>
  process.stdout.write(
  JSON.stringify({
    continue_ok: ok,
    continue_refused: refused,
    continue_no_card: noCard,
    card: card(),
    with_review: renderToStaticMarkup(
      <LastRunCard card={CARD} onContinue={noop} onNewGoal={noop} onShowFleet={noop} onReview={noop} />,
    ),
    blocked: card({ cannot_reopen: "worker-2’s session is no longer on disk, so there is nothing to resume" }),
    running: card({}, true),
    unlanded,
    home: renderToStaticMarkup(
      <ReturningHome
        runs={view}
        card={CARD}
        initialCounts={COUNTS}
        onContinue={noop}
        onNewGoal={noop}
        onShowFleet={noop}
      />,
    ),
    confirm: renderToStaticMarkup(<DeleteConfirm label="Fuzz" plan={PLAN} onCancel={noop} onConfirm={noop} />),
    confirm_nothing_kept: renderToStaticMarkup(
      <DeleteConfirm label="Fuzz" plan={{ ...PLAN, kept: [] }} onCancel={noop} onConfirm={noop} />,
    ),
    draft: buildDraft(CARD),
    draft_bare: buildDraft({ ...CARD, open_tasks: [], findings: [] }),
  }),
),
);
