//! **The Fleet view reads the fleet from the record** (D-499): parts, moments, message
//! lines, zoom, the typed answer and the sidebar's miniature.
//!
//! Same shape as `attention_renders.rs`; skips loudly without `esbuild` or `node`.

const COMPONENT: &str = "ui/src/shell/fleet/FleetView.tsx";
const PROBE: &str = "src-tauri/tests/fleet_view_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;
use serde_json::{json, Value};

fn rendered() -> Option<Value> {
    render::probe(PROBE, &[PROBE, COMPONENT], "fleet view")
}

#[test]
fn a_posted_task_joins_the_part_its_poster_held() {
    let Some(all) = rendered() else { return };
    assert_eq!(
        all["parts"],
        json!({"2": "t2", "3": "t3", "4": "t2", "5": "t5", "6": "t6", "9": "other"}),
    );
    assert_eq!(all["partNames"].as_array().unwrap().last().unwrap(), "Other work");
}

#[test]
fn a_past_moment_shows_only_what_had_happened() {
    let Some(all) = rendered() else { return };
    assert_eq!(all["earlyTasks"], 3);
    assert_eq!(all["earlyMoments"], json!(["Goal", "Claims"]));
    assert_eq!(
        all["moments"],
        json!(["Goal", "Claims", "Same file", "Better split", "Failed check", "Your call"]),
    );
    for say in all["says"].as_array().unwrap() {
        assert!(!say.as_str().unwrap().contains(".."), "{say}");
    }
    assert_eq!(all["emptyTasks"], false);
}

#[test]
fn a_refused_answer_leaves_the_question_open() {
    let Some(all) = rendered() else { return };
    assert_eq!(all["asking"], json!(["worker-2"]));
    assert_eq!(all["refused"], json!(["operator"]));
    assert_eq!(all["refusedAnswers"], json!([1, 0]));
    assert_eq!(all["replies"], json!([0, 1]), "a thank-you after an answer asks nothing");
    assert_eq!(
        all["workerWords"],
        json!(["worker-1:check failed", "worker-2:needs you", "worker-3:standby"])
    );
}

#[test]
fn message_lines_cross_no_card() {
    let Some(all) = rendered() else { return };
    assert_eq!(all["crossings"], json!([]));
    assert_eq!(all["slanted"], 0);
}

#[test]
fn zoom_holds_the_point_it_zooms_around() {
    let Some(all) = rendered() else { return };
    assert_eq!(all["zoomed"], json!([2, -100, -50]));
    assert_eq!(all["clamped"], json!([3, 1]));
    assert_eq!(all["heldBefore"], all["heldAfter"]);
}

#[test]
fn only_an_ask_or_a_workers_question_takes_a_typed_answer() {
    let Some(all) = rendered() else { return };
    assert_eq!(all["questions"], json!([true, true, false, false, true]));
    let open = markup(&all, "open");
    assert!(open.contains("placeholder=\"Type your answer\""), "{open}");
    assert!(open.contains("disabled=\"\""), "Send is live on an empty field:\n{open}");
    assert!(markup(&all, "choosing").contains("placeholder=\"Or type your own answer\""));
}

#[test]
fn a_typed_answer_goes_word_for_word_and_survives_a_failure() {
    let Some(all) = rendered() else { return };
    let words = "  Only after they confirm.\nThe address. ";
    assert_eq!(all["failed"], Value::Null);
    assert_eq!(all["keptText"], words);
    assert!(all["keptError"].as_str().unwrap().contains("not running"));
    assert_eq!(all["sent"], words);
    assert_eq!(all["emptied"], "");
    assert_eq!(all["blank"], Value::Null);
    assert_eq!(all["calls"].as_array().unwrap().len(), 2, "a blank answer was sent");
    assert_eq!(all["calls"][1][0], "fleet_send");
    assert_eq!(all["calls"][1][1]["target"], "worker-2");
    assert_eq!(all["calls"][1][1]["text"], words);
    let logged = &all["loggedCalls"];
    assert_eq!(logged[0][0], "fleet_send");
    assert_eq!(logged[1][0], "needs_you_resolve");
    assert_eq!(logged[1][1]["choice"], "answer");
    assert_eq!(all["askSent"], "Leave them out");
    let action = json!({ "action": "answer", "n": 12, "text": "Leave them out" });
    assert_eq!(all["askCalls"], json!([["fleet_ask", { "action": action }]]));
}

#[test]
fn the_miniature_names_parts_and_who_needs_you() {
    let Some(all) = rendered() else { return };
    let map = markup(&all, "miniMap");
    assert!(map.contains("Guest cart") && map.contains("Other work"), "{map}");
    let timeline = markup(&all, "miniTimeline");
    assert!(timeline.contains("check failed") && timeline.contains("needs you"), "{timeline}");
}
