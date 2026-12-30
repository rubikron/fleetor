// Zoom and pan for the Map and the Timeline (D-499): Fit is 1, the most is 3.

export const ZOOM_MAX = 3;
const STEP = 1.25;

export const clampZoom = (k: number) => Math.min(ZOOM_MAX, Math.max(1, k));
export const stepZoom = (k: number, dir: 1 | -1) => clampZoom(dir > 0 ? k * STEP : k / STEP);

export interface MapZoom {
  k: number;
  x: number;
  y: number;
}
export const MAP_FIT: MapZoom = { k: 1, x: 0, y: 0 };

/// The content stays over the whole viewport.
export function clampPan(z: MapZoom, w: number, h: number): MapZoom {
  const inside = (v: number, size: number) => Math.min(0, Math.max(size * (1 - z.k), v));
  return { k: z.k, x: inside(z.x, w), y: inside(z.y, h) };
}

/// Zoom to `k` keeping the point (px, py) of the viewport where it is.
export function zoomAt(z: MapZoom, k: number, px: number, py: number, w: number, h: number): MapZoom {
  const next = clampZoom(k);
  return clampPan({ k: next, x: px - ((px - z.x) / z.k) * next, y: py - ((py - z.y) / z.k) * next }, w, h);
}

export interface TimeZoom {
  k: number;
  /// The window's left edge once the operator has moved it; null follows the mode.
  from: number | null;
}
export const TIME_FIT: TimeZoom = { k: 1, from: null };

export interface Window {
  from: number;
  span: number;
}

/// The stretch of time on screen. `base` is the unzoomed window; `follow` keeps now at 84%.
export function timeWindow(z: TimeZoom, start: number, now: number, base: number, follow: boolean): Window {
  const span = base / z.k;
  const end = follow ? now + span * 0.16 : start + base;
  const auto = follow ? Math.max(start, now - span * 0.84) : Math.min(Math.max(start, now - span / 2), end - span);
  const from = z.from === null ? (z.k === 1 && !follow ? start : auto) : z.from;
  return { from: Math.min(Math.max(start, from), Math.max(start, end - span)), span };
}

/// Zoom time to `k` keeping the instant at fraction `at` of the window where it is.
export function zoomTime(z: TimeZoom, win: Window, k: number, at: number): TimeZoom {
  const next = clampZoom(k);
  if (next === 1) return TIME_FIT;
  const held = win.from + win.span * at;
  return { k: next, from: held - ((win.span * z.k) / next) * at };
}
