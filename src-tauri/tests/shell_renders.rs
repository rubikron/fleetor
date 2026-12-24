//! **The running shell renders** (WP-44, D-381; C63): the rail's project, runs and
//! views, the sheet primitive, the seat sheet and Stop fleet's confirm. Same shape
//! as `attention_renders.rs`; skips loudly without `esbuild` or `node`.

const PROBE: &str = "src-tauri/tests/shell_probe/render.tsx";
const COMPONENTS: [&str; 3] =
    ["ui/src/components/Sidebar.tsx", "ui/src/shell/sheets.tsx", "ui/src/shell/Canvas.tsx"];

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    let mut required = vec![PROBE];
    required.extend(COMPONENTS);
    render::probe(PROBE, &required, "shell render")
}

#[test]
fn the_rail_lists_the_project_its_runs_and_the_sheet_views() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_fleet");
    for needle in [
        "parser-config",
        ">Now<",
        "Config v1 cleanup",
        "All runs",
        ">Feed<",
        ">Tasks<",
        ">Integration<",
        ">Scoreboard<",
        ">Settings<",
    ] {
        assert!(rail.contains(needle), "the rail lost `{needle}`:\n{rail}");
    }
    assert!(
        rail.contains("rail__run rail__run--live rail__run--on"),
        "the live run is not marked on:\n{rail}"
    );
    for gone in [">Terminals<", ">History<", ">Home<"] {
        assert!(!rail.contains(gone), "the rail still offers `{gone}`:\n{rail}");
    }
    let tasks = markup(&all, "rail_tasks");
    assert!(tasks.contains("nav nav--active\""), "the open sheet's view is not active:\n{tasks}");
}

#[test]
fn a_run_that_cannot_reopen_says_why_and_does_nothing() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_fleet");
    let row =
        rail.split("rail__run rail__run--closed").nth(1).expect("the closed run renders closed");
    let row = &row[..row.find("</button>").expect("the row closes")];
    assert!(row.contains("disabled"), "a run that cannot reopen is clickable:\n{row}");
    assert!(
        row.contains("worker-2&#x27;s codex session was not archived"),
        "the reason is gone:\n{row}"
    );
}

#[test]
fn no_runs_means_no_all_runs_link() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_empty");
    assert!(!rail.contains("All runs") && !rail.contains(">Now<"), "{rail}");
}

#[test]
fn a_sheet_has_its_width_title_and_way_back() {
    let Some(all) = rendered() else { return };
    let sheet = markup(&all, "sheet_wide");
    assert!(sheet.contains("sheet sheet--wide"), "{sheet}");
    assert!(!sheet.contains("scrim"), "a full-view sheet has an overlay (D-384):\n{sheet}");
    assert!(
        sheet.contains("aria-label=\"Back to Overview\"") && sheet.contains(">←<"),
        "no way back:\n{sheet}"
    );
    assert!(
        sheet.contains(">Tasks<") && sheet.contains(">Esc<") && sheet.contains("board"),
        "{sheet}"
    );
}

#[test]
fn the_seat_sheet_holds_the_terminal_and_a_composer_for_that_seat() {
    let Some(all) = rendered() else { return };
    let seat = markup(&all, "seat_sheet");
    assert!(seat.contains("sheet sheet--seat"), "{seat}");
    assert!(seat.contains("codex · gpt-5"), "the seat's harness and model are gone:\n{seat}");
    assert!(seat.contains("pane-slot"), "no slot for the terminal:\n{seat}");
    assert!(seat.contains("Message worker-2…"), "the chat input does not target the seat:\n{seat}");
    assert!(!seat.contains("composer__target"), "a seat's composer offers a picker:\n{seat}");
    let off = markup(&all, "seat_sheet_off");
    assert!(off.contains("worker-4 is off in this fleet"), "{off}");
    assert!(
        !off.contains("composer") && !off.contains("pane-slot"),
        "an off seat has a terminal:\n{off}"
    );
}

#[test]
fn stop_fleet_asks_once_in_place() {
    let Some(all) = rendered() else { return };
    let asking = markup(&all, "stop_confirming");
    assert!(
        asking.contains(
            "Stop the fleet? Every seat stops; branches, worktrees and receipts are kept."
        ),
        "{asking}"
    );
    assert!(asking.contains(">Stop and review<") && asking.contains(">Keep running<"), "{asking}");
    let stopping = markup(&all, "stop_stopping");
    assert!(stopping.contains("Stopping…") && stopping.contains("disabled"), "{stopping}");
}

#[test]
fn the_panel_has_a_title_actions_and_a_body() {
    let Some(all) = rendered() else { return };
    let panel = markup(&all, "panel");
    assert!(
        panel.contains("panel__title\">Seats<") && panel.contains("act") && panel.contains("cards"),
        "{panel}"
    );
}

#[test]
fn the_live_run_counts_every_needs_you_item() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_needs");
    assert!(rail.contains("nav__count nav__count--attention\">3<"), "{rail}");
    assert!(rail.contains("3 waiting on you: limit, orch prompt, worker-2 pane"), "{rail}");
}

#[test]
fn seats_follow_the_launch_and_every_seat_orch_adds() {
    let Some(all) = rendered() else { return };
    let list = |key: &str| -> Vec<String> {
        all[key].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect()
    };
    assert_eq!(
        list("seats_grown"),
        ["worker-1", "worker-2", "worker-4", "worker-5", "worker-6"],
        "added seats join in slot order, once each, and orch is not a worker"
    );
    assert_eq!(
        list("seats_old_backend"),
        ["worker-1", "worker-2", "worker-4"],
        "no seats from the backend falls back to slots not off"
    );
    assert_eq!(list("seats_eight").len(), 8, "a fleet grows to the ceiling (D-247)");
}
