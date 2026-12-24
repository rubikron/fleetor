// Home for a returning operator (D-445): the last run leads, history follows,
// and a row opens with the same Continue as the card.

import { useState } from "react";
import { deletePlan } from "../fleet/api";
import type { DeletePlan, RunCard, RunRecord } from "../fleet/types";
import type { RunsView } from "../fleet/useRuns";
import { DeleteConfirm } from "./DeleteConfirm";
import { LastRunCard } from "./LastRunCard";

export interface ReturningHomeProps {
  runs: RunsView;
  /// The newest lineage's card; null while it loads.
  card: RunCard | null;
  launching?: boolean;
  onContinue: (id: string) => void;
  onNewGoal: () => void;
  onShowFleet: () => void;
  onReview?: (id: string) => void;
  loadPlan?: (id: string) => Promise<DeletePlan>;
}

function rowDate(run: RunRecord): string {
  const ms = run.ended_ms ?? run.started_ms;
  return ms == null ? "" : new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function ReturningHome({
  runs,
  card,
  launching,
  onContinue,
  onNewGoal,
  onShowFleet,
  onReview,
  loadPlan = deletePlan,
}: ReturningHomeProps) {
  const [deleting, setDeleting] = useState<RunRecord | null>(null);
  const [plan, setPlan] = useState<DeletePlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const running = runs.runs.some((r) => r.state === "running");
  const history = runs.runs.filter((r) => r.id !== card?.id && r.state !== "running");

  const askDelete = (run: RunRecord) => {
    setDeleting(run);
    setPlan(null);
    setError(null);
    loadPlan(run.id).then(setPlan, (e) => setError(String(e)));
  };
  const confirmFor = (run: { id: string; label?: string }) => (
    <DeleteConfirm
      label={run.label || run.id}
      plan={plan}
      error={error}
      busy={busy}
      onCancel={() => setDeleting(null)}
      onConfirm={(take) => void confirm(take)}
    />
  );
  const confirm = async (take: boolean) => {
    if (!deleting) return;
    setBusy(true);
    try {
      await runs.remove(deleting.id, take);
      setDeleting(null);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="returning-home">
      {card && (
        <LastRunCard
          card={card}
          running={running}
          launching={launching}
          onContinue={() => onContinue(card.id)}
          onNewGoal={onNewGoal}
          onShowFleet={onShowFleet}
          onReview={onReview ? () => onReview(card.id) : undefined}
        />
      )}
      {history.length > 0 && (
        <section className="returning-home__history" aria-label="History">
          <h3>History</h3>
          <ul>
            {history.map((run) => (
              deleting?.id === run.id ? (
                <li key={run.id} className="history-row history-row--confirm">
                  {confirmFor(run)}
                </li>
              ) : (
              <li key={run.id} className={`history-row${run.cannot_reopen ? " history-row--closed" : ""}`}>
                <span className="history-row__title">
                  {run.label || run.id}
                  {run.cannot_reopen && (
                    <small>can’t reopen: {run.cannot_reopen}. Its log and transcripts are intact.</small>
                  )}
                </span>
                <span className="history-row__meta mono">{rowDate(run)}</span>
                <span className="history-row__meta mono">{run.reopened > 0 ? `reopened ${run.reopened}×` : ""}</span>
                <span className="history-row__actions">
                  {!run.cannot_reopen && run.state === "archived" && (
                    <button onClick={() => onContinue(run.id)} disabled={launching}>
                      Open
                    </button>
                  )}
                  <button onClick={() => void runs.save(run.id)}>Export</button>
                  <button onClick={() => askDelete(run)}>Delete</button>
                </span>
              </li>
              )
            ))}
          </ul>
        </section>
      )}
      {card && !running && deleting?.id === card.id && confirmFor(card)}
      {card && !running && deleting?.id !== card.id && (
        <p className="returning-home__delete-last">
          <button onClick={() => askDelete(runs.runs.find((r) => r.id === card.id) ?? ({ id: card.id, label: card.label } as RunRecord))}>
            Delete the last run
          </button>
        </p>
      )}
    </div>
  );
}
