// The command palette (D-460): ⌘K on macOS, Ctrl+K elsewhere. Every command is a
// handler the UI already has; nothing here messages or starts an agent (D-110).

import { useEffect, useId, useMemo, useRef, useState } from "react";

export interface Command {
  id: string;
  label: string;
  /// Muted, on the right: a shortcut, or what kind of place it goes to.
  hint?: string;
  run: () => void;
}

export const isMac = typeof navigator !== "undefined" && /Mac/.test(navigator.platform);

/// Every word typed appears somewhere in the label or hint; order kept.
export function matchCommands(commands: Command[], query: string): Command[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return commands;
  return commands.filter((c) => {
    const text = `${c.label} ${c.hint ?? ""}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}

/// ⌘K (macOS) or Ctrl+K opens and closes it, in the capture phase like ⌘B. Off macOS
/// a focused terminal keeps Ctrl+K: it is the agent TUI's kill-to-end-of-line.
export function isPaletteKey(e: KeyboardEvent): boolean {
  if (e.code !== "KeyK" && e.key.toLowerCase() !== "k") return false;
  if (e.shiftKey || e.altKey) return false;
  if (isMac) return e.metaKey && !e.ctrlKey;
  if (!e.ctrlKey || e.metaKey) return false;
  return !(e.target instanceof Element && e.target.closest(".xterm"));
}

export function usePaletteKey(onToggle: () => void, enabled: boolean): void {
  useEffect(() => {
    if (!enabled) return;
    const onKey = (e: KeyboardEvent) => {
      if (!isPaletteKey(e)) return;
      e.preventDefault();
      e.stopPropagation();
      onToggle();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onToggle, enabled]);
}

interface CommandPaletteProps {
  commands: Command[];
  onClose: () => void;
  /// For the render probe and the shots: start with this typed.
  initialQuery?: string;
}

export function CommandPalette({ commands, onClose, initialQuery = "" }: CommandPaletteProps) {
  const [query, setQuery] = useState(initialQuery);
  const [at, setAt] = useState(0);
  const shown = useMemo(() => matchCommands(commands, query), [commands, query]);
  const list = useRef<HTMLUListElement>(null);
  const ids = useId();
  const more = () => {
    const el = list.current;
    if (el) el.classList.toggle("cp__list--more", el.scrollTop + el.clientHeight < el.scrollHeight - 1);
  };
  // Focus goes back where it was, a terminal included.
  const back = useRef(typeof document === "undefined" ? null : document.activeElement);
  useEffect(() => {
    const el = back.current;
    return () => {
      if (el instanceof HTMLElement && el.isConnected) el.focus();
    };
  }, []);
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
    more();
  }, [at, shown]);

  const run = (c: Command | undefined) => {
    if (!c) return;
    onClose();
    c.run();
  };
  const move = (by: number) => shown.length > 0 && setAt((i) => (i + by + shown.length) % shown.length);

  return (
    <div className="cp-scrim" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="cp" role="dialog" aria-modal="true" aria-label="Commands">
        <input
          className="cp__input"
          autoFocus
          role="combobox"
          aria-expanded="true"
          aria-controls={`${ids}-list`}
          aria-activedescendant={shown[at] ? `${ids}-${at}` : undefined}
          placeholder="Type a command"
          spellCheck={false}
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            const ctrl = e.ctrlKey && !e.metaKey && !e.altKey;
            if (e.key === "ArrowDown" || (ctrl && e.key === "n")) move(1);
            else if (e.key === "ArrowUp" || (ctrl && e.key === "p")) move(-1);
            else if (e.key === "Enter") run(shown[at]);
            else if (e.key === "Escape") onClose();
            else return;
            // Keeps Esc from also closing a document tab (useEscapeToPop).
            e.preventDefault();
            e.stopPropagation();
          }}
        />
        {shown.length === 0 ? (
          <p className="cp__none">No commands match</p>
        ) : (
          <ul className="cp__list" role="listbox" id={`${ids}-list`} ref={list} onScroll={more}>
            {shown.map((c, i) => (
              <li
                key={c.id}
                id={`${ids}-${i}`}
                className="cp__row"
                role="option"
                aria-selected={i === at}
                onMouseMove={() => i !== at && setAt(i)}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => run(c)}
              >
                <span className="cp__label">{c.label}</span>
                {c.hint && <span className="cp__hint">{c.hint}</span>}
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
