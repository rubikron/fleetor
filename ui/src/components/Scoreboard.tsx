// The Scoreboard (WP-38, D-204, D-205): one row per setup across runs, or per fleet
// composition on the Teams tab. It counts and
// plots rates with their intervals; it never grades, ranks or sums into a score
// (D-092, D-160). The numbers come from `fleetor_core::scoreboard`; this renders them.

import { Fragment, useState, type ReactNode } from "react";
import type { ScoreboardState, ScoreboardTab } from "../fleet/useScoreboard";
import type { SetupInterval, SetupInterventions, SetupMeasure, SetupRow, TeamRow } from "../fleet/types";
import { adjacentBands, type Band } from "../fleet/teamOverlap";
import { nextSort, sortRows, type Sort, type SortKey } from "../fleet/scoreboardSort";
import { sameSetup } from "../fleet/setupHint";
import type { SetupDetail } from "../fleet/types";
import { RunTokens } from "./RunTokens";
import { Drill } from "./ScoreboardDrill";
import { duration, Pick, Segmented } from "./taskKit";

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
  tone: "conf" | "rw";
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
  tone: "conf" | "rw";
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

function Interventions({
  iv,
  enough,
  noun,
}: {
  iv: SetupInterventions;
  enough: boolean;
  noun: "tasks" | "goals";
}) {
  const { k, n, per_task } = iv;
  if (!enough) return <span className="sb-txt sb-mute">{k} across {n} {noun}</span>;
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
      <Interventions iv={row.interventions} enough={row.enough} noun={orch ? "goals" : "tasks"} />
      <CostCell cost={row.cost} />
      <span className="sb-txt sb-r">
        {row.median_ms === null ? <span className="sb-mute">—</span> : duration(row.median_ms)}
      </span>
    </div>
  );
}

const RANGE = <small>0–100%</small>;

function SortHead({
  sort,
  onSort,
  k,
  label,
  extra,
  cls = "",
}: {
  sort: Sort | null;
  onSort: (key: SortKey) => void;
  k: SortKey;
  label: string;
  extra?: ReactNode;
  cls?: string;
}) {
  const on = sort?.key === k;
  return (
    <span className={cls}>
      <button
        type="button"
        className={`sb-sort ${on ? "is-sorted" : ""}`}
        aria-pressed={on}
        onClick={() => onSort(k)}
      >
        {label}
        {on && <span className="sb-caret"> {sort?.dir === "asc" ? "▴" : "▾"}</span>}
      </button>
      {extra}
    </span>
  );
}

type HeadProps = { sort: Sort | null; onSort: (key: SortKey) => void };

/// The column the server's fixed order follows, marked while no measure sorts the table.
const Default = ({ on, label, caret }: { on: boolean; label: string; caret: string }) =>
  on ? (
    <span className="sb-default is-sorted">
      {label}
      <span className="sb-caret"> {caret}</span>
    </span>
  ) : (
    <>{label}</>
  );

function Header({ sort, onSort }: HeadProps) {
  const head = (k: SortKey, label: string, extra?: ReactNode, cls = "") => (
    <SortHead sort={sort} onSort={onSort} k={k} label={label} extra={extra} cls={cls} />
  );
  return (
    <div className="sb-row sb-row--head">
      <span>
        <Default on={sort === null} label="setup" caret="▴" />
      </span>
      <span className="r">n</span>
      {head("confirmed", "accepted", RANGE)}
      {head("rework", "rework", RANGE)}
      {head("interventions", "interventions", <small>per task</small>)}
      {head("cost", "cost per accepted")}
      {head("median", "median time", undefined, "r")}
    </div>
  );
}

function TeamHeader({ sort, onSort }: HeadProps) {
  const head = (k: SortKey, label: string, extra?: ReactNode) => (
    <SortHead sort={sort} onSort={onSort} k={k} label={label} extra={extra} />
  );
  return (
    <div className="sb-row sb-row--head sb-row--team">
      <span>team</span>
      <span className="r">
        <Default on={sort === null} label="runs" caret="▾" />
      </span>
      <span className="r">tasks</span>
      {head("confirmed", "accepted", RANGE)}
      {head("rework", "rework", RANGE)}
      {head("interventions", "interventions", <small>per task</small>)}
      {head("cost", "cost per accepted")}
    </div>
  );
}

function TeamLine({ row, band }: { row: TeamRow; band?: Band }) {
  return (
    <div className={`sb-row sb-row--team ${row.enough ? "" : "sb-row--small"}`}>
      <span className="sb-setup">
        <b>{row.name}</b>
      </span>
      <span className="sb-nn">{row.runs}</span>
      <span className="sb-nn">{row.n}</span>
      <Cell m={row.confirmed} tone="conf" band={band} />
      <Cell m={row.rework} tone="rw" />
      <Interventions iv={row.interventions} enough={row.enough} noun="tasks" />
      <CostCell cost={row.cost} />
    </div>
  );
}

const TIMES: { label: string; days: number | null }[] = [
  { label: "all", days: null },
  { label: "30d", days: 30 },
  { label: "7d", days: 7 },
];

function Filters({
  state,
  repos,
  focusChip = true,
}: {
  state: ScoreboardState;
  repos: string[];
  focusChip?: boolean;
}) {
  const { filter, setFilter } = state;
  const repoOptions: [string, string][] = [["", "all repos"], ...repos.map((r): [string, string] => [r, r])];
  return (
    <div className="sb-filters">
      <Pick label="filter by repo" name="Repo" options={repoOptions} value={filter.repo ?? ""} onChange={(r) => setFilter({ repo: r || null })} />
      <span className="sb-filters__time">
        <span className="tasks__filter-label">Time</span>
        <Segmented
          label="filter by time"
          options={TIMES.map((t): [string, string] => [t.label, t.label])}
          value={TIMES.find((t) => t.days === filter.days)?.label ?? "all"}
          onChange={(label) => setFilter({ days: TIMES.find((t) => t.label === label)?.days ?? null })}
        />
      </span>
      {focusChip && state.focus && state.setFocus && (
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

const ReadErrors = ({ errors }: { errors: { run: string; what: string }[] }) => (
  <>
    {errors.map((e) => (
      <div className="score-err" key={`${e.run}-${e.what}`}>
        <b>Could not read</b>
        <span>
          run {e.run.slice(0, 10)}: {e.what}
        </span>
      </div>
    ))}
  </>
);

function Loading() {
  return (
    <div className="score-center">
      <strong>Reading archives</strong>
    </div>
  );
}

function SetupsTab({
  state,
  initialSort,
  onOpenTask,
  initialOpen,
  initialDetail,
}: {
  state: ScoreboardState;
  initialSort: Sort | null;
  onOpenTask?: (task: number) => void;
  initialOpen: string | null;
  initialDetail: SetupDetail | null;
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
  const repos = view?.repos ?? [];

  return (
    <>
      <ReadErrors errors={view?.errors ?? []} />
      {!view ? (
        state.loading && <Loading />
      ) : rows.length === 0 && filtered ? (
        <>
          <Filters state={state} repos={repos} />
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
          <Filters state={state} repos={repos} />
          {early && (
            <div className="sb-empty">
              <b>not enough data yet: {view.tasks} tasks across all runs</b>
              <span>every setup is under n = 5, so rows show counts only</span>
            </div>
          )}
          {overlap && (
            <div className="sb-verdict">
              no clear difference on accepted between these{" "}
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
    </>
  );
}

function TeamsTab({ state, initialSort }: { state: ScoreboardState; initialSort: Sort | null }) {
  const [sort, setSort] = useState<Sort | null>(initialSort);
  const view = state.teams ?? null;
  const rows = sortRows(view?.rows ?? [], sort);
  const filtered = state.filter.repo !== null || state.filter.days !== null;
  const enough = rows.filter((r) => r.enough);
  const small = rows.filter((r) => !r.enough);
  const bands = adjacentBands(enough);
  // teams inside an overlapping run of adjacent rows, and how many such runs there are
  const overlapping = enough.filter((_, i) => bands[i] || bands[i - 1]).length;
  const chains = bands.filter((b, i) => b && !bands[i - 1]).length;
  const repos = view?.repos ?? state.setups?.repos ?? [];

  return (
    <>
      <ReadErrors errors={view?.errors ?? []} />
      {!view ? (
        state.loading && <Loading />
      ) : rows.length === 0 && filtered ? (
        <>
          <Filters state={state} repos={repos} focusChip={false} />
          <div className="sb-empty">
            <b>no runs match these filters</b>
          </div>
        </>
      ) : rows.length === 0 ? (
        <div className="score-center">
          <strong>No teams counted yet</strong>
          <span>
            A team is the set of seats a run launched with. Tasks taken up in a run that
            recorded its seats appear here by team.
          </span>
        </div>
      ) : (
        <>
          <Filters state={state} repos={repos} focusChip={false} />
          {enough.length === 0 && (
            <div className="sb-empty">
              <b>not enough data yet: {view.tasks} tasks across all runs</b>
              <span>every team is under n = 5, so rows show counts only</span>
            </div>
          )}
          {overlapping > 0 && (
            <div className="sb-verdict">
              {chains === 1
                ? `no clear difference on accepted between these ${WORDS[overlapping] ?? overlapping} teams: their intervals overlap`
                : "no clear difference on accepted between teams that share a shaded band: their intervals overlap"}
            </div>
          )}
          <div className="sb-tbl">
            <TeamHeader sort={sort} onSort={(key) => setSort((cur) => nextSort(cur, key))} />
            {enough.map((r, i) => (
              <TeamLine key={r.name} row={r} band={bands[i] ?? bands[i - 1] ?? undefined} />
            ))}
            {enough.length > 0 && small.length > 0 && (
              <div className="sb-divider">not enough data (n &lt; 5)</div>
            )}
            {small.map((r) => (
              <TeamLine key={r.name} row={r} />
            ))}
          </div>
          {enough.length > 0 && (
            <p className="score-foot">
              Intervals treat tasks as independent; tasks in one run aren&rsquo;t.
            </p>
          )}
        </>
      )}
    </>
  );
}

const TABS: { tab: ScoreboardTab; label: string }[] = [
  { tab: "setups", label: "Setups" },
  { tab: "teams", label: "Teams" },
];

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
  const tab = state.tab ?? "setups";
  return (
    <div className="events-view tasks-view score-view score-setups">
      <RunTokens seats={state.run ?? null} error={state.runError ?? null} />
      <div className="tasks__head">
        <span className="task-tabs" role="group" aria-label="scoreboard tabs">
          {TABS.map((t) => (
            <button
              key={t.tab}
              type="button"
              className={`task-tab ${tab === t.tab ? "is-on" : ""}`}
              aria-pressed={tab === t.tab}
              onClick={() => state.setTab?.(t.tab)}
            >
              {t.label}
            </button>
          ))}
        </span>
      </div>

      {state.error && <div className="run-note run-note--warn">{state.error}</div>}
      {tab === "teams" ? (
        <TeamsTab state={state} initialSort={initialSort} />
      ) : (
        <SetupsTab
          state={state}
          initialSort={initialSort}
          onOpenTask={onOpenTask}
          initialOpen={initialOpen}
          initialDetail={initialDetail}
        />
      )}
    </div>
  );
}
