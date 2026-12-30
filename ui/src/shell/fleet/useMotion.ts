// Everything marked `data-flip` moves on a spring: a change halfway bends its path,
// it never restarts. New things fade in, removed ones fade out.

import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import type { Box } from "../../fleet/view/routes";

/// How quickly a spring settles: about a second at 6.5.
const PULL = 6.5;
const FADE_IN = { duration: 420, delay: 220, fill: "backwards", easing: "ease-out" } as const;
const FADE_OUT = { duration: 220, fill: "forwards", easing: "ease-in" } as const;
const AXES = ["x", "y", "w", "h"] as const;

interface Body {
  el: HTMLElement;
  rest: Box;
  /// The nearest marked box around it, whose movement it already shares.
  parent: string | null;
  /// How far it is from rest, and how fast that changes per second.
  off: Box;
  speed: Box;
}

const still = (): Box => ({ x: 0, y: 0, w: 0, h: 0 });

/// Where `node` rests in `root`, unzoomed. Anything mid-move counts as already there.
export function restingBox(node: HTMLElement, root: HTMLElement): Box {
  let x = 0;
  let y = 0;
  for (let at: HTMLElement | null = node; at && at !== root; ) {
    x += at.offsetLeft;
    y += at.offsetTop;
    const up = at.offsetParent as HTMLElement | null;
    if (up && up !== root) {
      x += up.clientLeft;
      y += up.clientTop;
    }
    at = up;
  }
  return { x, y, w: node.offsetWidth, h: node.offsetHeight };
}

/// One step of a critically damped spring towards 0, exact for any `dt`.
export function spring(off: number, speed: number, dt: number): [number, number] {
  const c = speed + PULL * off;
  const decay = Math.exp(-PULL * dt);
  return [(off + c * dt) * decay, (speed - PULL * c * dt) * decay];
}

const sizes = (el: HTMLElement) => el.dataset.size;

function draw({ el, rest, off }: Body) {
  el.style.transform = off.x || off.y ? `translate(${off.x}px, ${off.y}px)` : "";
  if (sizes(el)) el.style.width = off.w ? `${rest.w + off.w}px` : "";
  if (sizes(el) === "both") el.style.height = off.h ? `${rest.h + off.h}px` : "";
}

/// What is moving right now, for whatever is drawn between the things that move.
export interface Motion {
  moving: () => boolean;
  /// How far `node` is from where it rests.
  shift: (node: HTMLElement) => Point;
}

/// A new thing fades in, except the parts of it that came from elsewhere or open out.
function fadeIn(node: HTMLElement, known: Map<string, Body>) {
  if (node.dataset.from) return;
  const carries = [...node.querySelectorAll<HTMLElement>("[data-flip]")].some((n) => known.has(n.dataset.flip!) || n.dataset.from);
  if (carries) for (const child of node.children) fadeIn(child as HTMLElement, known);
  else if (!known.has(node.dataset.flip ?? "")) node.animate?.([{ opacity: 0 }, {}], FADE_IN);
}

/// Marks: `data-flip` names a thing across moves, `data-size` ("width" or "both") lets its
/// size move too, `data-from` names what a new one opens out of.
export function useMotion(root: RefObject<HTMLElement>, reduced: boolean): RefObject<Motion> {
  const bodies = useRef(new Map<string, Body>());
  const width = useRef(0);
  const frame = useRef(0);

  const run = () => {
    if (frame.current) return;
    let last = performance.now();
    const step = (now: number) => {
      const dt = Math.min(0.05, Math.max(0, (now - last) / 1000));
      last = now;
      let moving = false;
      for (const body of bodies.current.values()) {
        const { off, speed } = body;
        if (AXES.every((a) => off[a] === 0 && speed[a] === 0)) continue;
        for (const a of AXES) [off[a], speed[a]] = spring(off[a], speed[a], dt);
        if (AXES.every((a) => Math.abs(off[a]) < 0.2 && Math.abs(speed[a]) < 2)) Object.assign(body, { off: still(), speed: still() });
        else moving = true;
        draw(body);
      }
      frame.current = moving ? window.requestAnimationFrame(step) : 0;
    };
    frame.current = window.requestAnimationFrame(step);
  };

  useLayoutEffect(() => {
    const el = root.current;
    if (!el || reduced || el.offsetWidth === 0) return;
    const was = bodies.current;
    // A resized window re-lays everything out at once; nothing should chase it.
    const fresh = was.size === 0 || width.current !== el.offsetWidth;
    width.current = el.offsetWidth;
    const marked = [...el.querySelectorAll<HTMLElement>("[data-flip]")];
    for (const node of marked) if (sizes(node)) node.style.width = node.style.height = "";

    const at = (body: Body | undefined): Point => {
      let [x, y] = [0, 0];
      for (let b = body; b; b = b.parent ? was.get(b.parent) : undefined) {
        x += b.off.x;
        y += b.off.y;
      }
      return body ? [body.rest.x + x, body.rest.y + y] : [0, 0];
    };
    const next = new Map<string, Body>();
    const carried = new Map<string, Point>();
    for (const node of marked) {
      const key = node.dataset.flip!;
      const parent = node.parentElement!.closest<HTMLElement>("[data-flip]")?.dataset.flip ?? null;
      const rest = sizes(node) === "both" ? restingBox(node.parentElement!, el) : restingBox(node, el);
      const old = was.get(key);
      const body: Body = { el: node, rest, parent, off: old?.off ?? still(), speed: old?.speed ?? still() };
      const [px, py] = (parent && carried.get(parent)) || [0, 0];
      const source = old ?? (node.dataset.from ? was.get(node.dataset.from) : undefined);
      if (fresh) Object.assign(body, { off: still(), speed: still() });
      else if (source) {
        const [x, y] = at(source);
        body.off = {
          x: x - rest.x - px,
          y: y - rest.y - py,
          w: sizes(node) ? source.rest.w + source.off.w - rest.w : 0,
          h: sizes(node) === "both" ? source.rest.h + source.off.h - rest.h : 0,
        };
        for (const a of AXES) if (Math.abs(body.off[a]) < 0.2 && Math.abs(body.speed[a]) < 2) body.off[a] = body.speed[a] = 0;
      }
      if (!fresh && !old && !(parent && !was.has(parent))) fadeIn(node, was);
      carried.set(key, [px + body.off.x, py + body.off.y]);
      next.set(key, body);
    }
    if (!fresh)
      for (const [key, body] of was) {
        if (next.has(key) || body.el.isConnected || (body.parent && !next.has(body.parent))) continue;
        const [x, y] = at(body);
        const ghost = body.el;
        for (const inner of ghost.querySelectorAll<HTMLElement>("[data-seat]")) inner.style.visibility = "hidden";
        for (const node of [ghost, ...ghost.querySelectorAll<HTMLElement>("*")]) for (const name of ["data-flip", "data-seat", "data-from"]) node.removeAttribute(name);
        ghost.setAttribute("aria-hidden", "true");
        ghost.inert = true;
        Object.assign(ghost.style, { position: "absolute", margin: "0", pointerEvents: "none", transform: "", left: `${x}px`, top: `${y}px`, width: `${body.rest.w}px`, height: `${body.rest.h}px` });
        el.append(ghost);
        const gone = () => ghost.remove();
        if (ghost.animate) ghost.animate([{}, { opacity: 0 }], FADE_OUT).finished.then(gone, gone);
        else gone();
      }
    bodies.current = next;
    for (const body of next.values()) draw(body);
    if ([...next.values()].some(({ off, speed }) => AXES.some((a) => off[a] !== 0 || speed[a] !== 0))) run();
  });

  useEffect(() => () => {
    window.cancelAnimationFrame(frame.current);
    frame.current = 0;
  }, []);

  return useRef<Motion>({
    moving: () => frame.current !== 0,
    shift: (node) => {
      let [x, y] = [0, 0];
      for (let key = node.closest<HTMLElement>("[data-flip]")?.dataset.flip; key; ) {
        const body = bodies.current.get(key);
        x += body?.off.x ?? 0;
        y += body?.off.y ?? 0;
        key = body?.parent ?? undefined;
      }
      return [x, y];
    },
  });
}

type Point = [number, number];
