// Home for a returning operator (D-445): the last run leads, history follows,
// and a row opens with the same Continue as the card.

import { useEffect, useState } from "react";
import { deletePlan, landPreview, runCounts } from "../fleet/api";
import type { LandState } from "../fleet/review";
import type { DeletePlan, RunCard, RunCounts, RunRecord } from "../fleet/types";
import { goalKey, latestPerGoal } from "../lib/goals";
import { goalTitle, seatLabel } from "../lib/names";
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
  loadLand?: (id: string) => Promise<LandState>;
  initialCounts?: Record<string, RunCounts>;
  /// Opens with this run's delete already asked (the dev page's screenshots).
  initialDelete?: string;
}

function rowDate(run: RunRecord): string {
  const ms = run.ended_ms ?? run.started_ms;
  return ms == null ? "" : new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

const rowTitle = (run: RunRecord) => goalTitle(run.label, run.target) || run.id;

/// Counts that are zero say nothing, so they are left out.
function rowCounts(run: RunRecord, c?: RunCounts): string {
  return [
    c?.done ? `${c.done} done` : null,
    c?.open && !run.cannot_reopen ? `${c.open} open` : null,
    run.landed ? "landed" : null,
    run.cannot_reopen ? "can’t reopen" : null,
  ]
    .filter(Boolean)
    .join(" · ");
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
  loadLand = landPreview,
  initialCounts = {},
  initialDelete,
}: ReturningHomeProps) {
  const [deleting, setDeleting] = useState<RunRecord | null>(null);
  const [plan, setPlan] = useState<DeletePlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const live = runs.runs.find((r) => r.state === "running");
  const running = live !== undefined;
  const cardRun = runs.runs.find((r) => r.id === card?.id);
  const cardGoal = cardRun ? goalKey(cardRun) : card?.id;
  const history = latestPerGoal(runs.runs.filter((r) => r.state !== "running")).filter((r) => goalKey(r) !== cardGoal);
  const [counts, setCounts] = useState<Record<string, RunCounts>>(initialCounts);
  const historyIds = history.map((r) => r.id).join(",");
  useEffect(() => {
    if (historyIds) loadCounts(historyIds.split(",")).then(setCounts, () => {});
  }, [historyIds, loadCounts]);

  const [unlanded, setUnlanded] = useState(0);
  const landable = card && !running ? card.id : null;
  useEffect(() => {
    setUnlanded(0);
    if (landable)
      loadLand(landable).then((l) => setUnlanded(l.state === "ready" ? l.commits.length : 0), () => {});
  }, [landable, loadLand]);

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
  const confirmFor = (run: { id: string; label?: string; target?: string | null }) => (
    <DeleteConfirm
      label={goalTitle(run.label ?? "", run.target) || run.id}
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

  const orch = card?.seats.find((s) => s.pane === "orch");

  return (
    <>
    <div className="returning-home">
      {launchError && <p className="returning-home__error">{launchError}</p>}
      {card && (
        <LastRunCard
          card={card}
          running={running}
          since={live?.started_ms}
          launching={launching}
          unlanded={unlanded}
          onContinue={() => onContinue(card.id)}
          onNewGoal={onNewGoal}
          onShowFleet={onShowFleet}
          onReview={onReview ? () => onReview(card.id) : undefined}
        />
      )}
      {history.length > 0 && (
        <section className="returning-home__history" aria-label="History">
          <h3>Other goals</h3>
          <ul>
            {history.map((run) =>
              deleting?.id === run.id ? (
                <li key={run.id} className="history-row history-row--confirm">
                  {confirmFor(run)}
                </li>
              ) : (
              <li key={run.id} className={`history-row${run.cannot_reopen ? " history-row--closed" : ""}`}>
                <span
                  className="history-row__title"
                  title={rowTitle(run)}
                >
                  {rowTitle(run)}
                </span>
                <span className="history-row__meta mono">{rowDate(run)}</span>
                <span
                  className="history-row__meta mono"
                  title={run.cannot_reopen ? `Can’t reopen: ${run.cannot_reopen}. Its log and transcripts are intact.` : undefined}
                >
                  {rowCounts(run, counts[run.id])}
                </span>
                <span className="history-row__actions">
                  <span className="history-row__quiet">
                    <button onClick={() => void runs.save(run.id)}>Export</button>
                    <button onClick={() => askDelete(run)}>Delete</button>
                  </span>
                  {!run.cannot_reopen && run.state === "archived" && (
                    <button className="btn" onClick={() => onContinue(run.id)} disabled={launching}>
                      Open
                    </button>
                  )}
                </span>
              </li>
              ),
            )}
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
    {card && !running && (
      <div className="chat-input home-composer">
        <div className="chat-input__frame">
          <p className="home-composer__ph">{card.cannot_reopen ? "Start a new goal." : "Continue this goal to reopen the fleet with a draft here."}</p>
          <div className="chat-input__row">
            <span className="chat-input__seat">{["orch", seatLabel(orch?.harness, orch?.model)].filter(Boolean).join(" · ")}</span>
            <button type="button" className="chat-input__send" disabled aria-label="Send">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
                <path d="M8 13V3M4 7l4-4 4 4" />
              </svg>
            </button>
          </div>
        </div>
      </div>
    )}
    </>
  );
}
