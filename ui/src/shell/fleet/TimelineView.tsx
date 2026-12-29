// The Timeline (D-499): one lane a seat, its tasks as stretches and its messages as marks.

import { useLayoutEffect, useRef, useState, type Dispatch, type ReactNode, type SetStateAction } from "react";
import { lit, who, type Span, type ViewMsg } from "../../fleet/view/model";
import { TIME_FIT, clampZoom, timeWindow, zoomTime, type TimeZoom, type Window } from "../../fleet/view/zoom";
import { ORCH, OPERATOR, type PaneId } from "../../fleet/types";
import { Said, clock, rootScale, sel, type ViewProps } from "./shared";
import { usePanZoom } from "./usePanZoom";

/// The most marks drawn at once; a long run's older ones are a zoom or a pan away.
const MAX_MARKS = 400;

interface Props {
  view: ViewProps;
  zoom: TimeZoom;
  onZoom: Dispatch<SetStateAction<TimeZoom>>;
  whole: boolean;
  onWhole: (whole: boolean) => void;
  /// The run's length so far, and how much faster than life it replays.
  length: number;
  rate: number;
}

export function TimelineView({ view, zoom, onZoom, whole, onWhole, length, rate }: Props) {
  const { st, select, unit, onPick } = view;
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(800);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const read = () => el.clientWidth && setWidth(el.clientWidth);
    read();
    const seen = new ResizeObserver(read);
    seen.observe(el);
    return () => seen.disconnect();
  }, []);

  const r = rootScale();
  const narrow = width < 560 * r;
  const names = (narrow ? 90 : 116) * r;
  const W = Math.max(60, width - names - 2);
  const H = 46 * r;
  const base = whole ? Math.max(1000, length) : (narrow ? 22 : 36) * 1000 * rate;
  const win: Window = timeWindow(zoom, st.start, st.t, base, !whole);
  const px = W / win.span;
  const X = (t: number) => (t - win.from) * px;
  const rows: PaneId[] = [OPERATOR, ORCH, ...st.workers];
  const y = (pane: PaneId) => rows.indexOf(pane) * H + 34 * r;

  const track = () => box.current!.getBoundingClientRect().left + names;
  usePanZoom(box, {
    zoomed: zoom.k > 1,
    zoom: (factor, x) => onZoom((z) => zoomTime(z, win, z.k * factor, Math.min(1, Math.max(0, (x - track()) / W)))),
    drag: (dx) => onZoom((z) => ({ k: z.k, from: timeWindow(z, st.start, st.t, base, !whole).from - dx / px })),
  });
  // Double-clicking a lane shows the stretch it was busy in; again returns.
  const focus = (pane: PaneId) =>
    onZoom((z) => {
      if (z.k > 1) return TIME_FIT;
      const times = [
        ...(st.seats[pane]?.history.map((h) => h.from) ?? []),
        ...st.msgs.filter((m) => m.from === pane || m.to === pane).map((m) => m.t),
      ];
      if (times.length === 0) return z;
      const from = Math.min(...times);
      const span = Math.max(1000, Math.max(...times) - from);
      const k = clampZoom(Math.max(1.25, (base / span) * 0.9));
      return { k, from: from + span / 2 - base / k / 2 };
    });

  const bars = (pane: PaneId): ReactNode => {
    type Bar = { from: number; to: number | null; state?: Span["state"]; label: string; alt?: string; part?: string; task?: number };
    const list: Bar[] =
      pane === ORCH
        ? [
            st.drafting && { ...st.drafting, label: "Draft the order" },
            st.merging && { ...st.merging, label: "Merge and check", alt: "Merge" },
          ].filter((b): b is Exclude<typeof b, false | null> => !!b)
        : (st.seats[pane]?.history ?? []).map((h) => {
            const task = st.tasks.get(h.task);
            const prefix = h.state === "failed" ? "Failed: " : h.state === "passed" ? "Passed: " : "";
            return {
              ...h,
              label: prefix + (task?.title ?? `task ${h.task}`),
              alt: h.state === "passed" ? "Passed" : h.state === "failed" ? "Failed" : undefined,
              part: task?.part,
              task: h.task,
            };
          });
    return list.map((s, i) => {
      const end = Math.min(s.to ?? st.t, list[i + 1]?.from ?? st.t, st.t);
      const a = Math.max(0, X(s.from));
      const b = Math.min(W, X(end));
      if (b - a < 13 * r) return null;
      const fits = (t: string) => t.length * 6 * r + 8 <= b - a;
      const text = fits(s.label) ? s.label : s.alt && fits(s.alt) ? s.alt : !s.alt && b - a >= 40 * r ? s.label : "";
      if (s.state === "passed" && !text) return null;
      const quiet = lit(st, select, s.task === undefined ? { seat: ORCH } : { task: s.task }) ? "" : " fl-quiet";
      return (
        <button
          type="button"
          key={`${i}-${s.from}`}
          className={`fl-span ${s.state ?? ""}${quiet}`}
          style={{ left: a, width: b - a - 1 }}
          title={s.task === undefined ? s.label : st.tasks.get(s.task)?.full}
          aria-label={`${pane}: ${s.label}`}
          onClick={() => (s.part ? onPick("part", s.part) : onPick("seat", pane))}
        >
          {text}
        </button>
      );
    });
  };

  // Markers in one lane never touch: a later one moves right, and one pushed too far is left out.
  const marks = new Map<PaneId, ReactNode[]>();
  const lines: ReactNode[] = [];
  const edge = new Map<PaneId, number>();
  const shown = st.msgs.filter((m) => X(m.t) >= 4 && X(m.t) <= W + 1).slice(-MAX_MARKS);
  for (const m of shown) {
    const to = m.to !== "all" && rows.includes(m.to) ? m.to : null;
    if (!rows.includes(m.from)) continue;
    const x = Math.max(X(m.t), (edge.get(m.from) ?? -99) + 12 * r, (to ? (edge.get(to) ?? -99) : -99) + 12 * r);
    if (x - X(m.t) > 36 * r) continue;
    const dim = lit(st, select, { msg: m }) ? "" : " fl-quiet";
    const at = clock(m.t - st.start);
    const mark = (pane: PaneId, cls: string, label: string, msg: ViewMsg) => {
      const list = marks.get(pane) ?? [];
      list.push(
        <button
          type="button"
          key={`${msg.id}-${cls}`}
          className={`fl-mk ${cls}${dim}${sel(select, "thread", msg.thread)}`}
          style={{ left: x }}
          title={`${who(msg.from)} to ${who(msg.to)}: ${msg.body}`}
          aria-label={label}
          onClick={() => onPick("thread", msg.thread)}
        />,
      );
      marks.set(pane, list);
    };
    edge.set(m.from, x);
    if (to) edge.set(to, x);
    mark(m.from, m.to === "all" ? "all" : "from", `Message from ${who(m.from)} to ${who(m.to)} at ${at}`, m);
    if (to) {
      mark(to, "to", `Received by ${who(to)} at ${at}`, m);
      lines.push(<path key={m.id} className={`${dim}${st.t - m.t <= 3 * unit ? " new" : ""}`} d={`M${x},${y(m.from)}V${y(to)}`} />);
    }
  }

  let lastTick = -99;
  const ticks = st.moments.map((m, i) => {
    const x = X(m.t);
    if (x < 0 || x > W - 16) return null;
    lastTick = Math.max(x, lastTick + 14 * r);
    return (
      <span key={m.name} style={{ left: lastTick }} title={m.name}>
        {i + 1}
      </span>
    );
  });
  const recent = st.msgs.slice(-40).filter((m) => m.to !== "all" || st.t - m.t <= 5 * unit).slice(-3).reverse();
  const nowX = Math.min(W - 1, X(st.t));

  return (
    <div className="fl-tl" ref={box} style={{ "--names": `${names}px` } as React.CSSProperties}>
      <div className="fl-tlbar">
        <span className="fl-seg">
          {[false, true].map((v) => (
            <button key={String(v)} type="button" className={`fl-ctl${whole === v ? " on" : ""}`} aria-pressed={whole === v} onClick={() => onWhole(v)}>
              {v ? "Whole run" : "Follow now"}
            </button>
          ))}
        </span>
        <span className="fl-key">
          <i className="fl-mk from" />
          sends
          <i className="fl-mk to" />
          receives
          <i className="fl-mk all" />
          to everyone
        </span>
      </div>
      <div className="fl-ticks">{ticks}</div>
      <div className={`fl-lanes${zoom.k > 1 ? " zoomed" : ""}`} style={{ height: rows.length * H }}>
        <svg style={{ left: names, width: W, height: rows.length * H }} aria-hidden="true">
          {lines}
          <line x1={nowX} x2={nowX} y1={0} y2={rows.length * H} className="now" />
        </svg>
        {rows.map((pane) => {
          const seat = st.seats[pane];
          const part = seat?.task && st.parts.find((p) => p.id === seat.task!.part);
          return (
            <div className="fl-lane" key={pane} onDoubleClick={() => focus(pane)}>
              {!seat ? (
                <div className="fl-lname">
                  <b>you</b>
                </div>
              ) : (
                <button
                  type="button"
                  className={`fl-lname${sel(select, "seat", pane)}${lit(st, select, { seat: pane }) ? "" : " fl-quiet"}${seat.suspended ? " off" : ""}`}
                  onClick={() => onPick("seat", pane)}
                  aria-pressed={select?.type === "seat" && select.id === pane}
                >
                  <b>{pane}</b>
                  <span className={seat.urgent ? "fl-hot" : ""}>
                    {seat.urgent || seat.suspended ? seat.word : narrow && part ? part.name : seat.harness}
                  </span>
                </button>
              )}
              <div className="fl-track">
                {seat && bars(pane)}
                {marks.get(pane)}
              </div>
            </div>
          );
        })}
      </div>
      <div className="fl-recent">
        {[0, 1, 2].map((i) =>
          recent[i] ? <Said key={recent[i].id} st={st} msg={recent[i]} cls="fl-tsaid" unit={unit} empty="" onPick={onPick} /> : <span key={i} />,
        )}
      </div>
    </div>
  );
}
