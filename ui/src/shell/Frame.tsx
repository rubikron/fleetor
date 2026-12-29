// The frame (D-307): three columns — the sidebar, the centre and the right
// panel — with drag handles between them. Double-clicking a handle resets it;
// icons hide the sidebar (⌘B) and the right panel. The right panel splits into
// its tab body over the bottom strip, and the strip folds to its tab row.

import { useCallback, useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";

export interface FrameSizes {
  /// Sidebar, right panel and bottom strip, in px.
  sb: number;
  rp: number;
  rb: number;
}

export interface FrameState extends FrameSizes {
  sbOff: boolean;
  rpOff: boolean;
  rbFolded: boolean;
}

export const FRAME_DEFAULTS: FrameState = { sb: 260, rp: 560, rb: 300, sbOff: false, rpOff: false, rbFolded: false };

const LIMITS: Record<keyof FrameSizes, [number, number]> = { sb: [200, 420], rp: [360, 4000], rb: [120, 640] };
const STORAGE_KEY = "fleetor:frame";

export const clampSize = (key: keyof FrameSizes, px: number) => Math.round(Math.min(LIMITS[key][1], Math.max(LIMITS[key][0], px)));

function readStored(): FrameState {
  try {
    const raw: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? "null");
    if (!raw || typeof raw !== "object") return FRAME_DEFAULTS;
    const r = raw as Partial<Record<keyof FrameState, unknown>>;
    const num = (k: keyof FrameSizes) => (typeof r[k] === "number" ? clampSize(k, r[k] as number) : FRAME_DEFAULTS[k]);
    const flag = (k: "sbOff" | "rpOff" | "rbFolded") => (typeof r[k] === "boolean" ? (r[k] as boolean) : FRAME_DEFAULTS[k]);
    return { sb: num("sb"), rp: num("rp"), rb: num("rb"), sbOff: flag("sbOff"), rpOff: flag("rpOff"), rbFolded: flag("rbFolded") };
  } catch {
    return FRAME_DEFAULTS;
  }
}

/// The panel may take all the width the centre's minimum leaves (D-494; `.frame` in styles.css).
const CENTRE_MIN_REM = 23;
function widestPanel(s: FrameState): number {
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize) || 18;
  return window.innerWidth - (s.sbOff ? 0 : s.sb) - CENTRE_MIN_REM * rem;
}

export interface FrameControls {
  state: FrameState;
  resize: (key: keyof FrameSizes, px: number) => void;
  reset: (key: keyof FrameSizes) => void;
  toggle: (key: "sbOff" | "rpOff" | "rbFolded") => void;
  set: (patch: Partial<FrameState>) => void;
}

export function useFrame(): FrameControls {
  const [state, setState] = useState<FrameState>(readStored);
  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
    } catch {
      /* the layout still works for the session */
    }
    // A column that changed width refits the terminals in it (L8).
    const id = window.setTimeout(() => window.dispatchEvent(new Event("resize")), 0);
    return () => window.clearTimeout(id);
  }, [state]);
  const resize = useCallback((key: keyof FrameSizes, px: number) => setState((s) => ({ ...s, [key]: clampSize(key, key === "rp" ? Math.min(px, widestPanel(s)) : px) })), []);
  const reset = useCallback((key: keyof FrameSizes) => setState((s) => ({ ...s, [key]: FRAME_DEFAULTS[key] })), []);
  const toggle = useCallback((key: "sbOff" | "rpOff" | "rbFolded") => setState((s) => ({ ...s, [key]: !s[key] })), []);
  const set = useCallback((patch: Partial<FrameState>) => setState((s) => ({ ...s, ...patch })), []);

  // ⌘B hides the sidebar, in the capture phase so a focused terminal can't swallow it.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || (e.code !== "KeyB" && e.key.toLowerCase() !== "b")) return;
      e.preventDefault();
      e.stopPropagation();
      toggle("sbOff");
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [toggle]);

  return { state, resize, reset, toggle, set };
}

/// A hairline that drags one measure. `sign` is +1 when moving right or down grows it.
function Handle({ axis, size, sign, onSize, onReset, label }: {
  axis: "x" | "y";
  size: number;
  sign: 1 | -1;
  onSize: (px: number) => void;
  onReset: () => void;
  label: string;
}) {
  const [drag, setDrag] = useState(false);
  const start = useRef<{ at: number; size: number } | null>(null);
  return (
    <div
      className={`frame__handle frame__handle--${axis} ${drag ? "frame__handle--drag" : ""}`}
      role="separator"
      aria-orientation={axis === "x" ? "vertical" : "horizontal"}
      aria-label={label}
      title={`${label}: drag to resize, double-click to reset`}
      // A drag or a double-click on the hairline never selects the page's text (found in WKWebView).
      onMouseDown={(e) => e.preventDefault()}
      onPointerDown={(e) => {
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        start.current = { at: axis === "x" ? e.clientX : e.clientY, size };
        document.documentElement.classList.add("frame-dragging");
        setDrag(true);
      }}
      onPointerMove={(e) => {
        if (!start.current) return;
        const moved = (axis === "x" ? e.clientX : e.clientY) - start.current.at;
        onSize(start.current.size + sign * moved);
      }}
      onPointerUp={() => {
        start.current = null;
        document.documentElement.classList.remove("frame-dragging");
        setDrag(false);
      }}
      onDoubleClick={onReset}
    />
  );
}

export const ICON = { viewBox: "0 0 16 16", fill: "none", stroke: "currentColor", strokeWidth: 1.6, strokeLinecap: "round" as const, strokeLinejoin: "round" as const, "aria-hidden": true };

/// The sidebar and panel icons from the spec.
export function PanelIcon({ side, onClick, label }: { side: "left" | "right"; onClick: () => void; label: string }) {
  return (
    <button type="button" className="ghost" onClick={onClick} title={label} aria-label={label}>
      <svg {...ICON}>
        <rect x="2" y="3" width="12" height="10" rx="2" />
        <path d={side === "left" ? "M6 3v10" : "M10 3v10"} />
      </svg>
    </button>
  );
}

export function ShareIcon() {
  return (
    <svg {...ICON} className="btn__icon">
      <path d="M8 10V2.5M5 5.5l3-3 3 3M3 9v4h10V9" />
    </svg>
  );
}

export function FoldIcon({ folded }: { folded: boolean }) {
  return (
    <svg {...ICON}>
      <path d={folded ? "m4 10 4-4 4 4" : "m4 6 4 4 4-4"} />
    </svg>
  );
}

interface FrameProps {
  frame: FrameControls;
  sidebar: ReactNode;
  centre: ReactNode;
  /// The right panel's top: its status row, pill tabs and tab body.
  panel: ReactNode;
  /// The bottom strip under the panel's body.
  strip: ReactNode;
  /// The centre's view takes the panel's width; the saved layout is untouched (D-499).
  noPanel?: boolean;
}

export function Frame({ frame, sidebar, centre, panel, strip, noPanel = false }: FrameProps) {
  const { resize, reset } = frame;
  const s = noPanel ? { ...frame.state, rpOff: true } : frame.state;
  const style = {
    "--sb": s.sbOff ? "0px" : `${s.sb}px`,
    "--rp": s.rpOff ? "0px" : `${s.rp}px`,
    "--rb": s.rbFolded ? "var(--strip-folded)" : `${s.rb}px`,
  } as CSSProperties;
  return (
    <div className={`frame ${s.sbOff ? "frame--sb-off" : ""} ${s.rpOff ? "frame--rp-off" : ""}`} style={style}>
      <aside className="frame__side" aria-hidden={s.sbOff || undefined}>
        {sidebar}
      </aside>
      {s.sbOff ? <div /> : <Handle axis="x" size={s.sb} sign={1} onSize={(px) => resize("sb", px)} onReset={() => reset("sb")} label="Sidebar width" />}
      <main className="frame__centre">{centre}</main>
      {s.rpOff ? <div /> : <Handle axis="x" size={s.rp} sign={-1} onSize={(px) => resize("rp", px)} onReset={() => reset("rp")} label="Panel width" />}
      <aside className="frame__right" aria-hidden={s.rpOff || undefined}>
        <section className="frame__panel">{panel}</section>
        {s.rbFolded ? <div /> : <Handle axis="y" size={s.rb} sign={-1} onSize={(px) => resize("rb", px)} onReset={() => reset("rb")} label="Strip height" />}
        <section className="frame__strip">{strip}</section>
      </aside>
    </div>
  );
}
