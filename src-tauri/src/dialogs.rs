//! Which harness dialog, if any, a pane's screen shows right now (D-485).
//!
//! Each pane keeps a terminal model fed the same bytes its pump emits, so the
//! question is asked of what is on screen, not of what once went past. A message
//! or command typed into an open dialog could answer it, so delivery refuses while
//! one is up and attention raises it for the operator, who answers it by hand.

use std::sync::{Arc, Mutex};

/// A pane's screen as a terminal would draw it.
pub type Screen = Arc<Mutex<vt100::Parser>>;

pub fn screen(rows: u16, cols: u16) -> Screen {
    Arc::new(Mutex::new(vt100::Parser::new(nonzero(rows), nonzero(cols), 0)))
}

pub fn resize(screen: &Screen, rows: u16, cols: u16) {
    if let Ok(mut parser) = screen.lock() {
        parser.set_size(nonzero(rows), nonzero(cols));
    }
}

pub fn feed(screen: &Screen, bytes: &[u8]) {
    if let Ok(mut parser) = screen.lock() {
        parser.process(bytes);
    }
}

/// The open dialog's name, for the refusal and the needs-you row.
pub fn open(screen: &Screen, harness: &str) -> Option<&'static str> {
    open_in(DIALOGS, screen, harness)
}

fn open_in(table: &[Dialog], screen: &Screen, harness: &str) -> Option<&'static str> {
    let guard = screen.lock().ok()?;
    let text = squash(&shown(&guard, harness));
    table
        .iter()
        .filter(|d| d.harness.is_none_or(|h| h == harness))
        .find(|d| d.all_of.iter().all(|m| text.contains(&squash(m))))
        .map(|d| d.name)
}

/// One dialog, known by words that are all on screen only while it is open.
struct Dialog {
    /// `HarnessSpec::name`, or `None` for words any harness draws.
    harness: Option<&'static str>,
    name: &'static str,
    all_of: &'static [&'static str],
}

/// Rows from the bottom a Claude Code or codex dialog sits in: both draw it in
/// place of the input box, so words higher up are transcript, not a dialog.
const BOTTOM_ROWS: usize = 16;

/// The text a dialog would be drawn in. opencode overlays its dialogs anywhere
/// on a full screen, so all of it.
fn shown(parser: &vt100::Parser, harness: &str) -> String {
    let screen = parser.screen();
    let (_, cols) = screen.size();
    let rows: Vec<String> = screen.rows(0, cols.get()).collect();
    if harness == "opencode" {
        return rows.join("\n");
    }
    let end = rows.iter().rposition(|r| !r.trim().is_empty()).map_or(0, |i| i + 1);
    rows[end.saturating_sub(BOTTOM_ROWS)..end].join("\n")
}

/// Matched with whitespace removed: TUIs pad and wrap their dialogs differently
/// at every width. Read from Claude Code 2.1.358, codex 0.170.0 and opencode
/// 2.2.5; two phrases where one could also be ordinary output.
const DIALOGS: &[Dialog] = &[
    cc("permission", &["Do you want to proceed?", "No, and tell Claude"]),
    cc("permission", &["make this edit to", "No, and tell Claude"]),
    cc("fetch permission", &["Do you want to allow Claude to fetch this content?"]),
    cc("network permission", &["Do you want to allow this connection?"]),
    cc("auto mode block", &["Blocked by auto mode: Run anyway?"]),
    cc("plan approval", &["Would you like to proceed?", "No, keep planning"]),
    cc("question", &["Type something else"]),
    cc("usage limit", &["Stop and wait for limit to reset"]),
    cc("usage credits", &["Continue with usage credits"]),
    cc("trial ended", &["Your Claude Code trial has ended."]),
    cc("survey", &["How is Claude doing this session?"]),
    cc("transcript survey", &["Can Anthropic look at your session transcript"]),
    cc("folder trust", &["Yes, I trust this folder", "No, exit"]),
    cc("MCP server approval", &["New MCP server found in this project"]),
    cc("resume choice", &["Resume from summary", "Resume full session as-is"]),
    cx("command approval", &["Would you like to run the following command?"]),
    cx("edit approval", &["Would you like to make the following edits?"]),
    cx("permissions approval", &["Would you like to grant these permissions?"]),
    cx("terminal input approval", &["Would you like to send input to the existing terminal?"]),
    cx("tool approval", &["Approve app tool call?"]),
    cx("plan approval", &["Implement this plan?", "No, stay in Plan mode"]),
    cx("question", &["Type your answer (optional)"]),
    cx("folder trust", &["Trust this folder?"]),
    cx("hook review", &["Hooks need review"]),
    cx("update", &["Update available!", "Skip until next version"]),
    cx("model switch", &["Use existing model"]),
    cx("rate limit model switch", &["Approaching rate limits", "Keep current model"]),
    cx("usage limit", &["Usage limit reached", "Notify owner?"]),
    cx("paused goal", &["Resume paused goal?"]),
    oc("permission", &["Permission required", "Allow once"]),
    oc("question", &["Type your own answer"]),
    oc("subscription offer", &["don't show again", "opencode.ai/go"]),
];

const fn cc(name: &'static str, all_of: &'static [&'static str]) -> Dialog {
    Dialog { harness: Some("claude-code"), name, all_of }
}

const fn cx(name: &'static str, all_of: &'static [&'static str]) -> Dialog {
    Dialog { harness: Some("codex"), name, all_of }
}

const fn oc(name: &'static str, all_of: &'static [&'static str]) -> Dialog {
    Dialog { harness: Some("opencode"), name, all_of }
}

fn squash(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn nonzero(n: u16) -> std::num::NonZeroU16 {
    std::num::NonZeroU16::new(n.max(1)).unwrap_or(std::num::NonZeroU16::MIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &[Dialog] = &[Dialog {
        harness: Some("claude-code"),
        name: "permission",
        all_of: &["Do you want to proceed?", "1. Yes"],
    }];

    fn drawn(bytes: &[u8]) -> Screen {
        let s = screen(24, 80);
        feed(&s, bytes);
        s
    }

    #[test]
    fn a_dialog_drawn_in_pieces_with_cursor_moves_is_open() {
        let s = drawn(b"\x1b[10;3HDo you want\x1b[10;15H to proceed?\x1b[11;3H1.  Yes");
        assert_eq!(open_in(TABLE, &s, "claude-code"), Some("permission"));
    }

    #[test]
    fn a_dialog_erased_from_the_screen_is_closed() {
        let s = drawn(b"Do you want to proceed?\r\n1. Yes");
        feed(&s, b"\x1b[2J\x1b[H> ");
        assert_eq!(open_in(TABLE, &s, "claude-code"), None);
    }

    #[test]
    fn another_harness_is_not_matched_by_its_words() {
        let s = drawn(b"Do you want to proceed?\r\n1. Yes");
        assert_eq!(open_in(TABLE, &s, "codex"), None);
    }

    #[test]
    fn a_claude_code_dialogs_words_high_in_the_transcript_are_not_a_dialog() {
        let mut bytes = b"Do you want to proceed?\r\n1. Yes\r\n".to_vec();
        for i in 0..20 {
            bytes.extend_from_slice(format!("line {i}\r\n").as_bytes());
        }
        let s = drawn(&bytes);
        assert_eq!(open_in(TABLE, &s, "claude-code"), None);
        assert_eq!(open(&s, "claude-code"), None);
    }

    #[test]
    fn the_real_table_knows_claude_codes_permission_dialog() {
        let s = drawn(b"> run tests\r\nDo you want to proceed?\r\n 1. Yes\r\n 2. No, and tell Claude what to do differently (esc)");
        assert_eq!(open(&s, "claude-code"), Some("permission"));
    }

    #[test]
    fn every_marker_has_to_be_on_screen() {
        let s = drawn(b"Do you want to proceed?");
        assert_eq!(open_in(TABLE, &s, "claude-code"), None);
    }
}
