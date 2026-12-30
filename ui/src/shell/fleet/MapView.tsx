// The Map (D-499): the goal's parts as boxes, the workers in them, and the messages
// between them.

import { useCallback, useEffect, useLayoutEffect, useRef, type Dispatch, type SetStateAction } from "react";
import { pathOf, route, type End } from "../../fleet/view/routes";
import { lit, type Seat, type ViewMsg, type ViewState } from "../../fleet/view/model";
import { MAP_FIT, clampPan, zoomAt, type MapZoom } from "../../fleet/view/zoom";
import { ORCH, OPERATOR, type PaneId } from "../../fleet/types";
import { Said, lastMsg, sel, talking, type ViewProps } from "./shared";
import { restingBox, useMotion, type Motion } from "./useMotion";
import { usePanZoom } from "./usePanZoom";

/// The sender lights up at once, the receiver when the line reaches it.
function lights(st: ViewState, unit: number, pane: PaneId): boolean {
  const m = talking(st, unit);
  return !!m && (m.from === pane || (m.to === pane && st.t - m.t >= (GROW / 1000) * unit));
}

function SeatCard({ seat, view }: { seat: Seat; view: ViewProps }) {
  const { st, select, unit } = view;
  const quiet = lit(st, select, { seat: seat.name }) ? "" : " fl-quiet";
  return (
    <button
      type="button"
      className={`fl-seat${lights(st, unit, seat.name) ? " talk" : ""}${sel(select, "seat", seat.name)}${quiet}${seat.suspended ? " off" : ""}`}
      data-seat={seat.name}
      data-flip={seat.name}
      data-size="width"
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

const NS = "http://www.w3.org/2000/svg";
/// Milliseconds a line takes to reach its receiver, and to leave.
const GROW = 1100;
const SHRINK = 520;
/// Seconds of the run a line stays.
const HOLD = 3.2;

const ease = (u: number) => (u < 0.5 ? 4 * u * u * u : 1 - (2 - 2 * u) ** 3 / 2);
const part = (from: number, now: number, length: number) => Math.min(1, Math.max(0, (now - from) / length));

interface Line {
  from: PaneId;
  to: PaneId;
  path: SVGPathElement;
  dot: SVGCircleElement;
  born: number;
  gone: number | null;
  d: string;
  length: number;
}

/// Where a line runs between two seats, wherever their cards are at this moment.
function router(el: HTMLElement, motion: Motion): ((from: PaneId, to: PaneId) => string) | null {
  const head = el.querySelector<HTMLElement>(".fl-hq");
  const grid = el.querySelector<HTMLElement>(".fl-regions");
  if (!head || !grid) return null;
  const box = (node: HTMLElement) => {
    const rest = restingBox(node, el);
    const [x, y] = motion.shift(node);
    return { ...rest, x: rest.x + x, y: rest.y + y };
  };
  const free = el.querySelector<HTMLElement>(".fl-free");
  const headBox = box(head);
  const said = head.querySelector<HTMLElement>(".fl-hsaid");
  const card = head.querySelector<HTMLElement>(".fl-seat");
  const layout = {
    gap: parseFloat(getComputedStyle(grid).columnGap) / 2 || 7,
    headBottom: headBox.y + headBox.h,
    free: free ? box(free) : undefined,
    width: el.offsetWidth,
    stacked: !!said && !!card && box(said).y >= box(card).y + box(card).h,
  };
  const end = (pane: PaneId): End | null => {
    const node = el.querySelector<HTMLElement>(`[data-seat="${pane}"]`);
    if (!node) return null;
    const region = node.closest<HTMLElement>(".fl-region");
    return { card: box(node), region: region ? box(region) : undefined, kind: region ? "part" : node.closest(".fl-free") ? "free" : "head" };
  };
  return (from, to) => {
    const a = end(from);
    const b = end(to);
    return a && b ? pathOf(route(a, b, layout)) : "";
  };
}

/// The last few direct messages: each a line that grows from its sender to its receiver
/// and leaves the same way.
function Wires({ map, motion, sent, reduced }: {
  map: React.RefObject<HTMLDivElement>;
  motion: React.RefObject<Motion>;
  sent: ViewMsg[];
  reduced: boolean;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const lines = useRef(new Map<string, Line>());
  const frame = useRef(0);

  const follow = () => {
    const path = map.current && motion.current && router(map.current, motion.current);
    if (!path) return;
    for (const line of lines.current.values()) {
      const d = path(line.from, line.to) || line.d;
      if (d === line.d) continue;
      line.d = d;
      line.path.setAttribute("d", d);
      line.length = line.path.getTotalLength?.() ?? 0;
    }
  };

  const draw = (now: number) => {
    const sliding = lines.current.size > 0 && !!motion.current?.moving();
    if (sliding) follow();
    let busy = sliding;
    for (const [id, line] of lines.current) {
      const u = reduced ? 1 : part(line.born, now, GROW);
      const left = line.gone === null ? 0 : reduced ? 1 : part(line.gone, now, SHRINK);
      if (left >= 1) {
        line.path.remove();
        line.dot.remove();
        lines.current.delete(id);
        continue;
      }
      if (u < 1 || line.gone !== null) busy = true;
      const head = ease(u);
      const tail = ease(left);
      line.path.setAttribute("stroke-dasharray", `0 ${tail} ${Math.max(0, head - tail)} 2`);
      line.dot.style.display = u < 1 && line.gone === null && line.d ? "" : "none";
      if (u < 1 && line.d) {
        const p = line.path.getPointAtLength(head * line.length);
        line.dot.setAttribute("cx", String(p.x));
        line.dot.setAttribute("cy", String(p.y));
      }
    }
    frame.current = busy ? window.requestAnimationFrame(draw) : 0;
  };

  useLayoutEffect(() => {
    if (!svg.current) return;
    const now = performance.now();
    const ids = new Set(sent.map((m) => m.id));
    for (const [id, line] of lines.current) if (!ids.has(id)) line.gone ??= now;
    for (const m of sent) {
      const known = lines.current.get(m.id);
      if (known) {
        known.gone = null;
        continue;
      }
      const path = document.createElementNS(NS, "path");
      const dot = document.createElementNS(NS, "circle");
      path.setAttribute("pathLength", "1");
      path.setAttribute("stroke-dasharray", "0 2");
      dot.setAttribute("r", "4");
      dot.style.display = "none";
      svg.current.append(path, dot);
      lines.current.set(m.id, { from: m.from, to: m.to as PaneId, path, dot, born: now, gone: null, d: "", length: 0 });
    }
    // The cards take their new places after this effect, so the lines are drawn a frame later.
    window.cancelAnimationFrame(frame.current);
    frame.current = lines.current.size === 0 ? 0 : window.requestAnimationFrame((at) => {
      follow();
      draw(at);
    });
  });
  useEffect(() => () => window.cancelAnimationFrame(frame.current), []);
  return <svg className="fl-wires" aria-hidden="true" ref={svg} />;
}

export function MapView({ view, zoom, onZoom }: {
  view: ViewProps;
  zoom: MapZoom;
  onZoom: Dispatch<SetStateAction<MapZoom>>;
}) {
  const { st, select, unit, reduced, onPick } = view;
  const port = useRef<HTMLDivElement>(null);
  const map = useRef<HTMLDivElement>(null);
  const motion = useMotion(map, reduced);
  const size = () => {
    const el = port.current!;
    return [el.clientWidth, el.clientHeight] as const;
  };
  const local = (x: number, y: number) => {
    const r = port.current!.getBoundingClientRect();
    return [x - r.left, y - r.top] as const;
  };
  // A pinch or a drag moves the Map with the hand; a button or a double-click glides there.
  const byHand = useRef(false);
  usePanZoom(port, {
    zoomed: zoom.k > 1,
    zoom: (factor, x, y) => {
      byHand.current = true;
      onZoom((z) => zoomAt(z, z.k * factor, ...local(x, y), ...size()));
    },
    drag: (dx, dy) => {
      byHand.current = true;
      onZoom((z) => clampPan({ k: z.k, x: z.x + dx, y: z.y + dy }, ...size()));
    },
  });
  const drawn = useRef(zoom);
  useLayoutEffect(() => {
    const el = port.current;
    if (!el || drawn.current === zoom) return;
    drawn.current = zoom;
    if (byHand.current || reduced) delete el.dataset.gliding;
    else el.dataset.gliding = "";
    byHand.current = false;
    const timer = window.setTimeout(() => delete el.dataset.gliding, 500);
    return () => window.clearTimeout(timer);
  }, [zoom, reduced]);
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

  const top = lastMsg(st.msgs, (m) => [m.to, m.from].some((p) => p === ORCH || p === OPERATOR));
  const free = st.workers.filter((n) => !st.seats[n].task);
  const sent = st.msgs
    .filter((m) => m.to !== "all" && m.to !== m.from && st.t - m.t < HOLD * unit && lit(st, select, { msg: m }))
    .slice(-3);
  const q = (ok: boolean) => (ok ? "" : " fl-quiet");

  return (
    <div className={`fl-zoomport${zoom.k > 1 ? " zoomed" : ""}`} ref={port}>
      <div className="fl-map" ref={map} style={zoom.k > 1 ? { transform: `translate(${zoom.x}px,${zoom.y}px) scale(${zoom.k})` } : undefined}>
        <Wires map={map} motion={motion} sent={sent} reduced={reduced} />
        <div className="fl-hq">
          <div className={`fl-you${lights(st, unit, OPERATOR) ? " talk" : ""}`} data-seat={OPERATOR}>
            <b>You</b>
            <span>{st.handoffAt !== null ? "land it when ready" : "set the goal"}</span>
          </div>
          <SeatCard seat={st.seats[ORCH]} view={view} />
          <Said key={top?.id ?? "none"} flip="said-head" st={st} msg={top} cls="fl-hsaid" unit={unit} empty="Tell the fleet what you want." onPick={onPick} />
        </div>
        {free.length > 0 && (
          <div className="fl-free">
            <span className="fl-mute" data-flip="free">
              No task
            </span>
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
                data-flip={`part-${p.id}`}
                className={`fl-region${sel(select, "part", p.id)}${q(lit(st, select, { part: p.id }))}`}
                onDoubleClick={(e) => focus(e.currentTarget)}
              >
                <i className="fl-frame" data-flip={`frame-${p.id}`} data-size="both" data-from={ORCH} />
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
                <Said key={said?.id ?? "none"} flip={`said-${p.id}`} st={st} msg={said} cls="fl-rsaid" unit={unit} empty="No talk yet" onPick={onPick} />
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}

