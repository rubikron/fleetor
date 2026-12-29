// The Map (D-499): the goal's parts as boxes, the workers in them, and the messages
// between them.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type Dispatch, type SetStateAction } from "react";
import { along, pathOf, route, type Box, type End, type Point } from "../../fleet/view/routes";
import { involves, lit, type Seat, type ViewMsg } from "../../fleet/view/model";
import { MAP_FIT, clampPan, zoomAt, type MapZoom } from "../../fleet/view/zoom";
import { ORCH, OPERATOR, type PaneId } from "../../fleet/types";
import { Said, lastMsg, sel, talking, type ViewProps } from "./shared";
import { usePanZoom } from "./usePanZoom";

function SeatCard({ seat, view }: { seat: Seat; view: ViewProps }) {
  const { st, select, unit } = view;
  const t = talking(st, unit);
  const quiet = lit(st, select, { seat: seat.name }) ? "" : " fl-quiet";
  return (
    <button
      type="button"
      className={`fl-seat${t && involves(t, seat.name) ? " talk" : ""}${sel(select, "seat", seat.name)}${quiet}${seat.suspended ? " off" : ""}`}
      data-seat={seat.name}
      data-flip={seat.name}
      aria-pressed={select?.type === "seat" && select.id === seat.name}
      onClick={() => view.onPick("seat", seat.name)}
    >
      <span className="r1">
        <b>{seat.name}</b>
        <span className="hn">{seat.harness}</span>
      </span>
      <span className="r2" title={seat.task?.full}>
        {seat.task ? seat.task.title : seat.name === ORCH ? "Holds your goal" : "No task yet"}
      </span>
      <span className={`r3${seat.urgent ? " fl-hot" : ""}`}>{seat.word}</span>
    </button>
  );
}

/// Cards that changed part slide there.
function useFlip(map: React.RefObject<HTMLDivElement>, k: number, reduced: boolean) {
  const before = useRef(new Map<string, [number, number]>());
  useLayoutEffect(() => {
    const el = map.current;
    if (!el) return;
    const origin = el.getBoundingClientRect();
    const next = new Map<string, [number, number]>();
    for (const card of el.querySelectorAll<HTMLElement>("[data-flip]")) {
      const r = card.getBoundingClientRect();
      const now: [number, number] = [(r.left - origin.left) / k, (r.top - origin.top) / k];
      next.set(card.dataset.flip!, now);
      const was = before.current.get(card.dataset.flip!);
      if (!was || reduced || !card.animate) continue;
      const dx = was[0] - now[0];
      const dy = was[1] - now[1];
      if (Math.abs(dx) + Math.abs(dy) > 4)
        card.animate([{ transform: `translate(${dx}px,${dy}px)` }, { transform: "none" }], { duration: 350, easing: "ease-out" });
    }
    before.current = next;
  });
}

interface Wire {
  id: string;
  t: number;
  points: Point[];
}

/// The last few direct messages as lines, each with a dot travelling to whom it went.
function Wires({ map, sent, now, unit, reduced, width }: {
  map: React.RefObject<HTMLDivElement>;
  sent: ViewMsg[];
  now: () => number;
  unit: number;
  reduced: boolean;
  width: number;
}) {
  const [wires, setWires] = useState<Wire[]>([]);
  const dots = useRef(new Map<string, SVGCircleElement>());
  const drawn = useRef("");
  useLayoutEffect(() => {
    const el = map.current;
    if (!el) return;
    const origin = el.getBoundingClientRect();
    const k = el.offsetWidth ? origin.width / el.offsetWidth : 1;
    const box = (node: Element): Box => {
      const r = node.getBoundingClientRect();
      return { x: (r.left - origin.left) / k, y: (r.top - origin.top) / k, w: r.width / k, h: r.height / k };
    };
    const head = el.querySelector(".fl-hq");
    const grid = el.querySelector(".fl-regions");
    const free = el.querySelector(".fl-free");
    if (!head || !grid) return;
    const headBox = box(head);
    const said = head.querySelector(".fl-hsaid");
    const card = head.querySelector(".fl-seat");
    const layout = {
      partsTop: box(grid).y,
      headBottom: headBox.y + headBox.h,
      free: free ? box(free) : undefined,
      width: el.offsetWidth,
      stacked: !!said && !!card && box(said).y >= box(card).y + box(card).h,
    };
    const end = (pane: PaneId): End | null => {
      const node = el.querySelector(`[data-seat="${pane}"]`);
      if (!node) return null;
      const region = node.closest(".fl-region");
      return { card: box(node), region: region ? box(region) : undefined, kind: region ? "part" : node.closest(".fl-free") ? "free" : "head" };
    };
    const next = sent.flatMap((m) => {
      const a = end(m.from);
      const b = end(m.to);
      return a && b ? [{ id: m.id, t: m.t, points: route(a, b, layout) }] : [];
    });
    const key = JSON.stringify(next);
    if (key !== drawn.current) {
      drawn.current = key;
      setWires(next);
    }
  });
  useEffect(() => {
    if (wires.length === 0) return;
    let frame = 0;
    const step = () => {
      for (const wire of wires) {
        const dot = dots.current.get(wire.id);
        const u = reduced ? 1 : (now() - wire.t) / (1.4 * unit);
        if (!dot) continue;
        const [x, y] = along(wire.points, u);
        dot.setAttribute("cx", String(x));
        dot.setAttribute("cy", String(y));
        dot.style.display = u < 1 ? "" : "none";
      }
      frame = window.requestAnimationFrame(step);
    };
    step();
    return () => window.cancelAnimationFrame(frame);
  }, [wires, now, unit, reduced]);
  return (
    <svg className="fl-wires" aria-hidden="true" width={width}>
      {wires.map((w) => (
        <g key={w.id}>
          <path d={pathOf(w.points)} />
          <circle
            r={5}
            ref={(node) => {
              if (node) dots.current.set(w.id, node);
              else dots.current.delete(w.id);
            }}
          />
        </g>
      ))}
    </svg>
  );
}

export function MapView({ view, zoom, onZoom, now }: {
  view: ViewProps;
  zoom: MapZoom;
  onZoom: Dispatch<SetStateAction<MapZoom>>;
  now: () => number;
}) {
  const { st, select, unit, reduced, onPick } = view;
  const port = useRef<HTMLDivElement>(null);
  const map = useRef<HTMLDivElement>(null);
  useFlip(map, zoom.k, reduced);
  const size = () => {
    const el = port.current!;
    return [el.clientWidth, el.clientHeight] as const;
  };
  const local = (x: number, y: number) => {
    const r = port.current!.getBoundingClientRect();
    return [x - r.left, y - r.top] as const;
  };
  usePanZoom(port, {
    zoomed: zoom.k > 1,
    zoom: (factor, x, y) => onZoom((z) => zoomAt(z, z.k * factor, ...local(x, y), ...size())),
    drag: (dx, dy) => onZoom((z) => clampPan({ k: z.k, x: z.x + dx, y: z.y + dy }, ...size())),
  });
  // Double-clicking a part fills the view with it; again returns.
  const focus = useCallback(
    (region: HTMLElement) => {
      onZoom((z) => {
        if (z.k > 1) return MAP_FIT;
        const [w, h] = size();
        const k = Math.min(3, Math.max(1, (w / region.offsetWidth) * 0.95, 1));
        const fit = Math.min(k, Math.max(1.25, (Math.min(h, window.innerHeight * 0.7) / region.offsetHeight) * 0.95));
        return clampPan(
          { k: fit, x: w / 2 - (region.offsetLeft + region.offsetWidth / 2) * fit, y: Math.min(h, window.innerHeight * 0.7) / 2 - (region.offsetTop + region.offsetHeight / 2) * fit },
          w,
          h,
        );
      });
    },
    [onZoom],
  );

  const t = talking(st, unit);
  const top = lastMsg(st.msgs, (m) => [m.to, m.from].some((p) => p === ORCH || p === OPERATOR));
  const free = st.workers.filter((n) => !st.seats[n].task);
  const sent = st.msgs
    .filter((m) => m.to !== "all" && st.t - m.t < 3.5 * unit && lit(st, select, { msg: m }))
    .slice(-3);
  const q = (ok: boolean) => (ok ? "" : " fl-quiet");

  return (
    <div className={`fl-zoomport${zoom.k > 1 ? " zoomed" : ""}`} ref={port}>
      <div className="fl-map" ref={map} style={zoom.k > 1 ? { transform: `translate(${zoom.x}px,${zoom.y}px) scale(${zoom.k})` } : undefined}>
        <Wires map={map} sent={sent} now={now} unit={unit} reduced={reduced} width={map.current?.offsetWidth ?? 0} />
        <div className="fl-hq">
          <div className={`fl-you${t && involves(t, OPERATOR) ? " talk" : ""}`} data-seat={OPERATOR}>
            <b>You</b>
            <span>{st.handoffAt !== null ? "land it when ready" : "set the goal"}</span>
          </div>
          <SeatCard seat={st.seats[ORCH]} view={view} />
          <Said st={st} msg={top} cls="fl-hsaid" unit={unit} empty="Tell the fleet what you want." onPick={onPick} />
        </div>
        {free.length > 0 && (
          <div className="fl-free">
            <span className="fl-mute">No task</span>
            {free.map((n) => (
              <SeatCard key={n} seat={st.seats[n]} view={view} />
            ))}
          </div>
        )}
        <div className="fl-regions">
          {st.parts.map((p) => {
            const here = st.workers.filter((n) => st.seats[n].task?.part === p.id);
            const tasks = p.tasks.filter((k) => k.state !== "dropped");
            const done = tasks.filter((k) => k.state === "merged").length;
            const said = lastMsg(st.msgs, (m) => m.part === p.id && m.to !== "all") ?? lastMsg(st.msgs, (m) => m.part === p.id);
            const changed = st.changes.filter((c) => st.t - c.t < 6 * unit && st.tasks.get(c.task)?.part === p.id);
            if (tasks.length === 0 && changed.length === 0 && here.length === 0) return null;
            return (
              <div
                key={p.id}
                className={`fl-region${sel(select, "part", p.id)}${q(lit(st, select, { part: p.id }))}`}
                onDoubleClick={(e) => focus(e.currentTarget)}
              >
                <button type="button" className="fl-rhead" onClick={() => onPick("part", p.id)} title={p.full} aria-pressed={select?.type === "part" && select.id === p.id}>
                  <b>{p.name}</b>
                  <span>
                    {done} of {tasks.length} merged
                  </span>
                </button>
                <div className="fl-bar">
                  {tasks.map((k) => (
                    <i key={k.number} className={k.state} title={`${k.full}: ${k.state}`} />
                  ))}
                </div>
                {changed.length > 0 && (
                  <p className="fl-chg">{changed.map((c) => `${c.dropped ? "Dropped" : "New"}: ${st.tasks.get(c.task)!.title}`).join(". ")}</p>
                )}
                <div className="fl-seats">
                  {here.length > 0 ? here.map((n) => <SeatCard key={n} seat={st.seats[n]} view={view} />) : <p className="fl-vacant">Nobody here now</p>}
                </div>
                <Said st={st} msg={said} cls="fl-rsaid" unit={unit} empty="No talk yet" onPick={onPick} />
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

