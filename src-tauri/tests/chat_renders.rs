//! **The chat view renders** (WP-44, D-255, D-383; C63): messages, tool cards that
//! take their results, and the hints that send the operator to Terminal. Same
//! shape as `attention_renders.rs`; skips loudly without `esbuild` or `node`.

const PROBE: &str = "src-tauri/tests/chat_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(
        PROBE,
        &[PROBE, "ui/src/shell/ChatView.tsx", "ui/src/fleet/chat.ts"],
        "chat render",
    )
}

#[test]
fn a_tool_result_completes_its_card_instead_of_adding_one() {
    let Some(all) = rendered() else { return };
    let ids: Vec<&str> =
        all["merged_ids"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(ids, ["1:f0", "1:f1", "2.0", "tu1", "tu2", "3:t", "4", "5"]);
    assert_eq!(all["tu1_done"]["done"]["failed"], true);
    let full = markup(&all, "full");
    assert!(full.contains(">failed<") && full.contains("1 failed"), "{full}");
    assert!(full.contains(">running<"), "the unanswered tool lost its state:\n{full}");
}

#[test]
fn who_said_it_is_told_apart() {
    let Some(all) = rendered() else { return };
    let full = markup(&all, "full");
    assert!(full.contains("chat__fleet") && full.contains("fleet · <span>orch</span>"), "{full}");
    assert!(!full.contains("chat__who"), "a sender label on every reply is back (D-307):\n{full}");
    assert_eq!(
        full.matches("chat__bubble").count(),
        2,
        "the operator's composer and typed messages are both theirs:\n{full}"
    );
    assert!(full.contains("from the composer") && full.contains("typed in the TUI"), "{full}");
    assert!(full.contains("Context compacted") && full.contains("authentication_failed"), "{full}");
    assert!(full.contains("chat__prose"), "assistant text is not rendered as markdown:\n{full}");
}

#[test]
fn consecutive_tools_fold_into_one_worked_row() {
    let Some(all) = rendered() else { return };
    let full = markup(&all, "full");
    assert_eq!(full.matches("chat__work-sum").count(), 1, "{full}");
    assert!(
        full.contains(
            "Working · ran 1 command, edited 1 file · <span class=\"chat__failed\">1 failed</span>"
        ),
        "{full}"
    );
}

#[test]
fn a_quiet_open_turn_offers_the_terminal_and_never_claims_a_wait() {
    let Some(all) = rendered() else { return };
    assert_eq!(
        all["open_turn"],
        serde_json::json!([false, true, false]),
        "an error closes a turn; an unanswered tool keeps it open"
    );
    let quiet = markup(&all, "quiet");
    assert!(quiet.contains("No update for 45 s") && quiet.contains(">Open terminal<"), "{quiet}");
    assert!(
        !quiet.to_lowercase().contains("waiting for you"),
        "a slow tool is not a wait on the operator:\n{quiet}"
    );
    assert!(!markup(&all, "busy").contains("No update"), "a fresh update shows the hint");
    assert!(!markup(&all, "full").contains("No update"), "a finished turn shows the hint");
}

/// A reopened seat's old transcript ends on the operator's unanswered message: no
/// Thinking and no wait, only that the last run ended before a reply (D-483).
#[test]
fn a_turn_left_open_by_the_last_run_is_not_thinking() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "reopened");
    assert!(!m.contains(">Thinking<") && !m.contains("No update"), "{m}");
    assert!(m.contains("The last run ended before a reply."), "{m}");
}

#[test]
fn a_question_in_the_tui_is_said_plainly() {
    let Some(all) = rendered() else { return };
    let ask = markup(&all, "ask");
    assert!(ask.contains("A question is waiting in the terminal: Which branch?"), "{ask}");
    assert!(ask.contains("chat__banner--ask") && !ask.contains("No update"), "{ask}");
}

#[test]
fn an_open_permission_dialog_replaces_the_quiet_hint() {
    let Some(all) = rendered() else { return };
    let asked = markup(&all, "permission");
    assert!(
        asked.contains("Waiting for your permission in the terminal: Bash · git push"),
        "{asked}"
    );
    assert!(asked.contains("chat__banner--ask") && !asked.contains("No update"), "{asked}");
}

#[test]
fn an_empty_transcript_says_so() {
    let Some(all) = rendered() else { return };
    assert!(markup(&all, "empty").contains("Nothing in the transcript yet."));
}

#[test]
fn the_composer_shows_its_seat_read_only_beside_an_accent_send() {
    let Some(all) = rendered() else { return };
    let box_ = markup(&all, "composer");
    assert!(box_.contains("chat-input__seat\">orch · Claude Code · opus<"), "{box_}");
    assert!(box_.contains("chat-input__send") && box_.contains("aria-label=\"Send\""), "{box_}");
    assert!(
        !box_.contains("<select") && !box_.contains("composer__target"),
        "a picker is back:\n{box_}"
    );
    let css = std::fs::read_to_string(render::root().join("ui/src/styles.css")).expect("css reads");
    assert!(
        css.contains("background: var(--accent); color: var(--on-accent);"),
        "send is not the accent square"
    );
}

#[test]
fn an_open_turn_with_nothing_running_shows_thinking_and_a_timer() {
    let Some(all) = rendered() else { return };
    let thinking = markup(&all, "thinking");
    assert!(thinking.contains("chat__think-word\">Thinking<"), "{thinking}");
    assert!(thinking.contains("chat__think-timer mono\">14.9s<"), "{thinking}");
    assert!(!markup(&all, "busy").contains(">Thinking<"), "a running tool is not thinking");
    assert!(!markup(&all, "full").contains(">Thinking<"), "a finished turn still thinks");
}

#[test]
fn a_call_named_before_its_input_gets_its_target_and_result() {
    let Some(all) = rendered() else { return };
    let filled = all["filled"].as_array().unwrap();
    assert_eq!(filled.len(), 1, "{filled:?}");
    assert_eq!(filled[0]["what"], "cargo test");
    assert_eq!(filled[0]["done"]["output"], "ok");
}
