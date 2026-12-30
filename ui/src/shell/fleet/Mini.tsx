// The sidebar's miniature of the running fleet (D-499): the Map or the Timeline, small.

import { useMemo } from "react";
import { involves, shorten, stateAt, who, type LiveRead, type Prepared, type ViewState } from "../../fleet/view/model";
import { playRate, useTick } from "../../fleet/view/useFleetData";
import { useDraftView } from "../../fleet/view/choice";
import { ORCH, type PaneId } from "../../fleet/types";
import { talking } from "./shared";

/// Past these, the miniature counts what it leaves out.
const MAX_PARTS = 8;
const MAX_LANES = 10;

const num = (pane: PaneId) => pane.replace("worker-", "");

function MiniSaid({ st }: { st: ViewState }) {
  const m = st.msgs[st.msgs.length - 1];
  return (
    <span className="msaid">
      {m ? (
        <>
          <b>
            {who(m.from)} to {who(m.to)}
          </b>
          <span>{shorten(m.body, 80)}</span>
        </>
      ) : (
        <span>Waiting for your goal.</span>
      )}
    </span>
  );
}

export function MiniMap({ st }: { st: ViewState }) {
  const t = talking(st, 1000);
  const tag = (n: PaneId) => (
    <i key={n} className={`${t && involves(t, n) ? "talk " : ""}${st.seats[n].urgent ? "urgent" : ""}`}>
      {num(n)}
    </i>
  );
  const free = st.workers.filter((n) => !st.seats[n].task);
  const urgent = st.workers.find((n) => st.seats[n].urgent);
  const parts = st.parts.filter((p) => p.tasks.some((k) => k.state !== "dropped"));
  return (
    <>
      <span className="ma">
        {parts.slice(0, MAX_PARTS).map((p) => (
          <span className="mr" key={p.id}>
            <span>{p.name}</span>
            <span className="nums">{st.workers.filter((n) => st.seats[n].task?.part === p.id).map(tag)}</span>
          </span>
        ))}
      </span>
      {parts.length > MAX_PARTS && <span className="mfree">{parts.length - MAX_PARTS} more parts</span>}
      <span className="mfree">
        {free.length > 0 ? (
          <>No task{free.map(tag)}</>
        ) : urgent ? (
          <span className="fl-hot">
            {num(urgent)}: {st.seats[urgent].word}
          </span>
        ) : (
          "Numbers are workers"
        )}
      </span>
      <MiniSaid st={st} />
    </>
  );
}

export function MiniTimeline({ st }: { st: ViewState }) {
  const win = 30_000 * playRate(st.t - st.start);
  const from = Math.max(st.start, st.t - win);
  const pct = (t: number) => Math.max(0, Math.min(100, ((t - from) / win) * 100));
  const t = talking(st, 1000);
  // Past the cap, seats that need the operator keep their lane.
  const shown = [...st.workers]
    .sort((a, b) => Number(st.seats[b].urgent) - Number(st.seats[a].urgent))
    .slice(0, MAX_LANES);
  const lanes = [ORCH, ...st.workers.filter((n) => shown.includes(n))];
  const recent = st.msgs.filter((m) => m.t >= from);
  return (
    <>
      <span className="mb">
        {lanes.map((n) => {
          const seat = st.seats[n];
          const part = seat.task && st.parts.find((p) => p.id === seat.task!.part);
          return (
            <span className={`ml${t && involves(t, n) ? " talk" : ""}`} key={n}>
              <span>{n === ORCH ? ORCH : num(n)}</span>
              <span className="mt">
                {seat.history.map((h, i) => {
                  const a = pct(h.from);
                  const b = pct(Math.min(h.to ?? st.t, st.t));
                  return b - a > 0.5 ? <i key={i} className={h.state} style={{ left: `${a}%`, width: `${b - a}%` }} /> : null;
                })}
                {recent
                  .filter((m) => involves(m, n))
                  .slice(-12)
                  .map((m) => (
                    <u key={m.id} style={{ left: `${Math.min(98, pct(m.t))}%` }} />
                  ))}
              </span>
              <span className={seat.urgent ? "fl-hot" : ""}>
                {seat.urgent ? seat.word : n === ORCH ? (st.merging && st.merging.to === null ? "Merging" : "Goal") : (part?.name ?? "No task")}
              </span>
            </span>
          );
        })}
      </span>
      {st.workers.length > MAX_LANES && <span className="mfree">{st.workers.length - MAX_LANES} more workers</span>}
      <MiniSaid st={st} />
    </>
  );
}

export function FleetMini({ data, live, onOpen }: { data: Prepared; live: LiveRead; onOpen: () => void }) {
  const draft = useDraftView();
  const now = useTick(1000);
  const st = useMemo(() => stateAt(data, now, live, 4500 * playRate(now - data.start)), [data, live, now]);
  return (
    <button type="button" className="fl-mini" aria-label="Open the fleet view" onClick={onOpen}>
      {draft === "map" ? <MiniMap st={st} /> : <MiniTimeline st={st} />}
    </button>
  );
}
