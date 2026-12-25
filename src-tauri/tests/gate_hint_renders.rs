//! The start gate's setup hint renders as decided (WP-38 ticket 05; D-204, D-205).
//!
//! Bundles `tests/gate_hint_probe/render.tsx`, which mounts the real `SeatRow` with
//! synthetic setups, the same shape as `gate_seat_row_renders.rs`.

const COMPONENT: &str = "ui/src/components/SetupHintLine.tsx";
const PROBE: &str = "src-tauri/tests/gate_hint_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(PROBE, &[PROBE, COMPONENT], "gate-hint render")
}

/// n >= 5: confirmed with its interval, a price only when the cost is a price, runs, link.
#[test]
fn enough_data_reads_confirmed_interval_price_runs_and_a_link() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "enough");
    let m = text(&html);
    assert!(m.contains("accepted · ~$0.31 per accepted task · 4 runs › Scoreboard"), "{m}");
    assert!(!m.contains("(45"), "the interval moved into the block: {m}");
    assert!(m.contains("7 of 9") && m.contains("45–94%"), "{m}");
    assert!(
        html.contains("sb-track") && html.contains("--lo:45") && html.contains("class=\"dot\""),
        "{html}"
    );
    assert!(html.contains("sb-wh--conf") && html.contains("seat-row__hint-link"), "{html}");
}

#[test]
fn a_cost_that_is_not_a_price_is_dropped_never_worded_on_the_gate() {
    let Some(all) = rendered() else { return };
    for key in ["tokens_only", "not_comparable", "not_available"] {
        let m = text(&markup(&all, key));
        assert!(m.contains("accepted · ") && m.contains(" runs › Scoreboard"), "{key}: {m}");
        assert!(markup(&all, key).contains("sb-track"), "{key} lost its track");
        for word in ["tokens only", "not comparable", "not available", "per accepted"] {
            assert!(!m.contains(word), "{key} printed `{word}`: {m}");
        }
    }
}

#[test]
fn under_five_it_says_tasks_so_far_with_a_link() {
    let Some(all) = rendered() else { return };
    let m = text(&markup(&all, "few"));
    assert!(m.contains("3 tasks so far › Scoreboard"), "{m}");
    assert!(!m.contains("accepted"), "{m}");
    let html = markup(&all, "few");
    assert!(html.contains("sb-pips") && !html.contains("sb-track"), "{html}");
    assert_eq!(html.matches("<i class=").count(), 3, "{html}");
    assert_eq!(html.matches("<i class=\"f\"").count(), 2, "filled for confirmed: {html}");
}

#[test]
fn no_row_says_no_history_and_has_no_link() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "none");
    assert!(text(&html).contains("no history for this setup"), "{html}");
    assert!(!html.contains("seat-row__hint-link"), "{html}");
}

#[test]
fn the_orchestrator_reads_goals() {
    let Some(all) = rendered() else { return };
    let few = text(&markup(&all, "orch_few"));
    assert!(few.contains("3 goals so far › Scoreboard"), "{few}");
    let enough = text(&markup(&all, "orch_enough"));
    assert!(
        enough.contains("4 of 6") && enough.contains("goals met · 2 runs › Scoreboard"),
        "{enough}"
    );
    assert!(markup(&all, "orch_enough").contains("sb-track"));
    assert!(markup(&all, "orch_few").contains("sb-pips"));
    assert!(!enough.contains('$'), "{enough}");
}

#[test]
fn a_seat_that_will_record_no_model_gets_no_line_and_a_loading_gate_none() {
    let Some(all) = rendered() else { return };
    for key in ["sentinel", "not_loaded"] {
        assert!(!markup(&all, key).contains("seat-row__hint"), "{key} showed a hint");
    }
}

#[test]
fn changing_the_model_changes_the_hint_from_the_same_data() {
    let Some(all) = rendered() else { return };
    let a = text(&markup(&all, "enough"));
    let b = text(&markup(&all, "same_data_other_model"));
    assert!(a.contains("7 of 9") && a.contains("accepted"), "{a}");
    assert!(b.contains("3 of 5") && b.contains("accepted"), "{b}");
    assert_ne!(a, b);
    let c = text(&markup(&all, "same_data_other_harness"));
    assert!(c.contains("no history for this setup"), "{c}");
}

#[test]
fn the_scoreboard_focus_shows_one_setup_and_a_removable_chip() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "focused_scoreboard");
    assert!(html.contains("sb-chip--focus"), "{html}");
    assert!(text(&html).contains("setup: worker · claude · claude-sonnet-4-6 ×"), "{html}");
    assert_eq!(html.matches("class=\"sb-row ").count(), 2, "head plus one row: {html}");
    assert!(!html.contains("no clear difference"), "{html}");
    let open = markup(&all, "unfocused_scoreboard");
    assert!(!open.contains("sb-chip--focus"), "{open}");
}

/// The record is read once, when the gate mounts: one effect with no dependencies, and
/// no seat or gate file reads it again.
#[test]
fn the_gate_reads_the_setups_once_and_never_per_seat() {
    let root = render::root();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).expect(p);
    let hook = read("ui/src/fleet/useScoreboard.ts");
    let gate_hook = &hook[hook.find("export function useGateSetups").expect("useGateSetups")..];
    assert_eq!(gate_hook.matches("scoreboardSetups(").count(), 1);
    assert!(gate_hook.contains("}, []);"), "the read must not depend on any seat");
    for file in ["ui/src/components/NewFleet.tsx", "ui/src/components/StartGate.tsx"] {
        assert!(!read(file).contains("scoreboardSetups"), "{file} reads the record itself");
    }
    assert!(read("ui/src/components/NewFleet.tsx").contains("setupHint(setups, \"orch\""));
}

/// The hint's markup, as the words an operator reads.
fn text(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
