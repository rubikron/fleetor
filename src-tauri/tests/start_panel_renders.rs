//! The first screen renders each of its states (WP-43, D-360, D-362, D-194): no goal box,
//! one fleet line, Start with what it does, the dirty-folder note, and the no-CLI setup
//! message in place of Start. Rendered through `tests/start_probe/render.tsx`.

const COMPONENT: &str = "ui/src/components/Homepage.tsx";
const PROBE: &str = "src-tauri/tests/start_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(PROBE, &[PROBE, COMPONENT], "start-panel render")
}

#[test]
fn the_first_screen_has_no_goal_box_and_one_fleet_line() {
    let Some(all) = rendered() else { return };
    for key in ["no_folder", "ready", "dirty"] {
        let m = markup(&all, key);
        assert!(!m.contains("<textarea"), "`{key}` has a goal box (D-360):\n{m}");
        assert!(!m.contains("What are you taking on"), "`{key}` asks for the goal (D-360):\n{m}");
        assert!(
            m.contains("Fleet · orch <span class=\"mono\">alpha-cli</span> · 3 worker"),
            "`{key}`:\n{m}"
        );
        assert!(!m.contains("seat-row__model"), "`{key}` shows a model picker unasked:\n{m}");
    }
}

#[test]
fn start_waits_for_a_folder_and_says_what_it_does() {
    let Some(all) = rendered() else { return };
    let empty = markup(&all, "no_folder");
    assert!(empty.contains("No folder chosen"), "{empty}");
    assert!(empty.contains("disabled=\"\">Start <span"), "Start without a folder:\n{empty}");

    let ready = markup(&all, "ready");
    assert!(ready.contains("/Users/someone/code/my-repo"), "{ready}");
    assert!(ready.contains("<button class=\"start__primary\">Start <span"), "{ready}");
    assert!(ready.contains("Orch and three workers start in their own clone"), "{ready}");
    assert!(ready.contains("Logged in: alpha-cli"), "{ready}");
    assert!(ready.contains("network: defaults"), "{ready}");
    assert!(!ready.contains("uncommitted"), "a clean folder gets no note:\n{ready}");
}

#[test]
fn a_dirty_folder_gets_the_note_and_still_starts() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "dirty");
    assert!(m.contains("2 uncommitted changes"), "{m}");
    assert!(m.contains("a3f9c21"), "names the commit the fleet starts from:\n{m}");
    assert!(m.contains("<button class=\"start__primary\">Start <span"), "not a blocker:\n{m}");
}

#[test]
fn with_no_cli_installed_the_setup_message_replaces_start() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "none_installed");
    assert!(!m.contains("start__primary"), "Start still renders:\n{m}");
    assert!(m.contains("codex login"), "{m}");
    assert!(m.contains("Check again"), "{m}");
}

#[test]
fn a_seat_shows_the_prefills_reason_until_the_operator_changes_it() {
    let Some(all) = rendered() else { return };
    assert_eq!(markup(&all, "why_kept"), "spread across your plans");
    assert_eq!(markup(&all, "why_changed"), "your pick");
    assert_eq!(markup(&all, "why_none"), "(none)");
}

#[test]
fn the_worker_stepper_runs_to_the_seat_ceiling() {
    let Some(all) = rendered() else { return };
    let more = |m: &str| {
        let at = m.find(r#"aria-label="one more worker""#).expect("a + button");
        let tag = &m[m[..at].rfind('<').unwrap()..at + m[at..].find('>').unwrap()];
        tag.contains("disabled")
    };
    let four = markup(&all, "sheet_four");
    assert!(!more(&four), "four workers can grow:\n{four}");
    let eight = markup(&all, "sheet_eight");
    assert!(more(&eight), "eight is the ceiling (D-247):\n{eight}");
    assert!(eight.contains("worker 8"), "{eight}");
}

#[test]
fn change_opens_the_fleet_panel_inline_above_start() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "with_sheet");
    let (sheet, start) =
        (m.find("probe-sheet").expect("the panel"), m.find("start__primary").unwrap());
    assert!(sheet < start, "the panel sits under the fleet line, above Start (D-384):\n{m}");
    assert!(m.contains(">done</button>"), "the link closes it:\n{m}");
    assert!(!m.contains("scrim"), "no overlay:\n{m}");
}

#[test]
fn the_first_screen_names_harnesses_by_their_display_names() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "claude");
    assert!(m.contains("orch <span class=\"mono\">Claude Code</span>"), "{m}");
    assert!(m.contains("Logged in: Claude Code"), "{m}");
    assert!(!m.contains("claude-code"), "a harness id leaks:\n{m}");
}
