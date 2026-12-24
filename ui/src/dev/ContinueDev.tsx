// `?dev=continue`: WP-46's Home on fixtures until S5's shell lands (launch contract).

import { useState } from "react";
import { ReturningHome } from "../components/ReturningHome";
import { LastRunCard } from "../components/LastRunCard";
import { buildDraft } from "../fleet/continueRun";
import type { RunsView } from "../fleet/useRuns";
import { CARD, COUNTS, PLAN, RUNS } from "./continueFixtures";

const params = new URLSearchParams(location.search);
if (params.get("theme") === "light") document.documentElement.dataset.theme = "light";

export default function ContinueDev() {
  const [runs, setRuns] = useState(RUNS);
  const [draft, setDraft] = useState<string | null>(null);
  const view: RunsView = {
    runs,
    error: null,
    refresh: () => {},
    rename: async () => {},
    remove: async (id) => setRuns((all) => all.filter((r) => r.id !== id)),
    save: async () => null,
    saved: null,
  };
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 32, paddingBottom: 48 }}>
      <ReturningHome
        runs={view}
        card={CARD}
        onContinue={() => setDraft(buildDraft(CARD))}
        onNewGoal={() => {}}
        onShowFleet={() => {}}
        onReview={() => {}}
        loadPlan={async () => PLAN}
        loadCounts={async () => COUNTS}
        initialDelete={params.get("delete") ?? undefined}
      />
      <div className="returning-home">
        <LastRunCard
          card={{ ...CARD, cannot_reopen: "worker-2’s session is no longer on disk, so there is nothing to resume" }}
          onContinue={() => {}}
          onNewGoal={() => {}}
          onShowFleet={() => {}}
        />
        <LastRunCard card={CARD} running onContinue={() => {}} onNewGoal={() => {}} onShowFleet={() => {}} />
      </div>
      {draft && (
        <pre className="returning-home" style={{ whiteSpace: "pre-wrap", border: "1px solid var(--aware)" }}>
          DRAFT · not sent{"\n\n"}
          {draft}
        </pre>
      )}
    </div>
  );
}
