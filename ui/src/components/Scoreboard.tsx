// The Scoreboard (WP-38, D-204, D-205): one row per setup across runs. It counts and
// plots rates with their intervals; it never grades, ranks or sums into a score
// (D-092, D-160). The numbers come from `fleetor_core::scoreboard`; this renders them.

import { Fragment, useState, type ReactNode } from "react";
import type { ScoreboardState } from "../fleet/useScoreboard";
import type { SetupInterval, SetupMeasure, SetupRow } from "../fleet/types";
import { nextSort, sortRows, type Sort, type SortKey } from "../fleet/scoreboardSort";
import { sameSetup } from "../fleet/setupHint";
import type { SetupDetail } from "../fleet/types";
import { Drill } from "./ScoreboardDrill";

const keyOf = (r: SetupRow) => `${r.role}-${r.harness}-${r.model}`;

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

const decimals = (x: number) => String(Number(x.toFixed(2)));

function duration(ms: number): string {
  const min = Math.round(ms / 60000);
  if (min < 1) return "<1m";
  const h = Math.floor(min / 60);
  return h ? (min % 60 ? `${h}h ${min % 60}m` : `${h}h`) : `${min}m`;
}

function Interventions({ row }: { row: SetupRow }) {
  const { k, n, per_task } = row.interventions;
  const noun = row.role === "orch" ? "goals" : "tasks";
  if (!row.enough) return <span className="sb-txt sb-mute">{k} across {n} {noun}</span>;
  return (
    <span className="sb-txt">
      <b>{decimals(per_task)}</b>
      <br />
      <span className="sb-mute">{k} of {n} {noun}</span>
    </span>
  );
}

function CostCell({ cost }: { cost: SetupRow["cost"] }) {
  if (cost.state === "priced")
    return (
      <span className="sb-txt">
        ${cost.usd.toFixed(2)}
        <br />
        <span className="sb-mute">list price</span>
      </span>
    );
  const words = {
    "tokens-only": "tokens only",
    "not-comparable": "not comparable",
    "not-available": "not available",
  }[cost.state];
  return <span className="sb-txt sb-mute">{words}</span>;
}

function Row({
  row,
  band,
  open,
  onToggle,
}: {
  row: SetupRow;
  band?: { lo: number; hi: number };
  open: boolean;
  onToggle: () => void;
}) {
  const orch = row.role === "orch";
  const name = [row.harness ?? "not recorded", row.model ?? "not recorded"].join(" · ");
  return (
    <div
      className={`sb-row sb-row--click ${row.enough ? "" : "sb-row--small"} ${open ? "sb-row--open" : ""}`}
      role="button"
      tabIndex={0}
      aria-expanded={open}
      onClick={onToggle}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onToggle();
        }
      }}
    >
      <span className="sb-setup">
        <span className="role">
          <span className="sb-car" aria-hidden="true">{open ? "▾" : "▸"}</span>
          {row.role}
        </span>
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
      <Interventions row={row} />
      <CostCell cost={row.cost} />
      <span className="sb-txt sb-r">
        {row.median_ms === null ? <span className="sb-mute">—</span> : duration(row.median_ms)}
      </span>
    </div>
  );
}

function Header({ sort, onSort }: { sort: Sort | null; onSort: (key: SortKey) => void }) {
  const range = (
    <small>
      <i>0</i>
      <i>100%</i>
    </small>
  );
  const head = (key: SortKey, label: string, extra?: ReactNode, cls = "") => {
    const on = sort?.key === key;
    return (
      <span className={cls}>
        <button
          type="button"
          className={`sb-sort ${on ? "is-sorted" : ""}`}
          aria-pressed={on}
          onClick={() => onSort(key)}
        >
          {label}
          {on && <span className="sb-caret"> {sort?.dir === "asc" ? "▴" : "▾"}</span>}
        </button>
        {extra}
      </span>
    );
  };
  return (
    <div className="sb-row sb-row--head">
      <span>setup</span>
      <span className="r">n</span>
      {head("confirmed", "confirmed", range)}
      {head("rework", "rework", range)}
      {head("check_gap", "check gap", range)}
      {head("interventions", "interventions", <small>per task</small>)}
      {head("cost", "cost per accepted")}
      {head("median", "median time", undefined, "r")}
    </div>
  );
}

const TIMES: { label: string; days: number | null }[] = [
  { label: "all", days: null },
  { label: "30d", days: 30 },
  { label: "7d", days: 7 },
];

function Filters({ state }: { state: ScoreboardState }) {
  const { filter, setFilter } = state;
  const chip = (on: boolean, label: string, pick: () => void) => (
    <button key={label} type="button" className={`sb-chip ${on ? "is-on" : ""}`} aria-pressed={on} onClick={pick}>
      {label}
    </button>
  );
  return (
    <div className="sb-filters">
      <span>Repo</span>
      {chip(filter.repo === null, "all repos", () => setFilter({ repo: null }))}
      {(state.setups?.repos ?? []).map((r) => chip(filter.repo === r, r, () => setFilter({ repo: r })))}
      <span className="sb-filters__gap">Time</span>
      {TIMES.map((t) => chip(filter.days === t.days, t.label, () => setFilter({ days: t.days })))}
      {state.focus && state.setFocus && (
        <button
          type="button"
          className="sb-chip is-on sb-chip--focus"
          aria-label="clear setup focus"
          onClick={() => state.setFocus?.(null)}
        >
          setup: {state.focus.role} · {state.focus.harness} · {state.focus.model} ×
        </button>
      )}
    </div>
  );
}

export function Scoreboard({
  state,
  initialSort = null,
  onOpenTask,
  initialOpen = null,
  initialDetail = null,
}: {
  state: ScoreboardState;
  initialSort?: Sort | null;
  onOpenTask?: (task: number) => void;
  /// Which row starts open, and its evidence; the render probe uses these.
  initialOpen?: string | null;
  initialDetail?: SetupDetail | null;
}) {
  const [sort, setSort] = useState<Sort | null>(initialSort);
  const [open, setOpen] = useState<string | null>(initialOpen);
  const line = (r: SetupRow, band?: { lo: number; hi: number }) => (
    <Fragment key={keyOf(r)}>
      <Row row={r} band={band} open={open === keyOf(r)} onToggle={() => setOpen(open === keyOf(r) ? null : keyOf(r))} />
      {open === keyOf(r) && (
        <Drill row={r} filter={state.filter} onOpenTask={onOpenTask} detail={initialDetail} />
      )}
    </Fragment>
  );
  const view = state.setups;
  const focus = state.focus ?? null;
  const rows = sortRows(
    (view?.rows ?? []).filter(
      (r) => focus === null || sameSetup({ role: r.role, harness: r.harness ?? "", model: r.model ?? "" }, focus),
    ),
    sort,
  );
  const filtered = state.filter.repo !== null || state.filter.days !== null || focus !== null;
  const enough = rows.filter((r) => r.enough);
  const small = rows.filter((r) => !r.enough);
  const early = rows.length > 0 && enough.length === 0;
  const overlap = focus === null ? (view?.overlap ?? null) : null;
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
      ) : rows.length === 0 && filtered ? (
        <>
          <Filters state={state} />
          <div className="sb-empty">
            <b>no runs match these filters</b>
          </div>
        </>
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
          <Filters state={state} />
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
            <Header sort={sort} onSort={(key) => setSort((cur) => nextSort(cur, key))} />
            {enough.map((r) => line(r, band))}
            {enough.length > 0 && small.length > 0 && (
              <div className="sb-divider">not enough data (n &lt; 5)</div>
            )}
            {small.map((r) => line(r))}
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
