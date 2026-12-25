// A tooltip (D-461): shown after a 400ms hover or on keyboard focus, kept inside the
// window, on the raised surface with a hairline and no arrow. By default it shows
// only when its child's text is cut off; `always` shows it regardless (bars, lanes).

import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

const DELAY_MS = 400;
const GAP = 6;
const MARGIN = 8;

interface TipProps {
  text: string;
  always?: boolean;
  children: ReactNode;
}

export function Tip({ text, always = false, children }: TipProps) {
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const id = useId();

  const show = (target: Element | null) => {
    if (!(target instanceof HTMLElement)) return;
    const cut = target.scrollWidth > target.clientWidth + 1 || target.scrollHeight > target.clientHeight + 1;
    if (!always && !cut) return;
    const r = target.getBoundingClientRect();
    setAt({ left: r.left, top: r.bottom + GAP });
  };
  const hide = () => {
    window.clearTimeout(timer.current);
    setAt(null);
  };
  useEffect(() => () => window.clearTimeout(timer.current), []);

  return (
    <span
      className="tip"
      aria-describedby={at ? id : undefined}
      onMouseEnter={(e) => {
        const target = e.currentTarget.firstElementChild;
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => show(target), DELAY_MS);
      }}
      onMouseLeave={hide}
      onFocus={(e) => show(e.currentTarget.firstElementChild)}
      onBlur={hide}
    >
      {children}
      {at && createPortal(<TipBox id={id} text={text} at={at} />, document.body)}
    </span>
  );
}

/// Measured at the window's left edge, where nothing squeezes it, then placed below
/// its anchor and nudged inside the window on every side.
function TipBox({ id, text, at }: { id: string; text: string; at: { left: number; top: number } }) {
  const box = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number } | null>(null);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const w = el.offsetWidth;
    const h = el.offsetHeight;
    const left = Math.max(MARGIN, Math.min(at.left, window.innerWidth - w - MARGIN));
    const top = at.top + h > window.innerHeight - MARGIN ? Math.max(MARGIN, at.top - h - 2 * GAP - 16) : at.top;
    setPos({ left, top });
  }, [at]);
  return (
    <div
      ref={box}
      id={id}
      role="tooltip"
      className="tip__box"
      style={pos ? { left: pos.left, top: pos.top } : { left: 0, top: 0, visibility: "hidden" }}
    >
      {text}
    </div>
  );
}
