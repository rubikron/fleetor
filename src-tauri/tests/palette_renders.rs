//! The command palette (D-460) lists only what the UI already does, runs each
//! through its handler, filters on words and says so when nothing matches.

const PROBE: &str = "src-tauri/tests/palette_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(
        PROBE,
        &[PROBE, "ui/src/shell/CommandPalette.tsx", "ui/src/shell/paletteCommands.ts"],
        "Command palette render",
    )
}

fn strings(all: &serde_json::Value, key: &str) -> Vec<String> {
    all[key].as_array().expect(key).iter().map(|v| v.as_str().unwrap().to_string()).collect()
}

#[test]
fn every_command_runs_an_existing_handler_and_none_messages_an_agent() {
    let Some(all) = rendered() else { return };
    let calls = strings(&all, "calls");
    for want in [
        "go:home",
        "go:fleet",
        "review:c1",
        "go:history",
        "go:tasks",
        "go:feed",
        "go:integration",
        "go:scoreboard",
        "seat:orch",
        "seat:worker-1",
        "panel:landing",
        "strip:terminal",
        "new-fleet",
        "ask-stop",
        "sidebar",
        "panel",
        "theme",
    ] {
        assert!(calls.iter().any(|c| c == want), "{want} missing from {calls:?}");
    }
    let labels = strings(&all, "labels");
    assert!(
        labels.iter().any(|l| l == "Stop fleet | Fleet · asks first"),
        "Stop only opens its confirm: {labels:?}"
    );
    assert!(!labels.iter().any(|l| l.contains("Continue")), "Continue reopens a fleet: {labels:?}");
}

#[test]
fn a_goal_is_one_command_however_many_sittings() {
    let Some(all) = rendered() else { return };
    let labels = strings(&all, "labels");
    let invoices = labels.iter().filter(|l| l.starts_with("Invoices download as PDF")).count();
    assert_eq!(invoices, 1, "{labels:?}");
    assert!(labels.iter().any(|l| l == "Invoices download as PDF | Fleet · running"), "{labels:?}");
    assert!(labels.iter().any(|l| l == "Webhook retries back off | Fleet · review"), "{labels:?}");
}

#[test]
fn with_no_fleet_and_no_goals_only_what_works_is_listed() {
    let Some(all) = rendered() else { return };
    let idle = strings(&all, "idle");
    for gone in ["Stop fleet", "orch", "All fleets", "Tasks"] {
        assert!(!idle.iter().any(|l| l == gone), "{gone} with no fleet: {idle:?}");
    }
    assert!(idle.iter().any(|l| l == "New fleet"), "{idle:?}");
}

#[test]
fn typing_filters_on_words_and_selects_the_first_match() {
    let Some(all) = rendered() else { return };
    assert_eq!(strings(&all, "match_words"), ["Hide sidebar"]);
    assert_eq!(strings(&all, "match_case"), ["Webhook retries back off"]);
    let filtered = markup(&all, "filtered");
    assert_eq!(filtered.matches("role=\"option\"").count(), 2, "{filtered}");
    assert!(filtered.contains("aria-selected=\"true\"><span class=\"cp__label\">Feed</span><span class=\"cp__hint\">View"), "{filtered}");
    let open = markup(&all, "open");
    assert_eq!(open.matches("aria-selected=\"true\"").count(), 1, "{open}");
    assert!(open.contains("aria-selected=\"true\"><span class=\"cp__label\">Home"), "{open}");
}

#[test]
fn nothing_matching_says_so() {
    let Some(all) = rendered() else { return };
    let none = markup(&all, "none");
    assert!(none.contains("<p class=\"cp__none\">No commands match</p>"), "{none}");
    assert!(!none.contains("aria-activedescendant"), "{none}");
}

#[test]
fn the_palette_is_new_fleets_surface_with_a_hover_row_and_no_shadow() {
    let css = std::fs::read_to_string(render::root().join("ui/src/styles.css")).unwrap();
    let block = &css[css.find(".cp-scrim {").expect("palette styles")..];
    let block = &block[..block.find(".cp__none").unwrap()];
    assert!(block.contains("background: var(--dialog-scrim)"), "{block}");
    assert!(block.contains("border: 1px solid var(--border);"), "{block}");
    assert!(
        block.contains(".cp__row[aria-selected=\"true\"] { background: var(--hover); }"),
        "{block}"
    );
    assert!(block.contains(".cp__input:focus { border-color: var(--focus-ring)"), "{block}");
    assert!(block.contains("height: var(--grid-4);"), "rows are 32px: {block}");
    assert!(!block.contains("shadow"), "{block}");
}
