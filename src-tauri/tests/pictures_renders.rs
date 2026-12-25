//! **The overview's pictures render** (WP-44, D-382; C63): activity lanes from the
//! attention record and message times, goal tiles from the board. Same shape as
//! `attention_renders.rs`; skips loudly without `esbuild` or `node`.

const PROBE: &str = "src-tauri/tests/pictures_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(PROBE, &[PROBE, "ui/src/shell/Pictures.tsx"], "pictures render")
}

const NOW: i64 = 10_000_000;
const WINDOW: i64 = 90 * 60_000;

#[test]
fn lanes_clip_to_ninety_minutes_and_a_wordless_change_is_a_gap() {
    let Some(all) = rendered() else { return };
    let seg = &all["segments"];
    let w1 = seg["worker-1"].as_array().unwrap();
    assert_eq!(w1.len(), 2, "{w1:?}");
    assert_eq!(w1[0]["from"], NOW - WINDOW, "a change before the window starts at its edge");
    assert_eq!(w1[0]["band"], "work");
    assert_eq!(w1[1]["band"], "idle");
    assert_eq!(w1[1]["to"], NOW);
    let w2 = seg["worker-2"].as_array().unwrap();
    assert_eq!((w2[0]["band"].as_str(), w2[1]["band"].as_str()), (Some("quiet"), Some("hot")));
    assert!(seg["worker-3"].as_array().unwrap().is_empty(), "no word draws nothing");
}

#[test]
fn only_needs_you_takes_colour_and_the_lanes_have_no_heading_or_stems() {
    let Some(all) = rendered() else { return };
    let lanes = markup(&all, "lanes");
    assert_eq!(lanes.matches("lanes__band--hot").count(), 1, "{lanes}");
    assert!(lanes.contains("lanes__band lanes__band--quiet"), "{lanes}");
    assert!(!lanes.contains("lanes__stem"), "connector lines are back (D-307):\n{lanes}");
    assert!(!lanes.contains(">Activity<"), "the strip's tab already names the lanes:\n{lanes}");
    for label in [">orch<", ">worker-1<", ">worker-3<", "−90 m", ">now<"] {
        assert!(lanes.contains(label), "the lanes lost `{label}`:\n{lanes}");
    }
}

#[test]
fn a_tile_is_accepted_only_when_its_receipt_passed_and_merged() {
    let Some(all) = rendered() else { return };
    let states: Vec<(i64, String)> = all["tile_states"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p[0].as_i64().unwrap(), p[1].as_str().unwrap().to_string()))
        .collect();
    let of = |n: i64| states.iter().find(|(k, _)| *k == n).unwrap().1.clone();
    assert_eq!(of(2), "accepted");
    assert_eq!(of(3), "progress", "a failed receipt is not accepted even when merged");
    assert_eq!(of(4), "progress");
    assert_eq!(of(5), "todo");
}

#[test]
fn the_tiles_count_tasks_show_the_goal_and_mark_needs_you_owners() {
    let Some(all) = rendered() else { return };
    let tiles = markup(&all, "tiles");
    assert!(
        tiles.contains("<b>1<!-- --> of <!-- -->4</b> accepted")
            || tiles.contains("<b>1 of 4</b> accepted"),
        "{tiles}"
    );
    assert!(tiles.contains("The parser reads config v2"), "the goal's outcome is gone:\n{tiles}");
    assert!(!tiles.contains("Task 6 outcome"), "a dropped task has a tile:\n{tiles}");
    assert_eq!(tiles.matches("wblock--hot").count(), 2, "worker-2 owns two tiles:\n{tiles}");
    assert!(
        tiles.contains("wblock wblock--accepted") && tiles.contains("wblock wblock--todo"),
        "{tiles}"
    );
    assert!(tiles.contains(">unclaimed<"), "{tiles}");
    assert!(markup(&all, "tiles_empty").contains("No tasks yet."));
}

#[test]
fn an_approved_order_s_blocks_become_the_tiles() {
    let Some(all) = rendered() else { return };
    let order = &all["order_tiles"];
    assert_eq!(order["fromOrder"], true);
    let tiles = order["tiles"].as_array().unwrap();
    let states: Vec<&str> = tiles.iter().map(|t| t["state"].as_str().unwrap()).collect();
    assert_eq!(
        states,
        ["accepted", "progress", "todo"],
        "a block takes the state of the task with its outcome"
    );
    assert_eq!(
        tiles[1]["owner"], "worker-2",
        "a block found by its outcome's start names the task's owner"
    );
    assert_eq!(all["draft_tiles"], false, "a draft order leaves the board's tasks as the tiles");
}
