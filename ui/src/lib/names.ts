// Display names for a seat's harness and model, as the prototype writes them (D-305).

const HARNESS: Record<string, string> = { "claude-code": "Claude Code", claude: "Claude Code" };

export const harnessName = (id: string) => HARNESS[id] ?? id;

/// `claude-opus-4-7` → `opus`; other vendors' ids are already short.
export const modelName = (id: string) => /^claude-([a-z]+)-/.exec(id)?.[1] ?? id;

export const seatLabel = (harness?: string | null, model?: string | null) =>
  [harness && harnessName(harness), model && modelName(model)].filter(Boolean).join(" · ");
