// The Scoreboard's comparison (WP-34 slice 5, D-166): lineages grouped by the fleet
// they ran, or one lineage's tasks grouped by goal. Fixed order, no best mark, no
// score; a figure a row cannot honestly give says unavailable, never a partial sum.

import type { CompareView, GoalGroup, GoalView, TokenPair } from "../fleet/types";

const usd = (n: number) => `$${n.toFixed(2)}`;

function count(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k`;
  return String(Math.round(n));
}

const pair = (t: TokenPair) => `${count(t.input)} in · ${count(t.output)} out`;
const na = <span className="na">unavailable</span>;

export function CompositionTable({ view }: { view: CompareView }) {
  return (
    <div className="score-tbl">
      <div className="score-grp score-row--head">
        <span>Fleet</span>
        <span>Tasks claimed</span>
        <span>Accepted</span>
        <span>Rework rounds</span>
        <span>Receipt only</span>
        <span>List price</span>
        <span>Per accepted task</span>
      </div>
      {view.groups.map((g) => (
        <div className="score-grp" key={g.label}>
          <span className="seat">
            {g.label}
            <small>
              {g.seats} seats · {g.runs} run{g.runs === 1 ? "" : "s"}
              {g.lineages > 1 ? ` · ${g.lineages} lineages` : ""}
            </small>
          </span>
          <span className="n">{g.tasks}</span>
          <span className="n">{g.accepted}</span>
          <span className="n">{g.rework_rounds}</span>
          <span className="n">{g.receipt_only}</span>
          <span className="n">{g.usd === null ? na : usd(g.usd)}</span>
          <span className="n">
            {g.per_accepted !== null ? usd(g.per_accepted) : g.usd !== null ? "no accepted task" : na}
          </span>
        </div>
      ))}
    </div>
  );
}

function perAccepted(g: GoalGroup): string | null {
  if (!g.tokens || g.accepted === 0) return null;
  return `${count(g.tokens.input / g.accepted)} in · ${count(g.tokens.output / g.accepted)} out`;
}

export function GoalTable({ view }: { view: GoalView }) {
  return (
    <>
      <div className="score-tbl">
        <div className="score-grp score-row--head">
          <span>Goal (parent task)</span>
          <span>Tasks claimed</span>
          <span>Accepted</span>
          <span>Rework rounds</span>
          <span>Receipt only</span>
          <span>Tokens in task windows</span>
          <span>Per accepted task</span>
        </div>
        {view.groups.map((g) => (
          <div className="score-grp" key={g.goal ?? "none"}>
            <span className="seat">
              {g.goal === null ? "No goal" : `#${g.goal} ${g.title ?? ""}`}
              <small>
                {g.tasks} task{g.tasks === 1 ? "" : "s"} · {g.seats.join(", ")}
              </small>
            </span>
            <span className="n">{g.tasks}</span>
            <span className="n">{g.accepted}</span>
            <span className="n">{g.rework_rounds}</span>
            <span className="n">{g.receipt_only}</span>
            <span className="n">{g.tokens ? pair(g.tokens) : na}</span>
            <span className="n">{perAccepted(g) ?? (g.tokens ? "no accepted task" : na)}</span>
          </div>
        ))}
      </div>
      {view.unattributed.length > 0 && (
        <p className="score-foot">
          Not in any task&rsquo;s window, so in no row above:{" "}
          {view.unattributed.map((u) => `${u.pane} ${pair(u.tokens)}`).join("; ")}. A seat that
          reviews a peer mid-task charges that spend to the task it holds.
        </p>
      )}
    </>
  );
}
