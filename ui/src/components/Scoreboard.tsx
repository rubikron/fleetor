// The Scoreboard (WP-34, D-160): what each seat did, counted from the log, the
// task chain and vendor files. It counts and shows ratios; it never grades, ranks
// or sums into a score (D-092), and rows keep rail order, never result order.

import { useState } from "react";
import type { GroupBy, Scope, ScoreboardState } from "../fleet/useScoreboard";
import type { RunRecord, ScoreCounts, ScoreSeat } from "../fleet/types";
import { Chips } from "./taskKit";
import { SpendCards } from "./ScoreSpend";
import { CompositionTable, GoalTable } from "./ScoreCompare";

const day = (id: string) => id.slice(0, 10);

function chipLabel(run: RunRecord): string {
  const runs = run.reopened + 1;
  return `${day(run.id)} · ${run.label}${runs > 1 ? ` · ${runs} runs` : ""}`;
}

const pair = (a: number, b: number) => `${a} · ${b}`;

/// Cells shared by a seat row and its per-run rows.
function Cells({ c, of }: { c: ScoreCounts; of?: boolean }) {
  return (
    <>
      <span className="n">{c.claimed}</span>
      <span className="n">
        {c.accepted}
        {of && c.claimed > 0 && <small> of {c.claimed}</small>}
      </span>
      <span className="n">{c.receipt_only}</span>
      <span className="n">{pair(c.receipts_ok, c.receipts_other)}</span>
      <span className="n">{pair(c.reviews_met, c.reviews_rework)}</span>
      <span className="n">{c.reviews_given}</span>
      <span className="n">{pair(c.released, c.handoffs)}</span>
      <span className="n">{pair(c.sent_clear, c.sent_compact)}</span>
    </>
  );
}

function runNote(index: number, c: ScoreCounts): string {
  if (index === 0) return "first run";
  const quiet = Object.values(c).every((n) => n === 0);
  return quiet ? "reopened, no new work" : "reopened";
}

function SeatRows({ seat, open, toggle }: { seat: ScoreSeat; open: boolean; toggle: () => void }) {
  const label = [seat.harness, seat.model].filter(Boolean).join(" · ");
  const expandable = seat.runs.length > 1;
  return (
    <>
      <div className="score-row">
        <span className="seat">
          {expandable ? (
            <button
              type="button"
              className="score-expand"
              aria-expanded={open}
              onClick={toggle}
            >
              {open ? "▾" : "▸"} {seat.pane}
            </button>
          ) : (
            seat.pane
          )}
          {label && <small>{label}</small>}
        </span>
        <Cells c={seat.total} of />
      </div>
      {open &&
        seat.runs.map((r, i) => (
          <div className="score-row score-row--sub" key={r.run}>
            <span className="seat">
              run {day(r.run)}
              <small>{runNote(i, r.counts)}</small>
            </span>
            <Cells c={r.counts} />
          </div>
        ))}
    </>
  );
}

function Table({
  seats,
  open,
  toggle,
}: {
  seats: ScoreSeat[];
  open: Set<string>;
  toggle: (pane: string) => void;
}) {
  return (
    <div className="score-tbl">
      <div className="score-row score-row--head">
        <span>Seat</span>
        <span>Claimed</span>
        <span>Accepted</span>
        <span>Receipt only</span>
        <span>
          Receipts
          <br />
          exit 0 · other
        </span>
        <span>
          Reviews of its work
          <br />
          met · rework
        </span>
        <span>Reviews given</span>
        <span>Released · handoffs</span>
        <span>
          Sent
          <br />
          /clear · /compact
        </span>
      </div>
      {seats.map((seat) => (
        <SeatRows
          key={seat.pane}
          seat={seat}
          open={open.has(seat.pane)}
          toggle={() => toggle(seat.pane)}
        />
      ))}
    </div>
  );
}

const SCOPES: [Scope, string][] = [
  ["run", "This run"],
  ["lineage", "Lineage"],
  ["all", "All archived"],
];

const GROUPS: [GroupBy, string][] = [
  ["composition", "fleet composition"],
  ["goal", "goal"],
];

/// The live run's own share of each seat: what it added to an inherited log.
function ownShare(seats: ScoreSeat[]): ScoreSeat[] {
  return seats.map((seat) => {
    const own = seat.runs[seat.runs.length - 1];
    return { ...seat, total: own?.counts ?? seat.total, runs: own ? [own] : [] };
  });
}

function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString(undefined, { hour12: false });
}

export function Scoreboard({
  rows,
  state,
  onOpenHistory,
  defaultOpen = [],
}: {
  rows: RunRecord[];
  state: ScoreboardState;
  onOpenHistory: () => void;
  /// Seats expanded into their runs on first render.
  defaultOpen?: string[];
}) {
  const [open, setOpen] = useState<Set<string>>(() => new Set(defaultOpen));
  const toggle = (pane: string) =>
    setOpen((prev) => {
      const next = new Set(prev);
      if (next.has(pane)) next.delete(pane);
      else next.add(pane);
      return next;
    });
  const archived = rows.filter((r) => r.state === "archived");
  const view = state.view;
  const live = state.scope === "run";
  const all = state.scope === "all";
  const byGoal = all && state.groupBy === "goal";
  const seats = view ? (live ? ownShare(view.board.seats) : view.board.seats) : [];
  const noFleet = live && view !== null && !view.live;

  return (
    <div className="events-view tasks-view score-view">
      <div className="tasks__head">
        <h3>Scoreboard</h3>
        <span className="task-tabs" role="group" aria-label="scoreboard scope">
          {SCOPES.map(([scope, label]) => (
            <button
              key={scope}
              type="button"
              className={`task-tab ${state.scope === scope ? "is-on" : ""}`}
              aria-pressed={state.scope === scope}
              onClick={() => state.setScope(scope)}
            >
              {label}
            </button>
          ))}
        </span>
        <span className="label">counts and ratios · no score, no ranking</span>
        <span className="grow" />
        {all && state.compare && (
          <span className="task-chip">
            {state.compare.runs} runs · {state.compare.lineages} lineages
          </span>
        )}
        {live && view?.live && state.readMs && (
          <span className="task-chip">read {clock(state.readMs)}</span>
        )}
        {(live || all || state.selected) && (
          <button type="button" className="task-btn" onClick={state.refresh} disabled={state.loading}>
            Refresh
          </button>
        )}
      </div>

      {!live && archived.length === 0 ? (
        <div className="score-center">
          <strong>No finished runs yet</strong>
          <span>
            The Scoreboard counts what a run recorded. Finish or stop a run and it appears in
            History, and here.
          </span>
          <button type="button" className="task-btn" onClick={onOpenHistory}>
            Open History
          </button>
        </div>
      ) : (
        <>
          {all && (
            <div className="score-scope">
              <span className="label">Group by</span>
              <Chips
                label="group the comparison"
                options={GROUPS}
                value={state.groupBy}
                onChange={state.setGroupBy}
              />
            </div>
          )}
          {(!live && !all) || byGoal ? (
            <div className="score-scope">
              <span className="label">Lineage</span>
              <Chips
                label="pick a lineage"
                options={archived.map((r) => [r.id, chipLabel(r)] as [string, string])}
                value={state.selected ?? ""}
                onChange={state.select}
              />
            </div>
          ) : null}
          {live && view?.live && (
            <div className="score-live">
              <b>Live</b>
              <span>
                Run {day(view.id)} is still going. Counts change as work is recorded; list price
                appears when a session ends.
              </span>
            </div>
          )}

          {state.error && <div className="run-note run-note--warn">{state.error}</div>}
          {[
            ...(view?.errors ?? []),
            ...(state.compare?.errors ?? []),
            ...(state.goals?.errors ?? []),
          ].map((e) => (
            <div className="score-err" key={`${e.run}-${e.what}`}>
              <b>Could not read</b>
              <span>
                run {day(e.run)}: {e.what}
              </span>
            </div>
          ))}

          {all ? (
            state.loading && !state.compare && !state.goals ? (
              <div className="score-center">
                <strong>Reading archives</strong>
              </div>
            ) : byGoal && state.goals ? (
              state.goals.groups.length === 0 ? (
                <div className="score-center">
                  <span>No task was claimed in this lineage.</span>
                </div>
              ) : (
                <GoalTable view={state.goals} />
              )
            ) : state.compare ? (
              state.compare.groups.length === 0 ? (
                <div className="score-center">
                  <span>Nothing to compare: no archived lineage recorded a seat.</span>
                </div>
              ) : (
                <>
                  <CompositionTable view={state.compare} />
                  <p className="score-foot">
                    Seats on different harnesses are never merged into one spend figure. A row
                    that includes a seat with no price keeps its counts and drops the price. A
                    reopened lineage counts under its newest fleet. Rows keep a fixed order, most
                    runs first, and no row is singled out.
                  </p>
                </>
              )
            ) : null
          ) : !view && state.loading ? (
            <div className="score-center">
              <strong>{live ? "Reading the live run" : "Reading archives"}</strong>
            </div>
          ) : noFleet ? (
            <div className="score-center">
              <strong>No fleet is running</strong>
              <span>This run is read from the fleet that is up. Pick Lineage for a finished run.</span>
            </div>
          ) : view && seats.length === 0 ? (
            <div className="score-center">
              <span>
                {live
                  ? "Nothing to count yet. Seats appear here after their first message or task."
                  : "Nothing to count in this lineage: no messages, tasks or commands."}
              </span>
            </div>
          ) : view ? (
            <>
              <Table seats={seats} open={open} toggle={toggle} />
              <SpendCards spend={view.spend} seats={seats} live={live} open={open} />
              <p className="score-foot">
                Accepted means the task&rsquo;s last review was met after its last receipt;
                &ldquo;receipt only&rdquo; is exit 0 with no review. Seats are listed in rail order,
                never by result. Clears and compacts counted here are the ones the fleet sent; a
                command typed in a pane is not logged. Units differ by harness, so the cards are
                never summed or compared.
              </p>
            </>
          ) : null}
        </>
      )}
    </div>
  );
}
