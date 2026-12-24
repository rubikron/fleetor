//! **The running shell renders** (WP-44, D-307; C63): the rail's project, runs and
//! views, the frame's columns, the seat and document tabs, the right panel and its
//! strip, the seat view and Stop fleet's confirm. Same shape
//! as `attention_renders.rs`; skips loudly without `esbuild` or `node`.

const PROBE: &str = "src-tauri/tests/shell_probe/render.tsx";
const COMPONENTS: [&str; 6] = [
    "ui/src/components/Sidebar.tsx",
    "ui/src/shell/sheets.tsx",
    "ui/src/shell/Canvas.tsx",
    "ui/src/shell/Frame.tsx",
    "ui/src/shell/Centre.tsx",
    "ui/src/shell/RightPanel.tsx",
];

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
    assert!(rail.contains(">No runs yet<"), "the prototype says so:\n{rail}");
    for view in ["Feed", "Tasks", "Integration"] {
        assert!(!rail.contains(&format!(">{view}<")), "{view} before any run:\n{rail}");
    }
    assert!(rail.contains(">Scoreboard<") && rail.contains(">Settings<"), "{rail}");
}

#[test]
fn the_rail_opens_with_the_wordmark() {
    let Some(all) = rendered() else { return };
    for key in ["rail_empty", "rail_fleet"] {
        let rail = markup(&all, key);
        assert!(rail.contains("rail__wordmark\">fLeetor<"), "D-303's wordmark is gone:\n{rail}");
    }
    assert!(markup(&all, "rail_fleet").contains(">Feed<"), "a project with runs lists its views");
}

#[test]
fn seats_are_named_as_the_prototype_names_them() {
    let Some(all) = rendered() else { return };
    assert_eq!(
        all["labels"],
        serde_json::json!([
            "Claude Code · opus",
            "Claude Code",
            "codex · gpt-5.1-codex",
            "opencode · kimi-k2"
        ])
    );
}

#[test]
fn a_reload_reattaches_the_running_fleet_and_never_relaunches() {
    let Some(all) = rendered() else { return };
    assert_eq!(
        all["boot_running"],
        serde_json::json!({"outcome": "attached", "steps": ["attached orch,worker-1,worker-2,worker-3"]}),
        "a running fleet must not be launched over"
    );
    assert_eq!(
        all["boot_fresh"],
        serde_json::json!({"outcome": "launched", "steps": ["launch spec"]})
    );
    let replay = &all["replay"];
    assert_eq!(replay["seen"], serde_json::json!([3, 7]), "the log replays oldest first");
    assert_eq!(replay["attached"]["replayedTo"], 7);
    assert_eq!(replay["attached"]["off"], serde_json::json!(["worker-4"]));
    assert!(replay["none"].is_null());
}

#[test]
fn a_document_tab_fills_the_centre_with_its_way_back() {
    let Some(all) = rendered() else { return };
    let sheet = markup(&all, "sheet_wide");
    assert!(sheet.starts_with("<section class=\"sheet\""), "{sheet}");
    assert!(!sheet.contains("scrim"), "a document tab has an overlay (D-384):\n{sheet}");
    assert!(
        sheet.contains("aria-label=\"Back to orch\"") && sheet.contains(">←<"),
        "no way back:\n{sheet}"
    );
    assert!(
        sheet.contains(">Tasks<") && sheet.contains(">Esc<") && sheet.contains("board"),
        "{sheet}"
    );
}

#[test]
fn a_seat_shows_its_chat_and_composer_and_its_terminal_lives_in_the_strip() {
    let Some(all) = rendered() else { return };
    let seat = markup(&all, "seat_view");
    assert!(seat.contains("seat-view"), "{seat}");
    assert!(seat.contains("Message worker-2…"), "the chat input does not target the seat:\n{seat}");
    assert!(!seat.contains("composer__target"), "a seat's composer offers a picker:\n{seat}");
    assert!(
        !seat.contains("pane-slot") && !seat.contains(">Terminal<"),
        "the terminal or the toggle is back in the centre (D-307):\n{seat}"
    );
    let off = markup(&all, "seat_view_off");
    assert!(off.contains("worker-4 is off in this fleet"), "{off}");
    assert!(!off.contains("composer"), "an off seat has a composer:\n{off}");
}

#[test]
fn the_frame_has_three_columns_with_handles_that_hide_and_fold() {
    let Some(all) = rendered() else { return };
    let open = markup(&all, "frame");
    assert!(open.contains("--sb:260px;--rp:560px;--rb:300px"), "{open}");
    for label in ["Sidebar width", "Panel width", "Strip height"] {
        assert!(open.contains(&format!("aria-label=\"{label}\"")), "no `{label}` handle:\n{open}");
    }
    assert!(open.contains("double-click to reset"), "{open}");
    let hidden = markup(&all, "frame_hidden");
    assert!(hidden.contains("frame--sb-off") && hidden.contains("frame--rp-off"), "{hidden}");
    assert!(hidden.contains("--rb:var(--strip-folded)"), "{hidden}");
    assert!(!hidden.contains("role=\"separator\""), "a hidden column keeps its handle:\n{hidden}");
    assert_eq!(all["frame_clamped"], serde_json::json!([200, 900, 300]));
}

#[test]
fn seats_and_documents_share_one_tab_strip() {
    let Some(all) = rendered() else { return };
    let tabs = markup(&all, "centre_tabs");
    assert!(tabs.contains("ctab ctab--on \">worker-1<"), "the selected seat is not on:\n{tabs}");
    assert!(
        tabs.contains("ctab  ctab--hot\">worker-2<"),
        "a seat that needs you is not coral:\n{tabs}"
    );
    assert!(tabs.contains("ctab__hint mono\">codex<"), "{tabs}");
    assert!(
        tabs.contains(">Tasks<") && tabs.contains(">Review<"),
        "the document tabs are gone:\n{tabs}"
    );
    assert!(tabs.contains("aria-label=\"Close Review\""), "{tabs}");
    let doc = markup(&all, "centre_tabs_doc");
    assert!(doc.contains(">Home<") && !doc.contains("ctab ctab--on\">Home"), "{doc}");
    assert!(doc.contains("ctab ctab--doc ctab--on"), "the shown document is not on:\n{doc}");
    let top = markup(&all, "centre_top");
    assert!(
        top.contains("ctop__title\">Invoice PDF export<")
            && top.contains("ctop__id mono\">run 09:40<"),
        "{top}"
    );
}

#[test]
fn a_document_tab_returns_to_the_tab_it_was_opened_from() {
    let Some(all) = rendered() else { return };
    let t = &all["tabs"];
    assert_eq!(t["review"]["docs"][1]["from"], t["tasks"]["active"], "the review remembers Tasks");
    assert_eq!(t["again"]["active"], t["tasks"]["active"], "the same document comes forward, once");
    assert_eq!(t["again"]["docs"].as_array().unwrap().len(), 2);
    assert_eq!(t["back"]["active"], t["tasks"]["active"], "← from the review lands on Tasks");
    assert_eq!(
        t["closedUnder"]["docs"][0]["from"],
        serde_json::Value::Null,
        "closing Tasks hands the review its opener"
    );
    assert_eq!(
        t["tasks"]["docs"][0]["from"],
        serde_json::Value::Null,
        "a tab from a seat returns to the seat"
    );
}

#[test]
fn the_right_panel_mounts_each_tab_by_id_over_the_strip() {
    let Some(all) = rendered() else { return };
    let panel = markup(&all, "right_panel");
    for tab in ["Overview", "Work", "Order", "Files", "Landing"] {
        assert!(panel.contains(&format!(">{tab}")), "no {tab} tab:\n{panel}");
    }
    assert!(panel.contains("ptab ptab--on\">Order<"), "{panel}");
    assert!(
        panel.contains("the order") && !panel.contains(">ov<"),
        "only the open tab's body mounts:\n{panel}"
    );
    assert!(panel.contains("ptab__n mono ptab__n--hot\">2<"), "{panel}");
    assert!(panel.contains("rtop__need\">2 need you<"), "{panel}");
    let strip = markup(&all, "strip_folded");
    for tab in ["Terminal", "Activity", "Feed"] {
        assert!(strip.contains(&format!(">{tab}<")), "no {tab} tab:\n{strip}");
    }
    assert!(
        strip.contains("aria-label=\"Open the strip\"") && strip.contains("hidden=\"\""),
        "{strip}"
    );
    assert!(strip.contains("btabs__who mono\">worker-2<"), "{strip}");
}

#[test]
fn stop_fleet_asks_once_in_place() {
    let Some(all) = rendered() else { return };
    let asking = markup(&all, "stop_confirming");
    for line in [
        "stop-confirm__title\">Stop the fleet?<",
        "your folder is untouched until you land.",
        "Two open blocks appear in the review as open, not failed.",
    ] {
        assert!(asking.contains(line), "the card lost `{line}`:\n{asking}");
    }
    let done = markup(&all, "stop_all_accepted");
    assert!(!done.contains("open block"), "{done}");
    assert!(asking.contains(">Stop and review<") && asking.contains(">Keep running<"), "{asking}");
    let stopping = markup(&all, "stop_stopping");
    assert!(stopping.contains("Stopping…") && stopping.contains("disabled"), "{stopping}");
    assert!(stopping.contains("One open block appears"), "{stopping}");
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
