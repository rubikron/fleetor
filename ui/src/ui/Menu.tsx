// A select drawn in the app's own look (D-315): a button showing the picked label,
// and a fixed-position list, so a scrolling dialog never clips it.

import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

export interface MenuOption {
  value: string;
  /// Shown in the list.
  label: string;
  /// Shown on the closed button when picked; the list label otherwise.
  picked?: string;
  /// A heading drawn above the first option that carries it.
  group?: string;
  /// A logo before the group heading, and on the closed button when picked (in place of `before`).
  mark?: ReactNode;
  disabled?: boolean;
  title?: string;
}

const CHECK = (
  <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d="M3.5 8.5l3 3 6-7" />
  </svg>
);

export function Menu({
  label,
  value,
  options,
  onPick,
  className = "",
  before,
  after,
}: {
  label: string;
  value: string;
  options: MenuOption[];
  onPick: (value: string) => void;
  className?: string;
  before?: ReactNode;
  after?: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [box, setBox] = useState<{ left: number; top?: number; bottom?: number; width: number; max: number } | null>(null);
  const btn = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const current = options.find((o) => o.value === value);

  useLayoutEffect(() => {
    if (!open || !btn.current) return;
    const r = btn.current.getBoundingClientRect();
    const below = window.innerHeight - r.bottom - 12;
    const above = r.top - 12;
    const up = below < 180 && above > below;
    setBox({ left: r.left, width: r.width, max: Math.max(120, up ? above : below), ...(up ? { bottom: window.innerHeight - r.top + 4 } : { top: r.bottom + 4 }) });
    setActive(options.findIndex((o) => o.value === value));
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!btn.current?.contains(t) && !list.current?.contains(t)) setOpen(false);
    };
    const size = [window.innerWidth, window.innerHeight];
    const close = () => {
      if (window.innerWidth !== size[0] || window.innerHeight !== size[1]) setOpen(false);
    };
    document.addEventListener("pointerdown", away, true);
    window.addEventListener("resize", close);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      window.removeEventListener("resize", close);
    };
  }, [open]);

  useEffect(() => {
    if (open && active >= 0) list.current?.querySelector(`[data-at="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  const pick = (at: number) => {
    const o = options[at];
    if (!o || o.disabled) return;
    setOpen(false);
    if (o.value !== value) onPick(o.value);
    btn.current?.focus();
  };
  const step = (by: number) => {
    let at = active;
    for (let n = 0; n < options.length; n++) {
      at = (at + by + options.length) % options.length;
      if (!options[at].disabled) break;
    }
    setActive(at);
  };
  const onKey = (e: KeyboardEvent) => {
    if (!open) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        setOpen(true);
      }
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setOpen(false);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      step(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      step(-1);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      pick(active);
    } else if (e.key === "Tab") setOpen(false);
  };

  return (
    <>
      <button
        ref={btn}
        type="button"
        className={`menu ${className}`.trim()}
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={onKey}
      >
        {current?.mark ?? before}
        <span className="menu__value">{current ? (current.picked ?? current.label) : ""}</span>
        {after}
      </button>
      {open && box && (
          <ul
            ref={list}
            className="menu__list"
            role="listbox"
            aria-label={label}
            style={{ left: box.left, top: box.top, bottom: box.bottom, minWidth: box.width, maxHeight: box.max }}
          >
            {options.map((o, at) => (
              <li key={o.value} role="presentation">
                {o.group && (at === 0 || options[at - 1].group !== o.group) && <div className="menu__group">{o.mark}{o.group}</div>}
                <div
                  role="option"
                  data-at={at}
                  aria-selected={o.value === value}
                  aria-disabled={o.disabled || undefined}
                  title={o.title}
                  className={`menu__opt${at === active ? " menu__opt--active" : ""}`}
                  onPointerMove={() => !o.disabled && setActive(at)}
                  onClick={() => pick(at)}
                >
                  <span className="menu__label">{o.label}</span>
                  {o.value === value && CHECK}
                </div>
              </li>
            ))}
          </ul>
      )}
    </>
  );
}
