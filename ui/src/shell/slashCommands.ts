// The chat's `/` menu (D-316): each harness's common commands, plus what the folder defines.
// Any slash command the operator types is sent, listed here or not.

export interface SlashCommand {
  name: string;
  about: string;
  /// The command takes text after it, so picking it completes and waits.
  arg?: boolean;
}

const CLAUDE_CODE: SlashCommand[] = [
  { name: "clear", about: "Start a new conversation" },
  { name: "compact", about: "Summarise the conversation so far", arg: true },
  { name: "model", about: "Switch model, e.g. /model sonnet", arg: true },
  { name: "context", about: "Show what fills the context" },
  { name: "cost", about: "Show usage for this session" },
  { name: "status", about: "Show version, model and account" },
  { name: "init", about: "Write a CLAUDE.md for this folder" },
  { name: "review", about: "Review a pull request", arg: true },
  { name: "memory", about: "Edit memory files (opens in the terminal)" },
  { name: "agents", about: "Manage subagents (opens in the terminal)" },
  { name: "mcp", about: "Manage MCP servers (opens in the terminal)" },
  { name: "permissions", about: "Manage tool permissions (opens in the terminal)" },
  { name: "help", about: "List every command (in the terminal)" },
];

const CODEX: SlashCommand[] = [
  { name: "new", about: "Start a new conversation" },
  { name: "compact", about: "Summarise the conversation so far" },
  { name: "model", about: "Switch model (opens in the terminal)" },
  { name: "approvals", about: "Choose what runs without asking (opens in the terminal)" },
  { name: "status", about: "Show session settings and usage" },
  { name: "diff", about: "Show the working tree's diff" },
  { name: "init", about: "Write an AGENTS.md for this folder" },
  { name: "review", about: "Review the current changes" },
];

const OPENCODE: SlashCommand[] = [
  { name: "new", about: "Start a new session" },
  { name: "compact", about: "Summarise the session so far" },
  { name: "models", about: "Switch model (opens in the terminal)" },
  { name: "sessions", about: "Switch session (opens in the terminal)" },
  { name: "undo", about: "Undo the last message" },
  { name: "redo", about: "Redo an undone message" },
  { name: "init", about: "Write an AGENTS.md for this folder" },
  { name: "help", about: "List every command (in the terminal)" },
];

/// `label` is the composer's seat line, e.g. "orch · Claude Code · opus".
export function builtinCommands(label: string | undefined): SlashCommand[] {
  const l = (label ?? "").toLowerCase();
  return l.includes("codex") ? CODEX : l.includes("opencode") ? OPENCODE : CLAUDE_CODE;
}

/// The text is a command still being named: a slash, then word characters only.
export function slashQuery(text: string): string | null {
  const m = /^\/([A-Za-z][\w:-]*)?$/.exec(text);
  return m ? (m[1] ?? "") : null;
}
