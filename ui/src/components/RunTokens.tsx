import { seatLabel } from "../lib/names";
import type { SeatTokens } from "../fleet/types";

type Tokens = SeatTokens["tokens"];

const total = (t: Tokens) => t.input + t.cached + t.output;

/// 950, 12.4k, 3.1M.
export function short(n: number): string {
  for (const [size, unit] of [[1e9, "B"], [1e6, "M"], [1e3, "k"]] as const) {
    // 999,950 rounds to 1.0M, never 1000.0k
    if (n >= size * 0.99995) return `${(n / size).toFixed(1)}${unit}`;
  }
  return String(n);
}

const Num = ({ n }: { n: number }) => <span className="r" title={n.toLocaleString("en-US")}>{short(n)}</span>;

const Counts = ({ t }: { t: Tokens }) => (
  <>
    <Num n={t.input} />
    <Num n={t.cached} />
    <Num n={t.output} />
    <Num n={total(t)} />
  </>
);

/// What the live run has used so far, by seat, on every harness (D-495).
export function RunTokens({ seats, error }: { seats: SeatTokens[] | null; error: string | null }) {
  if (error !== null) return <div className="run-note run-note--warn">Couldn’t count this run’s tokens: {error}</div>;
  if (seats === null) return null;
  const sum = seats.reduce<Tokens>(
    (a, { tokens: t }) => ({ input: a.input + t.input, cached: a.cached + t.cached, output: a.output + t.output }),
    { input: 0, cached: 0, output: 0 },
  );
  return (
    <section className="run-tokens" aria-label="Tokens, current run">
      <h3>
        Tokens, current run <b title={total(sum).toLocaleString("en-US")}>{short(total(sum))}</b>
      </h3>
      <div className="run-tokens__row run-tokens__row--head">
        <span>seat</span>
        <span className="r" title="Input the model read afresh, including what it saved to the cache">new input</span>
        <span className="r" title="Input reused from the vendor’s cache, which vendors charge less for">cached input</span>
        <span className="r" title="Output, including reasoning">output</span>
        <span className="r">total</span>
      </div>
      {seats.map((s) => (
        <div className="run-tokens__row" key={`${s.pane}-${s.harness}`}>
          <span>
            {s.pane}
            <span className="run-tokens__on">{seatLabel(s.harness, s.model)}</span>
          </span>
          {s.unread !== null ? (
            <span className="run-tokens__gap" title={s.unread}>could not be read, so not in the total</span>
          ) : (
            <Counts t={s.tokens} />
          )}
        </div>
      ))}
      <div className="run-tokens__row run-tokens__row--sum">
        <span>all seats</span>
        <Counts t={sum} />
      </div>
    </section>
  );
}
