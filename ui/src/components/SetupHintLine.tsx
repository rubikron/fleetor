// The start gate's one-line hint under a seat's model (WP-38, D-204): what the record
// says about that setup. Numbers mono, the rest sans, never a verdict.

import type { SetupRow } from "../fleet/types";
import type { SetupHint, SetupKey } from "../fleet/setupHint";

const mono = (text: string) => <span className="mono">{text}</span>;

function price(cost: SetupRow["cost"]): string | null {
  return cost.state === "priced" ? `~$${cost.usd.toFixed(2)}` : null;
}

export function SetupHintLine({
  hint,
  onScoreboard,
}: {
  hint: SetupHint;
  onScoreboard?: (key: SetupKey) => void;
}) {
  if (hint.kind === "none") {
    return <p className="seat-row__hint">no history for this setup</p>;
  }
  const { row, key } = hint;
  const orch = key.role === "orch";
  const link = onScoreboard && (
    <button type="button" className="seat-row__hint-link" onClick={() => onScoreboard(key)}>
      › Scoreboard
    </button>
  );
  if (hint.kind === "few") {
    return (
      <p className="seat-row__hint">
        {mono(String(row.n))} {orch ? (row.n === 1 ? "goal" : "goals") : row.n === 1 ? "task" : "tasks"} so far {link}
      </p>
    );
  }
  const iv = row.confirmed.interval;
  const cost = orch ? null : price(row.cost);
  return (
    <p className="seat-row__hint">
      {mono(`${row.confirmed.k} of ${row.n}`)} {orch ? "goals met" : "confirmed"}
      {iv && <> ({mono(`${Math.round(iv.lo)}–${Math.round(iv.hi)}%`)})</>}
      {cost && <> · {mono(cost)} per accepted task</>}
      {" · "}
      <span className="seat-row__hint-nb">
        {mono(String(row.runs))} {row.runs === 1 ? "run" : "runs"}
      </span>{" "}
      {link}
    </p>
  );
}
