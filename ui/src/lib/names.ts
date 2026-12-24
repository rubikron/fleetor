// Display names for a seat's harness and model, as the prototype writes them (D-305).

const HARNESS: Record<string, string> = { "claude-code": "Claude Code", claude: "Claude Code" };

export const harnessName = (id: string) => HARNESS[id] ?? id;

/// `claude-opus-4-7` → `opus`; other vendors' ids are already short.
export const modelName = (id: string) => /^claude-([a-z]+)-/.exec(id)?.[1] ?? id;

export const seatLabel = (harness?: string | null, model?: string | null) =>
  [harness && harnessName(harness), model && modelName(model)].filter(Boolean).join(" · ");

/// A run label without its "repo — " prefix: the project row already names the repo.
export function goalTitle(label: string, target?: string | null): string {
  const repo = target?.split("/").filter(Boolean).pop();
  const prefix = repo ? `${repo} — ` : null;
  return prefix && label.startsWith(prefix) ? label.slice(prefix.length) : label;
}
