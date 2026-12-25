// The render probe behind `tests/chat_renders.rs` (WP-44): the real ChatView and
// the merge rule it draws from, with data only.

import { renderToStaticMarkup } from "react-dom/server";
import { ChatInput, ChatView, QUIET_HINT_MS } from "../../../ui/src/shell/ChatView";
import { mergeChat, turnOpen, type ChatItem } from "../../../ui/src/fleet/chat";

const NOW = 10_000_000;
const noop = () => {};
const ITEMS: ChatItem[] = [
  { id: "1:f0", kind: "fleet", from: "orch", to_all: false, text: "take #3" },
  { id: "1:f1", kind: "fleet", from: "operator", to_all: false, text: "from the composer" },
  { id: "2.0", kind: "assistant", text: "On it." },
  { id: "tu1", kind: "tool", name: "ran", what: "cargo test" },
  { id: "tu2", kind: "tool", name: "edited", what: "src/lib.rs" },
  { id: "tu1", kind: "tool_done", failed: true, output: "1 failed" },
  { id: "3:t", kind: "typed", text: "typed in the TUI" },
  { id: "4", kind: "divider", text: "Context compacted" },
  { id: "5", kind: "error", text: "authentication_failed" },
];
const merged = mergeChat([], ITEMS);
const filled = mergeChat([], [
  { id: "t9", kind: "tool", name: "ran", what: "" },
  { id: "t9", kind: "tool_what", what: "cargo test" },
  { id: "t9", kind: "tool_done", failed: false, output: "ok" },
]);
const open = mergeChat([], [{ id: "a", kind: "assistant", text: "x" }, { id: "t", kind: "tool", name: "ran", what: "slow" }]);
const ask = mergeChat([], [{ id: "q", kind: "ask", question: "Which branch?" }]);

const view = (items: typeof merged, quietMs: number, permission?: string) =>
  renderToStaticMarkup(
    <ChatView items={items} modifiedMs={NOW - quietMs} permission={permission} now={NOW} onTerminal={noop} />,
  );

console.log(
  JSON.stringify(
    {
      merged_ids: merged.map((i) => i.id),
      tu1_done: merged.find((i) => i.id === "tu1"),
      filled,
      open_turn: [turnOpen(merged), turnOpen(open), turnOpen(mergeChat(open, [{ id: "t", kind: "tool_done", failed: false, output: "" }]))],
      full: view(merged, 1000),
      quiet: view(open, QUIET_HINT_MS + 5000),
      busy: view(open, 1000),
      thinking: view([{ id: "9:t", kind: "typed", text: "go" }] as typeof merged, 14_900),
      // Reopened: the open turn's last write is older than this run (D-483).
      reopened: renderToStaticMarkup(
        <ChatView items={[{ id: "9:t", kind: "typed", text: "go" }] as typeof merged} modifiedMs={NOW - 2_586_000} permission={undefined} now={NOW} onTerminal={noop} runStart={NOW - 60_000} />,
      ),
      ask: view(ask, QUIET_HINT_MS + 5000),
      permission: view(open, QUIET_HINT_MS + 5000, "Bash · git push"),
      empty: view([], 0),
      composer: renderToStaticMarkup(<ChatInput pane="orch" label="orch · Claude Code · opus" />),
    },
    null,
    2,
  ),
);
