// The Scoreboard (WP-38, D-204, D-205): one row per setup across runs. It counts and
// plots rates with their intervals; it never grades, ranks or sums into a score
// (D-092, D-160). The numbers come from `fleetor_core::scoreboard`; this renders them.

import type { ScoreboardState } from "../fleet/useScoreboard";
import type { SetupInterval, SetupMeasure, SetupRow } from "../fleet/types";

const WORDS = ["", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
const round = (x: number) => Math.round(x);

function Pips({ m, label }: { m: SetupMeasure; label: string }) {
  return (
    <div className="sb-pips">
      <span className="v">{label}</span>
      <span className="row" aria-hidden="true">
        {Array.from({ length: m.n }, (_, i) => (
          <i key={i} className={i < m.k ? "f" : ""} />
        ))}
      </span>
    </div>
  );
}

function Whisker({
  m,
  tone,
  of,
  band,
}: {
  m: SetupMeasure;
  tone: "conf" | "rw" | "gap";
  of: string;
  band?: { lo: number; hi: number };
}) {
  const iv = m.interval as SetupInterval;
  return (
    <div className={`sb-wh sb-wh--${tone}`}>
      <div className="v">
        <b>{round(iv.pct)}%</b>
        <em>
          {round(iv.lo)}–{round(iv.hi)}
        </em>
        <u>{of}</u>
      </div>
      <div className="sb-track" aria-hidden="true">
        {band && (
          <span
            className="band"
            style={{ ["--b0" as string]: band.lo, ["--b1" as string]: band.hi }}
          />
        )}
        <span className="iv" style={{ ["--lo" as string]: iv.lo, ["--hi" as string]: iv.hi }} />
        <span className="dot" style={{ ["--p" as string]: iv.pct }} />
      </div>
    </div>
  );
}

function Cell({
  m,
  tone,
  what,
  noun = "",
  band,
}: {
  m: SetupMeasure | null;
  tone: "conf" | "rw" | "gap";
  what?: string;
  noun?: string;
  band?: { lo: number; hi: number };
}) {
  if (!m) return <span className="sb-txt sb-mute">not available</span>;
  const of = `${m.k} of ${m.n}${noun}`;
  if (m.interval) return <Whisker m={m} tone={tone} of={of} band={band} />;
  return <Pips m={m} label={what ? `${what} ${of}` : of} />;
}

function Row({ row, band }: { row: SetupRow; band?: { lo: number; hi: number } }) {
  const orch = row.role === "orch";
  const name = [row.harness ?? "not recorded", row.model ?? "not recorded"].join(" · ");
  return (
    <div className={`sb-row ${row.enough ? "" : "sb-row--small"}`}>
      <span className="sb-setup">
        <span className="role">{row.role}</span>
        <b>{name}</b>
      </span>
      <span className="sb-nn">{row.n}</span>
      <Cell
        m={row.confirmed}
        tone="conf"
        what={orch ? "goals met" : undefined}
        noun={orch && row.enough ? " goals" : ""}
        band={orch ? undefined : band}
      />
      <Cell m={row.rework} tone="rw" />
      <Cell m={row.check_gap} tone="gap" />
    </div>
  );
}

function Header() {
  const range = (
    <small>
      <i>0</i>
      <i>100%</i>
    </small>
  );
  return (
    <div className="sb-row sb-row--head">
      <span>setup</span>
      <span className="r">n</span>
      <span>confirmed{range}</span>
      <span>rework{range}</span>
      <span>check gap{range}</span>
    </div>
  );
}

export function Scoreboard({ state }: { state: ScoreboardState }) {
  const view = state.setups;
  const rows = view?.rows ?? [];
  const enough = rows.filter((r) => r.enough);
  const small = rows.filter((r) => !r.enough);
  const early = rows.length > 0 && enough.length === 0;
  const overlap = view?.overlap ?? null;
  const band = overlap ? { lo: overlap.lo, hi: overlap.hi } : undefined;

  return (
    <div className="events-view tasks-view score-view score-setups">
      <div className="tasks__head">
        <h3>Scoreboard</h3>
        <span className="task-tabs" role="group" aria-label="scoreboard tabs">
          <button type="button" className="task-tab is-on" aria-pressed="true">
            Setups
          </button>
        </span>
      </div>

      {state.error && <div className="run-note run-note--warn">{state.error}</div>}
      {(view?.errors ?? []).map((e) => (
        <div className="score-err" key={`${e.run}-${e.what}`}>
          <b>Could not read</b>
          <span>
            run {e.run.slice(0, 10)}: {e.what}
          </span>
        </div>
      ))}

      {!view ? (
        state.loading && (
          <div className="score-center">
            <strong>Reading archives</strong>
          </div>
        )
      ) : rows.length === 0 ? (
        <div className="score-center">
          <strong>No tasks counted yet</strong>
          <span>
            The Scoreboard counts what runs recorded. Tasks taken up in a finished or live run
            appear here by setup.
          </span>
        </div>
      ) : (
        <>
          {early && (
            <div className="sb-empty">
              <b>not enough data yet: {view.tasks} tasks across all runs</b>
              <span>every setup is under n = 5, so rows show counts only</span>
            </div>
          )}
          {overlap && (
            <div className="sb-verdict">
              no clear difference on confirmed between these{" "}
              {WORDS[overlap.setups] ?? overlap.setups} setups: their intervals overlap
            </div>
          )}
          <div className="sb-tbl">
            <Header />
            {enough.map((r) => (
              <Row key={`${r.role}-${r.harness}-${r.model}`} row={r} band={band} />
            ))}
            {enough.length > 0 && small.length > 0 && (
              <div className="sb-divider">not enough data (n &lt; 5)</div>
            )}
            {small.map((r) => (
              <Row key={`${r.role}-${r.harness}-${r.model}`} row={r} />
            ))}
          </div>
          {enough.length > 0 && (
            <p className="score-foot">
              Intervals treat tasks as independent; tasks in one run aren&rsquo;t.
            </p>
          )}
        </>
      )}
    </div>
  );
}
