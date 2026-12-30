// Pinch, ctrl or ⌘ + scroll, and drag on the Map and the Timeline (D-499). The app's own
// zoom is on the keyboard (ui/useZoom.ts) and is not touched.

import { useEffect, useRef, type RefObject } from "react";

interface Handlers {
  /// Zoom by `factor` around the pointer, in client coordinates.
  zoom: (factor: number, x: number, y: number) => void;
  /// Move by the pointer's travel; only asked while zoomed.
  drag: (dx: number, dy: number) => void;
  zoomed: boolean;
}

const DRAG_FROM = 4;

export function usePanZoom(ref: RefObject<HTMLElement>, handlers: Handlers): void {
  const latest = useRef(handlers);
  latest.current = handlers;
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    let at: { x: number; y: number; moved: boolean } | null = null;
    let pinch = 1;
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      latest.current.zoom(Math.exp(-Math.max(-50, Math.min(50, e.deltaY)) / 100), e.clientX, e.clientY);
    };
    // WebKit reports a trackpad pinch as gesture events, not as ctrl + wheel.
    const gesture = (e: Event) => {
      e.preventDefault();
      const g = e as Event & { scale: number; clientX: number; clientY: number };
      if (e.type === "gesturestart") pinch = 1;
      else {
        latest.current.zoom(g.scale / pinch, g.clientX, g.clientY);
        pinch = g.scale;
      }
    };
    const down = (e: PointerEvent) => {
      at = e.button === 0 && latest.current.zoomed ? { x: e.clientX, y: e.clientY, moved: false } : null;
    };
    const move = (e: PointerEvent) => {
      if (!at || !(e.buttons & 1)) return;
      const dx = e.clientX - at.x;
      const dy = e.clientY - at.y;
      if (!at.moved && Math.hypot(dx, dy) < DRAG_FROM) return;
      if (!at.moved) el.setPointerCapture?.(e.pointerId);
      at = { x: e.clientX, y: e.clientY, moved: true };
      latest.current.drag(dx, dy);
    };
    // The click that ends a drag selects nothing.
    const click = (e: MouseEvent) => {
      if (at?.moved) {
        e.preventDefault();
        e.stopPropagation();
      }
      at = null;
    };
    el.addEventListener("wheel", wheel, { passive: false });
    el.addEventListener("gesturestart", gesture);
    el.addEventListener("gesturechange", gesture);
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", move);
    el.addEventListener("click", click, true);
    return () => {
      el.removeEventListener("wheel", wheel);
      el.removeEventListener("gesturestart", gesture);
      el.removeEventListener("gesturechange", gesture);
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("click", click, true);
    };
  }, [ref]);
}
