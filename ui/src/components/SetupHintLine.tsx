// The start gate's one-line hint under a seat's model (WP-38, D-204): what the record
// says about that setup. The block reuses the Scoreboard's track and pips; never a verdict.

import type { SetupRow } from "../fleet/types";
import type { SetupHint, SetupKey } from "../fleet/setupHint";

const mono = (text: string) => <span className="mono">{text}</span>;

function price(cost: SetupRow["cost"]): string | null {
  return cost.state === "priced" ? `~$${cost.usd.toFixed(2)}` : null;
}

export function SetupHintLine({
  hint,
  onScoreboard,
  bare = false,
}: {
  hint: SetupHint;
  onScoreboard?: (key: SetupKey) => void;
  /// The link reads "Scoreboard", without the "›".
  bare?: boolean;
}) {
  if (hint.kind === "none") {
    return <p className="seat-row__hint">no history for this setup</p>;
  }
  const { row, key } = hint;
  const orch = key.role === "orch";
  const link = onScoreboard && (
    <button type="button" className="seat-row__hint-link" onClick={() => onScoreboard(key)}>
      {bare ? "Scoreboard" : "› Scoreboard"}
    </button>
  );
  if (hint.kind === "few") {
    const noun = orch ? (row.n === 1 ? "goal" : "goals") : row.n === 1 ? "task" : "tasks";
    return (
      <p className="seat-row__hint seat-row__hint--rich">
        <span className="sb-pips seat-row__hint-block" aria-hidden="true">
          <span className="row">
            {Array.from({ length: row.n }, (_, i) => (
              <i key={i} className={i < row.confirmed.k ? "f" : ""} />
            ))}
          </span>
        </span>
        <span className="seat-row__hint-text">
          {mono(String(row.n))} {noun} so far {link}
        </span>
      </p>
    );
  }
  const iv = row.confirmed.interval;
  const cost = orch ? null : price(row.cost);
  return (
    <p className="seat-row__hint seat-row__hint--rich">
      {iv && (
        <span className="sb-wh sb-wh--conf seat-row__hint-block">
          <span className="v">
            <b>
              {row.confirmed.k} of {row.n}
            </b>
            <em>
              {Math.round(iv.lo)}–{Math.round(iv.hi)}%
            </em>
          </span>
          <span className="sb-track" aria-hidden="true">
            <span className="iv" style={{ ["--lo" as string]: iv.lo, ["--hi" as string]: iv.hi }} />
            <span className="dot" style={{ ["--p" as string]: iv.pct }} />
          </span>
        </span>
      )}
      <span className="seat-row__hint-text">
        {orch ? "goals met" : "accepted"}
        {cost && <> · {mono(cost)} per accepted task</>} ·{" "}
        <span className="seat-row__hint-nb">
          {mono(String(row.runs))} {row.runs === 1 ? "run" : "runs"}
        </span>{" "}
        {link}
      </span>
    </p>
  );
}
