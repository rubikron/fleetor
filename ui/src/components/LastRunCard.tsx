// Home's last goal (D-445), drawn to the approved restyle (D-307): the goal as its
// sittings on one line, then the next sitting with Continue.

import type { RunCard, Sitting } from "../fleet/types";
import { goalTitle } from "../lib/names";

const day = (ms: number) => new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });

function span(minutes: number): string {
  const h = Math.floor(minutes / 60);
  return h > 0 ? `${h} h ${minutes % 60} m` : `${minutes} m`;
}

const minutesOf = (s: { started_ms?: number | null; ended_ms?: number | null }) =>
  s.started_ms != null && s.ended_ms != null ? Math.max(0, Math.round((s.ended_ms - s.started_ms) / 60_000)) : 0;

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

function list(items: string[]): string {
  const shown = items.length > 3 ? [...items.slice(0, 2), `${items.length - 2} more`] : items;
  return shown.length < 2 ? shown.join("") : `${shown.slice(0, -1).join(", ")} and ${shown[shown.length - 1]}`;
}

function seats(names: string[]): string | null {
  const workers = names.filter((n) => n !== "orch").length;
  if (names.length === 0) return null;
  return names.includes("orch") ? (workers ? `orch + ${workers}` : "orch") : plural(workers, "seat");
}

function sittingLine(s: Sitting, unlanded: number): string {
  const parts = [];
  if (s.accepted.length) parts.push(`Accepted ${list(s.accepted)}.`);
  if (s.left_open.length) parts.push(`Left open: ${list(s.left_open)}.`);
  if (s.landed) parts.push(`Landed ${plural(s.landed, "commit")}.`);
  if (unlanded > 0) parts.push(`${plural(unlanded, "commit")} not landed yet.`);
  return parts.join(" ") || "Nothing accepted.";
}

export interface LastRunCardProps {
  card: RunCard;
  /// A fleet is up: the card only points at it.
  running?: boolean;
  /// When the running sitting started.
  since?: number | null;
  launching?: boolean;
  /// Commits on the newest sitting's integration branch that aren't in the operator's branch.
  unlanded?: number;
  onContinue: () => void;
  onNewGoal: () => void;
  onShowFleet: () => void;
  /// Present once S6 can build a review for this run; Land lives there too.
  onReview?: () => void;
}

export function LastRunCard({ card, running, since, launching, unlanded = 0, onContinue, onNewGoal, onShowFleet, onReview }: LastRunCardProps) {
  const title = card.goal || goalTitle(card.label, card.target) || (running ? "The running fleet" : card.id);
  const blocked = card.cannot_reopen;
  const sittings: Sitting[] = card.sittings?.length || running
    ? (card.sittings ?? [])
    : [{ id: card.id, started_ms: card.started_ms, ended_ms: card.ended_ms, seats: card.seats.map((s) => s.pane), accepted: [], left_open: [] }];
  const n = sittings.length;
  const total = sittings.reduce((m, s) => m + minutesOf(s), 0);
  const elapsed = running && since != null ? Math.max(0, Math.round((Date.now() - since) / 60_000)) : null;
  const meta = running
    ? [`running now · sitting ${n + 1}`, elapsed != null ? span(elapsed) : null].filter(Boolean).join(" · ")
    : [plural(n, "sitting"), total ? span(total) : null, card.ended_ms != null ? `last ${day(card.ended_ms)}` : null]
        .filter(Boolean)
        .join(" · ");
  const carries = [
    card.counts.open ? plural(card.counts.open, "open task") : null,
    card.findings.length ? plural(card.findings.length, "standing order") : null,
    unlanded ? `the ${plural(unlanded, "commit")} waiting to land` : null,
  ].filter((x): x is string => x !== null);
  const go = running ? onShowFleet : blocked || launching ? undefined : onContinue;
  const withCarries = carries.length ? `, ${list(carries)}` : "";
  const next = running
    ? n > 0
      ? `Reopened with the same seats and their context${withCarries}.`
      : null
    : blocked
      ? `Can’t continue: ${blocked}. Start a new fleet instead.`
      : `Reopens the same seats with their context${withCarries}.`;
  return (
    <section className="last-run" aria-label={running ? "Running now" : "Last goal"}>
      <div className="last-run__head">
        <h2 className="last-run__title">
          {go ? (
            <button type="button" className="row__title" onClick={go}>
              {title}
            </button>
          ) : (
            title
          )}
        </h2>
        <span className="last-run__meta">{meta}</span>
      </div>
      {card.handoff && (
        <p className="last-run__handoff" title={card.handoff}>
          <span className="last-run__who">orch:</span> {card.handoff}
        </p>
      )}
      <ol className="sittings">
        {sittings.map((s, i) => (
          <li key={s.id} className="sitting">
            <h4>
              Sitting {i + 1}
              <span className="sitting__meta">
                {[s.started_ms != null ? day(s.started_ms) : null, minutesOf(s) ? span(minutesOf(s)) : null, seats(s.seats)]
                  .filter(Boolean)
                  .join(" · ")}
              </span>
            </h4>
            <p>{sittingLine(s, i === n - 1 ? unlanded : 0)}</p>
          </li>
        ))}
        <li className="sitting sitting--next">
          <h4>{running ? `Sitting ${n + 1}, running` : "Next sitting"}</h4>
          {next && <p className={blocked ? "sitting__why" : undefined}>{next}</p>}
          <div className="last-run__actions">
            {running ? (
              <>
                <button className="btn btn--accent" onClick={onShowFleet}>
                  Go to the fleet
                </button>
                {onReview && n > 0 && (
                  <button className="btn-link" onClick={onReview}>
                    Read the review
                  </button>
                )}
              </>
            ) : (
              <>
                {!blocked && (
                  <button className="btn btn--accent" onClick={onContinue} disabled={launching}>
                    Continue this fleet
                  </button>
                )}
                {!blocked && unlanded > 0 && onReview && (
                  <button className="btn" onClick={onReview} disabled={launching}>
                    Land sitting {n} first
                  </button>
                )}
                <button className="btn" onClick={onNewGoal} disabled={launching}>
                  New fleet
                </button>
                {onReview && (
                  <button className="btn-link" onClick={onReview}>
                    Read the review
                  </button>
                )}
              </>
            )}
          </div>
        </li>
      </ol>
    </section>
  );
}
