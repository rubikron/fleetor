// Home for a returning operator (D-445): the last run leads, history follows,
// and a row opens with the same Continue as the card.

import { useEffect, useState } from "react";
import { deletePlan, runCounts } from "../fleet/api";
import type { DeletePlan, RunCard, RunCounts, RunRecord } from "../fleet/types";
import type { RunsView } from "../fleet/useRuns";
import { DeleteConfirm } from "./DeleteConfirm";
import { LastRunCard } from "./LastRunCard";

export interface ReturningHomeProps {
  runs: RunsView;
  /// The newest lineage's card; null while it loads.
  card: RunCard | null;
  launching?: boolean;
  /// Why the last launch brought no fleet up.
  error?: string | null;
  onContinue: (id: string) => void;
  onNewGoal: () => void;
  onShowFleet: () => void;
  onReview?: (id: string) => void;
  loadPlan?: (id: string) => Promise<DeletePlan>;
  loadCounts?: (ids: string[]) => Promise<Record<string, RunCounts>>;
  initialCounts?: Record<string, RunCounts>;
  /// Opens with this run's delete already asked (the dev page's screenshots).
  initialDelete?: string;
}

function rowDate(run: RunRecord): string {
  const ms = run.ended_ms ?? run.started_ms;
  return ms == null ? "" : new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function rowCounts(run: RunRecord, c?: RunCounts): string {
  if (!c) return "";
  return run.cannot_reopen ? `${c.done} done` : `${c.done} done · ${c.open} open`;
}

export function ReturningHome({
  runs,
  card,
  launching,
  error: launchError,
  onContinue,
  onNewGoal,
  onShowFleet,
  onReview,
  loadPlan = deletePlan,
  loadCounts = runCounts,
  initialCounts = {},
  initialDelete,
}: ReturningHomeProps) {
  const [deleting, setDeleting] = useState<RunRecord | null>(null);
  const [plan, setPlan] = useState<DeletePlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const running = runs.runs.some((r) => r.state === "running");
  const history = runs.runs.filter((r) => r.id !== card?.id && r.state !== "running");
  const [counts, setCounts] = useState<Record<string, RunCounts>>(initialCounts);
  const historyIds = history.map((r) => r.id).join(",");
  useEffect(() => {
    if (historyIds) loadCounts(historyIds.split(",")).then(setCounts, () => {});
  }, [historyIds, loadCounts]);

  const askDelete = (run: RunRecord) => {
    setDeleting(run);
    setPlan(null);
    setError(null);
    loadPlan(run.id).then(setPlan, (e) => setError(String(e)));
  };
  useEffect(() => {
    const run = initialDelete && runs.runs.find((r) => r.id === initialDelete);
    if (run) askDelete(run);
  }, [initialDelete]);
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
      {launchError && <p className="returning-home__error">{launchError}</p>}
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
                <span
                  className="history-row__title"
                  title={run.cannot_reopen ? "Its log and transcripts are intact." : undefined}
                >
                  {run.label || run.id}
                  {run.cannot_reopen && ` · can’t reopen: ${run.cannot_reopen}`}
                </span>
                <span className="history-row__meta mono">{rowDate(run)}</span>
                <span className="history-row__meta mono">{rowCounts(run, counts[run.id])}</span>
                <span className="history-row__actions">
                  <span className="history-row__quiet">
                    <button onClick={() => void runs.save(run.id)}>Export</button>
                    <button onClick={() => askDelete(run)}>Delete</button>
                  </span>
                  {!run.cannot_reopen && run.state === "archived" && (
                    <button className="last-run__btn" onClick={() => onContinue(run.id)} disabled={launching}>
                      Open
                    </button>
                  )}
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
