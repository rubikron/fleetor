// The Scoreboard's spend cards (WP-34, D-164, D-165): one card per harness, because
// their units differ and nothing is summed or compared across cards. A figure is the
// vendor's own or it is absent with its reason; nothing here is estimated (D-054).

import type { ScoreMoney, ScoreSeat, ScoreSpend, ScoreTokens } from "../fleet/types";

const day = (id: string) => id.slice(0, 10);
const usd = (n: number) => `$${n.toFixed(2)}`;

function count(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k`;
  return String(n);
}

const inOut = (t: ScoreTokens) =>
  t.total > 0 ? t.total.toLocaleString("en-US") : `${count(t.input)} in · ${count(t.output)} out`;

/// The parts of a token figure a vendor writes beside input and output.
function extras(t: ScoreTokens): string {
  const parts = [
    t.reasoning > 0 && `reasoning ${count(t.reasoning)}`,
    t.cache_read > 0 && `cache read ${count(t.cache_read)}`,
    t.cache_write > 0 && `cache write ${count(t.cache_write)}`,
  ].filter(Boolean);
  return parts.join(" · ");
}
const seatName = (s: ScoreSpend) => [s.pane, s.model].filter(Boolean).join(" · ");

function Amount({ money, live, priced }: { money: ScoreMoney; live: boolean; priced: boolean }) {
  if (live || !priced) return <span>{inOut(money.tokens)}</span>;
  if (money.usd !== null) return <span>{usd(money.usd)}</span>;
  return <span className="na">unavailable</span>;
}

function Dim({ text, right, indent }: { text: string; right?: React.ReactNode; indent?: boolean }) {
  return (
    <div className={`ln d ${indent ? "in" : ""}`}>
      <span>{text}</span>
      {right ?? <span />}
    </div>
  );
}

function Lines({ row, live, sent, open }: { row: ScoreSpend; live: boolean; sent: number; open: boolean }) {
  if (row.state === "gap") {
    const bad = row.gap.kind === "unreadable";
    return (
      <>
        <div className="ln">
          <span>{seatName(row)}</span>
          <span className={bad ? "bad" : "na"}>{row.gap.kind}</span>
        </div>
        <Dim text={row.gap.why} />
      </>
    );
  }
  return (
    <>
      <div className="ln">
        <span>{seatName(row)}</span>
        <Amount money={row.total} live={live} priced={row.priced} />
      </div>
      {row.note && <Dim text={row.note} />}
      {!row.priced && extras(row.total.tokens) && <Dim text={extras(row.total.tokens)} />}
      {row.priced && !live && row.total.usd === null && row.total.note && (
        <Dim text={row.total.note} />
      )}
      {row.compactions > 0 && (
        <Dim indent text={`${row.compactions} compactions (vendor) · ${sent} sent`} />
      )}
      {open &&
        row.runs.map((r) => (
          <Dim
            key={r.run}
            indent
            text={`run ${day(r.run)}`}
            right={
              r.added ? (
                <Amount money={r.added} live={false} priced={row.priced} />
              ) : (
                <span className="na">unavailable</span>
              )
            }
          />
        ))}
    </>
  );
}

export function SpendCards({
  spend,
  seats,
  live,
  open,
}: {
  spend: ScoreSpend[];
  seats: ScoreSeat[];
  live: boolean;
  open: Set<string>;
}) {
  const harnesses = [...new Set(spend.map((s) => s.harness))];
  const sent = (pane: string) => seats.find((s) => s.pane === pane)?.total.sent_compact ?? 0;
  return (
    <div className="score-spend">
      {harnesses.map((harness) => {
        const rows = spend.filter((s) => s.harness === harness);
        const reads = rows.flatMap((r) => (r.state === "read" ? [r] : []));
        const input = reads.reduce((n, r) => n + r.total.tokens.input, 0);
        const output = reads.reduce((n, r) => n + r.total.tokens.output, 0);
        return (
          <div className="score-card" key={harness}>
            <div className="hd">
              <b>{harness}</b>
              <span className="unit">{reads[0]?.unit ?? "spend"}</span>
            </div>
            {rows.map((r) => (
              <Lines key={r.pane} row={r} live={live} sent={sent(r.pane)} open={open.has(r.pane)} />
            ))}
            {reads.length > 0 && reads.every((r) => r.total.tokens.total === 0) && (
              <Dim text="tokens in · out" right={<span>{count(input)} · {count(output)}</span>} />
            )}
          </div>
        );
      })}
    </div>
  );
}
