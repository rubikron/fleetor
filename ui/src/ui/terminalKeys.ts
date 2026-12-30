// The Mac's text keys inside a seat's terminal, as the bytes Claude Code, codex and
// opencode all read (D-517).

type Key = Pick<KeyboardEvent, "key" | "altKey" | "metaKey" | "ctrlKey" | "shiftKey">;

/// What `e` types into the terminal, or null when the terminal handles it itself.
export function terminalKey({ key, altKey, metaKey, ctrlKey, shiftKey }: Key): string | null {
  if (ctrlKey) return null;
  if (key === "Enter" && shiftKey && !altKey && !metaKey) return "\x1b\r";
  if (shiftKey || altKey === metaKey) return null;
  if (key === "ArrowLeft") return altKey ? "\x1bb" : "\x01";
  if (key === "ArrowRight") return altKey ? "\x1bf" : "\x05";
  return null;
}
