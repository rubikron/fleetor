// Home's last-run card (D-445): the newest lineage, its handoff, and Continue.

import type { RunCard } from "../fleet/types";

function when(ms?: number | null): string | null {
  if (ms == null) return null;
  return new Date(ms).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function sitting(card: RunCard): string | null {
  if (card.started_ms == null || card.ended_ms == null) return null;
  const minutes = Math.max(0, Math.round((card.ended_ms - card.started_ms) / 60_000));
  const h = Math.floor(minutes / 60);
  return h > 0 ? `${h}h ${minutes % 60}m` : `${minutes}m`;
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

export function LastRunCard({
  card,
  running,
  launching,
  onContinue,
  onNewGoal,
  onShowFleet,
  onReview,
}: LastRunCardProps) {
  const project = card.target?.split("/").filter(Boolean).pop();
  const title = card.goal ?? card.label;
  if (running) {
    return (
      <section className="last-run" aria-label="Running now">
        <span className="last-run__kicker">Running now{project ? ` · ${project}` : ""}</span>
        <h2 className="last-run__title">{title}</h2>
        <div className="last-run__actions">
          <button className="last-run__primary" onClick={onShowFleet}>
            Go to the fleet
          </button>
        </div>
      </section>
    );
  }
  const blocked = card.cannot_reopen;
  const meta = [
    card.ended_ms != null ? `ended ${when(card.ended_ms)}` : null,
    sitting(card) ? `this sitting ${sitting(card)}` : null,
    card.reopened > 0 ? `reopened ${card.reopened}×` : null,
  ].filter(Boolean);
  const c = card.counts;
  return (
    <section className="last-run" aria-label="Last run">
      <span className="last-run__kicker">Last run{project ? ` · ${project}` : ""}</span>
      <h2 className="last-run__title">{title}</h2>
      {meta.length > 0 && <p className="last-run__meta mono">{meta.join(" · ")}</p>}
      {blocked ? (
        <p className="last-run__why">
          Can’t continue: {blocked}. The log and transcripts are intact.
        </p>
      ) : (
        <>
          {card.handoff && (
            <blockquote className="last-run__handoff">
              <span className="last-run__who mono">orch → you</span>
              <span>{card.handoff}</span>
            </blockquote>
          )}
          <ul className="last-run__chips">
            <li>{c.done} done</li>
            <li>{c.open} open</li>
            <li>{c.dropped} dropped</li>
            <li>{c.receipts_passed} receipts passed</li>
          </ul>
          {card.seats.length > 0 && (
            <ul className="last-run__chips last-run__seats">
              {card.seats.map((s) => (
                <li key={s.pane}>
                  {s.pane} · {s.harness}
                  {s.model ? ` ${s.model}` : ""}
                </li>
              ))}
            </ul>
          )}
        </>
      )}
      <div className="last-run__actions">
        {blocked ? (
          <>
            <button className="last-run__secondary" disabled>
              Continue this goal
            </button>
            <button className="last-run__primary" onClick={onNewGoal}>
              New goal
            </button>
          </>
        ) : (
          <>
            <button className="last-run__primary" onClick={onContinue} disabled={launching}>
              Continue this goal
            </button>
            <button className="last-run__secondary" onClick={onNewGoal} disabled={launching}>
              New goal
            </button>
          </>
        )}
        {onReview && (
          <button className="last-run__link" onClick={onReview}>
            Read the review
          </button>
        )}
      </div>
    </section>
  );
}
