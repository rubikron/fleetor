// A Setups row's drill-in (WP-38, D-204, D-205): the evidence behind its numbers. It
// states counts and what came after a verdict; it never ranks or grades. Every number
// comes from `fleetor_core::scoreboard::setup_detail`.

import { useEffect, useState } from "react";
import { scoreboardSetupDetail } from "../fleet/api";
import type {
  SetupAvailability,
  SetupDetail,
  SetupReviewer,
  SetupRow,
  SetupTaskLine,
  SetupTaskOutcome,
} from "../fleet/types";
import type { ScoreboardFilter } from "../fleet/useScoreboard";
import { clock, duration } from "./taskKit";

const SHOWN = 4;
const decimals = (x: number) => String(Number(x.toFixed(2)));

const OUTCOME: Record<SetupTaskOutcome, { word: string; tone: string }> = {
  confirmed: { word: "confirmed", tone: "ok" },
  "confirmed-after-rework": { word: "confirmed after rework", tone: "ok" },
  "needed-rework": { word: "needed rework", tone: "wait" },
  dropped: { word: "dropped", tone: "quiet" },
  "goal-met": { word: "goal met", tone: "ok" },
  open: { word: "open", tone: "quiet" },
};

function TaskItem({ line, onOpen }: { line: SetupTaskLine; onOpen?: (task: number) => void }) {
  const { word, tone } = OUTCOME[line.outcome];
  return (
    <li>
      <span className="sb-dr__id">#{line.task}</span>
      {line.open_in_app && onOpen ? (
        <button type="button" className="sb-dr__link" onClick={() => onOpen(line.task)}>
          {line.title}
        </button>
      ) : (
        <span className="sb-dr__title">{line.title}</span>
      )}
      <span className={`pill pill--${tone}`}>{word}</span>
    </li>
  );
}

function Tasks({ detail, onOpen }: { detail: SetupDetail; onOpen?: (task: number) => void }) {
  const [all, setAll] = useState(false);
  const shown = all ? detail.tasks : detail.tasks.slice(0, SHOWN);
  const more = detail.tasks.length - shown.length;
  return (
    <div>
      <div className="sb-dr__h">
        Tasks behind these numbers <span>{detail.n}, newest first</span>
      </div>
      <ul className="sb-dr__list">
        {shown.map((t) => (
          <TaskItem key={`${t.run}-${t.task}`} line={t} onOpen={onOpen} />
        ))}
        {more > 0 && (
          <li className="sb-dr__more">
            <span />
            <button type="button" className="sb-dr__link sb-dr__link--mute" onClick={() => setAll(true)}>
              … {more} more
            </button>
            <span />
          </li>
        )}
      </ul>
    </div>
  );
}

function Context({ detail, noun }: { detail: SetupDetail; noun: string }) {
  const c = detail.context;
  const s = c.survival;
  return (
    <div>
      <div className="sb-dr__h">Context</div>
      <div className="sb-dr__kv">
        <span>messages per {noun}</span>
        <span>{decimals(c.messages_per_task)}</span>
        <span>clears / compacts per {noun}</span>
        <span>{decimals(c.clears_compacts_per_task)}</span>
        <span>survival after trunk</span>
        {s.state === "reached" ? (
          <span>{s.k} of {s.n} reached trunk</span>
        ) : (
          <span className="sb-mute">collecting</span>
        )}
      </div>
    </div>
  );
}

const HOW = {
  reopened: "reopened after met",
  reworked: "reworked after met",
  "not-reached-trunk": "never reached trunk after met",
} as const;

function Reviewer({ r }: { r: SetupReviewer }) {
  const verdicts = `${r.gave} verdict${r.gave === 1 ? "" : "s"}`;
  return (
    <div>
      <div className="sb-dr__h">As reviewer</div>
      {r.gave === 0 ? (
        <span>gave no verdicts</span>
      ) : (
        <span>
          gave {verdicts} · {r.met} met · {r.contradicted} later contradicted
          {r.first && ` (#${r.first.task} ${HOW[r.first.how]})`}
        </span>
      )}
      <span className="sb-dr__note">
        contradicted = reopened, reworked, or never reached trunk after a met verdict
      </span>
    </div>
  );
}

function Guardrail({ detail, noun }: { detail: SetupDetail; noun: string }) {
  const g = detail.guardrail;
  return (
    <div>
      <div className="sb-dr__h">
        Guardrail blocks{" "}
        <span>{g.state === "read" ? `${g.blocks} across ${g.tasks} ${noun}s` : "not available"}</span>
      </div>
      {g.state === "read" && g.latest && (
        <div className="sb-dr__txt">
          {g.latest.task !== null && (
            <>
              <span className="sb-dr__id">#{g.latest.task}</span> ·{" "}
            </>
          )}
          {g.latest.what} · {clock(g.latest.at_ms)}
        </div>
      )}
    </div>
  );
}

const span = (ms: number) => (ms > 0 ? duration(ms) : "0");

function share(x: number | null) {
  if (x === null) return "collecting";
  const pct = Math.round(x * 100);
  return `${pct === 0 && x > 0 ? "<1" : pct}% of seat time`;
}

function Availability({ a }: { a: SetupAvailability }) {
  return (
    <div className="sb-dr__full">
      <div className="sb-dr__h">Availability</div>
      {a.state === "read" ? (
        <>
          <div className="sb-dr__kv">
            <span>rate-limited</span>
            <span>{span(a.rate_limited_ms)}</span>
            <span>errored</span>
            <span>{span(a.errored_ms)}</span>
            <span>exited</span>
            <span>{a.exited}</span>
            <span>across {a.runs} run{a.runs === 1 ? "" : "s"}</span>
            <span>{share(a.share)}</span>
          </div>
          <span className="sb-dr__note">
            older rows without recorded runs show "availability: collecting (recorded from this version on)"
          </span>
        </>
      ) : (
        <span className="sb-mute">collecting (recorded from this version on)</span>
      )}
    </div>
  );
}

function HeadToHead({ detail }: { detail: SetupDetail }) {
  if (detail.head_to_head.length === 0) return null;
  return (
    <div className="sb-dr__full">
      <div className="sb-dr__h">Head-to-head</div>
      {detail.head_to_head.map((p) => (
        <span key={`${p.task}-${p.other}`}>
          #{p.task} {p.title}: {p.this} {p.this_what} · {p.other} {p.other_what}
        </span>
      ))}
      <span className="sb-dr__note">
        shown because this pair worked the same task; one task is an example, not a comparison
      </span>
    </div>
  );
}

export function Drill({
  row,
  filter,
  onOpenTask,
  detail: given = null,
}: {
  row: SetupRow;
  filter: ScoreboardFilter;
  onOpenTask?: (task: number) => void;
  detail?: SetupDetail | null;
}) {
  const [fetched, setFetched] = useState<SetupDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (given) return;
    let cancelled = false;
    scoreboardSetupDetail({ role: row.role, harness: row.harness, model: row.model }, filter.repo, filter.days)
      .then((d) => !cancelled && (setFetched(d), setError(null)))
      .catch((e) => !cancelled && setError(String(e)));
    return () => {
      cancelled = true;
    };
  }, [given, row.role, row.harness, row.model, filter.repo, filter.days]);
  const detail = given ?? fetched;
  const noun = row.role === "orch" ? "goal" : "task";

  if (!detail)
    return (
      <div className="sb-dr sb-dr--wait">
        {error ? <span className="sb-mute">could not read this setup: {error}</span> : "Reading the evidence"}
      </div>
    );
  return (
    <div className="sb-dr">
      <Tasks detail={detail} onOpen={onOpenTask} />
      <Context detail={detail} noun={noun} />
      <Reviewer r={detail.reviewer} />
      <Guardrail detail={detail} noun={noun} />
      <Availability a={detail.availability} />
      <HeadToHead detail={detail} />
    </div>
  );
}
