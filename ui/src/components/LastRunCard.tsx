// Home's last-run card (D-445), drawn to S1's hi-fi (D-305): the newest lineage,
// its handoff, and Continue.

import type { RunCard } from "../fleet/types";

const HARNESS: Record<string, string> = { "claude-code": "Claude Code" };

function when(ms?: number | null): string | null {
  if (ms == null) return null;
  return new Date(ms).toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
}

function sitting(card: RunCard): string | null {
  if (card.started_ms == null || card.ended_ms == null) return null;
  const minutes = Math.max(0, Math.round((card.ended_ms - card.started_ms) / 60_000));
  const h = Math.floor(minutes / 60);
  return h > 0 ? `${h} h ${minutes % 60} m` : `${minutes} m`;
}

export interface LastRunCardProps {
  card: RunCard;
  /// A fleet is up: the card only points at it.
  running?: boolean;
  launching?: boolean;
  onContinue: () => void;
  onNewGoal: () => void;
  onShowFleet: () => void;
  /// Present once S6 can build a review for this run.
  onReview?: () => void;
}

export function LastRunCard({ card, running, launching, onContinue, onNewGoal, onShowFleet, onReview }: LastRunCardProps) {
  const title = card.goal || card.label || (running ? "The running fleet" : card.id);
  const blocked = card.cannot_reopen;
  const meta = running
    ? ["running now"]
    : [
        card.ended_ms != null ? `ended ${when(card.ended_ms)}` : null,
        sitting(card),
        card.reopened > 0 ? `reopened ${card.reopened}×` : null,
      ].filter(Boolean);
  const c = card.counts;
  return (
    <section className="last-run" aria-label={running ? "Running now" : "Last run"}>
      <div className="last-run__head">
        <h2 className="last-run__title">{title}</h2>
        {meta.length > 0 && <span className="last-run__meta mono">{meta.join(" · ")}</span>}
      </div>
      {running ? null : blocked ? (
        <p className="last-run__why">Can’t continue: {blocked}. The log and transcripts are intact.</p>
      ) : (
        <>
          {card.handoff && (
            <p className="last-run__handoff">
              <span className="last-run__who">orch:</span> {card.handoff}
            </p>
          )}
          <div className="last-run__chips">
            {(
              [
                ["done", c.done],
                ["open", c.open],
                ["dropped", c.dropped],
                ["receipts passed", c.receipts_passed],
              ] as const
            ).map(([k, n]) => (
              <span key={k} className="last-run__chip">
                {k} <span className="mono">{n}</span>
              </span>
            ))}
          </div>
          {card.seats.length > 0 && (
            <div className="last-run__chips">
              {card.seats.map((s) => (
                <span key={s.pane} className="last-run__chip">
                  <span className="mono">{s.pane}</span> {HARNESS[s.harness] ?? s.harness}
                  {s.model ? ` · ${s.model}` : ""}
                </span>
              ))}
            </div>
          )}
        </>
      )}
      <div className="last-run__actions">
        {running ? (
          <button className="last-run__btn last-run__btn--pri" onClick={onShowFleet}>
            Go to the fleet
          </button>
        ) : blocked ? (
          <>
            <button className="last-run__btn" disabled>
              Continue this goal
            </button>
            <button className="last-run__btn last-run__btn--pri" onClick={onNewGoal}>
              New goal
            </button>
          </>
        ) : (
          <>
            <button className="last-run__btn last-run__btn--pri" onClick={onContinue} disabled={launching}>
              Continue this goal
            </button>
            <button className="last-run__btn" onClick={onNewGoal} disabled={launching}>
              New goal
            </button>
          </>
        )}
        {onReview && !running && (
          <button className="last-run__link" onClick={onReview}>
            Read the review
          </button>
        )}
      </div>
    </section>
  );
}
