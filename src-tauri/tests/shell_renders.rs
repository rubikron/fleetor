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
fn the_sidebar_has_the_specs_rows_in_order() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_fleet");
    let order = [
        ">parser-config<",
        ">Home<",
        ">New fleet<",
        "side__hair",
        ">Fleets<",
        ">Now<",
        ">Config v1 cleanup<",
        ">All fleets<",
        ">Views<",
        ">Tasks<",
        ">Feed<",
        ">Integration<",
        ">Scoreboard<",
        "aria-label=\"Settings\"",
    ];
    let mut at = 0;
    for needle in order {
        let found = rail[at..]
            .find(needle)
            .unwrap_or_else(|| panic!("`{needle}` missing or out of order:\n{rail}"));
        at += found + needle.len();
    }
    assert!(
        rail.contains("side__row side__row--on side__run--live"),
        "the live run is not the selected row:\n{rail}"
    );
    for gone in [">Terminals<", ">History<", "rail__live-dot", "Collapse"] {
        assert!(!rail.contains(gone), "the sidebar still has `{gone}`:\n{rail}");
    }
    let tasks = markup(&all, "rail_tasks");
    assert!(
        tasks.contains(
            "side__row side__row--on\" aria-current=\"true\"><span class=\"side__icon\"><svg"
        ) && tasks.contains(">Tasks<"),
        "the open document's view is not selected:\n{tasks}"
    );
}

#[test]
fn a_run_that_cannot_reopen_stays_one_line_with_its_reason_on_hover() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_fleet");
    let row = rail.split("side__run--closed").nth(1).expect("the closed run renders closed");
    let row = &row[..row.find("</button>").expect("the row closes")];
    assert!(row.contains("disabled"), "a run that cannot reopen is clickable:\n{row}");
    // The reason shows in the tooltip on hover, and is in the row for a screen reader (D-461).
    assert!(
        row.contains("class=\"vh\">Can’t reopen: worker-2&#x27;s codex session was not archived<"),
        "the reason is gone:\n{row}"
    );
    assert!(!row.contains("title="), "a native title doubles the tooltip:\n{row}");
}

#[test]
fn no_runs_means_no_all_runs_link() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_empty");
    assert!(!rail.contains("All fleets") && !rail.contains(">Now<"), "{rail}");
    assert!(rail.contains(">No fleets yet<"), "the prototype says so:\n{rail}");
    for view in ["Feed", "Tasks", "Integration"] {
        assert!(!rail.contains(&format!(">{view}<")), "{view} before any run:\n{rail}");
    }
    assert!(rail.contains(">Scoreboard<") && rail.contains("aria-label=\"Settings\""), "{rail}");
    assert!(
        rail.contains(
            "side__row side__row--on\" aria-current=\"true\"><span class=\"side__icon\"><svg"
        ),
        "Home is not selected:\n{rail}"
    );
}

#[test]
fn the_wordmark_marks_its_l_in_ink() {
    let Some(all) = rendered() else { return };
    for key in ["rail_empty", "rail_fleet"] {
        let rail = markup(&all, key);
        assert!(
            rail.contains("rail__wordmark\" aria-label=\"fLeetor\">f<em>L</em>eetor<"),
            "{rail}"
        );
    }
    let css = std::fs::read_to_string(render::root().join("ui/src/styles.css")).expect("css reads");
    assert!(
        css.contains(".rail__wordmark em { font-style: normal; color: inherit; }"),
        "the L takes a colour: the accent is for actions, selection and focus (D-312)"
    );
    assert!(
        css.contains("calc(var(--traffic-lights) + 0.9rem)"),
        "the wordmark crowds the traffic lights"
    );
}

#[test]
fn the_sidebar_foot_replaces_the_status_bar() {
    let Some(all) = rendered() else { return };
    let foot = markup(&all, "rail_foot");
    let foot = &foot[foot.find("side__foot").expect("a foot")..];
    assert!(foot.contains(">Claude Max<") && foot.contains(">82%<"), "{foot}");
    assert!(foot.contains("usage usage--reached") && foot.contains(">ChatGPT Pro<"), "{foot}");
    assert!(foot.contains(">orch + 3 live · 2 of 5 accepted · 50 m<"), "{foot}");
    assert!(foot.contains("aria-label=\"Settings\""), "the gear left the foot:\n{foot}");
    let app = std::fs::read_to_string(render::root().join("ui/src/App.tsx")).expect("app reads");
    assert!(!app.contains("StatusBar"), "the status bar is back (D-307)");
}

#[test]
fn a_shown_past_run_is_the_selected_row_and_an_untitled_live_run_takes_its_goal() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_review");
    assert!(
        !rail.contains("side__row side__row--on side__run--live"),
        "the live run stays selected:\n{rail}"
    );
    let row = rail.split(">Config v1 cleanup<").next().unwrap();
    assert!(
        row.rfind("side__row side__row--on") > row.rfind("side__run--live"),
        "the review's run is not selected:\n{rail}"
    );
    let untitled = markup(&all, "rail_untitled");
    assert!(untitled.contains(">CSV export for reports<"), "{untitled}");
}

#[test]
fn the_status_row_names_each_limit_against_its_cap() {
    let Some(all) = rendered() else { return };
    let limits = markup(&all, "limits");
    assert!(limits.contains("class=\"limitline\""), "{limits}");
    assert!(
        limits.contains("spend <!-- -->≤ <!-- -->$25") || limits.contains("spend ≤ $25"),
        "{limits}"
    );
    assert!(
        limits.contains("<b>50 m</b>/<!-- -->4 h") || limits.contains("<b>50 m</b>/4 h"),
        "{limits}"
    );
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
fn a_document_tab_has_one_header_the_tab_and_the_top_bar() {
    let Some(all) = rendered() else { return };
    let sheet = markup(&all, "sheet_wide");
    assert!(sheet.starts_with("<section class=\"sheet\""), "{sheet}");
    assert!(!sheet.contains("scrim"), "a document tab has an overlay (D-384):\n{sheet}");
    assert!(
        !sheet.contains("sheet__head") && !sheet.contains(">←<") && !sheet.contains(">Esc<"),
        "a second header is back under the tab:\n{sheet}"
    );
    assert!(sheet.contains("board"), "{sheet}");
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
    assert!(tabs.contains("ctab ctab--on\">worker-1<"), "the selected seat is not on:\n{tabs}");
    assert!(
        tabs.contains("ctab ctab--hot\">worker-2<"),
        "a seat that needs you is not coral:\n{tabs}"
    );
    assert!(tabs.contains("ctab__hint\">codex<"), "{tabs}");
    assert!(
        tabs.contains(">Tasks<") && tabs.contains(">Review<"),
        "the document tabs are gone:\n{tabs}"
    );
    assert!(tabs.contains("aria-label=\"Close Review\""), "{tabs}");
    let doc = markup(&all, "centre_tabs_doc");
    assert!(doc.contains(">Home<") && !doc.contains("ctab ctab--on\">Home"), "{doc}");
    let home = markup(&all, "centre_tabs_home_running");
    assert!(!home.contains(">orch<"), "Home is project scope, with no seat tabs (D-307):\n{home}");
    assert!(
        home.contains(">Tasks<span class=\"ctab__hint mono\"> 6</span>"),
        "a document tab lost its count:\n{home}"
    );
    assert!(home.contains("ctab ctab--on\">Home<"), "Home is not on:\n{home}");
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

#[test]
fn home_names_its_folder_and_goal_count() {
    let Some(all) = rendered() else { return };
    assert_eq!(
        all["home_meta"],
        serde_json::json!(["~/code/analytics · 3 fleets", null]),
        "a reopened run is the same goal"
    );
}

#[test]
fn the_sidebar_lists_one_row_per_goal_and_says_when_usage_shows() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_lineage");
    assert!(
        rail.contains(">Config v1, second sitting<") && !rail.contains(">Config v1<"),
        "a reopened goal is listed twice:\n{rail}"
    );
    assert!(rail.contains(">Lexer<"), "{rail}");
    assert!(
        rail.contains(">Plan usage shows once a fleet runs.<"),
        "no reading leaves a bare caption:\n{rail}"
    );
}

#[test]
fn a_suspended_seat_is_muted_and_suspend_asks_with_a_reason() {
    let Some(all) = rendered() else { return };
    let tabs = markup(&all, "tabs_suspended");
    assert!(
        tabs.contains("ctab ctab--off\">worker-3<span class=\"ctab__hint\">suspended<"),
        "{tabs}"
    );
    assert!(tabs.contains(">resumed · acts on its next message<"), "{tabs}");
    let ask = markup(&all, "suspend_ask");
    for line in [
        "stop-confirm__title\">Suspend worker-3?<",
        "its open claims are released.",
        "placeholder=\"suspended by the operator\"",
        ">Suspend<",
        ">Keep it running<",
        ">worker-3 is already suspended<",
    ] {
        assert!(ask.contains(line), "the ask lost `{line}`:\n{ask}");
    }
    assert_eq!(all["totals_suspended"], "orch + 3 live · 1 suspended · 2 of 5 accepted");
    assert!(
        ask.find(">Keep it running<") < ask.find(">Suspend<"),
        "the filled action is not last:\n{ask}"
    );
}

#[test]
fn a_suspended_seat_offers_no_composer() {
    let Some(all) = rendered() else { return };
    let seat = markup(&all, "seat_view_suspended");
    assert!(!seat.contains("chat-input"), "{seat}");
    assert!(
        seat.contains("worker-3<!-- --> is suspended. Resume it to send it a message.")
            || seat.contains("worker-3 is suspended. Resume it to send it a message."),
        "{seat}"
    );
}

#[test]
fn every_control_shares_one_set_of_states_and_stop_says_why_it_failed() {
    let Some(all) = rendered() else { return };
    let failed = markup(&all, "stop_failed");
    assert!(failed.contains("act-result act-result--bad stop-confirm__error\" role=\"alert\">Stop failed: the hub did not answer the stop<"), "{failed}");
    let css = std::fs::read_to_string(render::root().join("ui/src/styles.css")).expect("css reads");
    for rule in [
        ":hover:not(:disabled, [aria-disabled=\"true\"], [aria-busy=\"true\"]) { background-color: var(--hover); }",
        ":focus-visible {\n  outline: 1px solid var(--focus-ring);\n  outline-offset: 2px;\n}",
        ":is(:disabled, [aria-disabled=\"true\"]) { opacity: var(--disabled); cursor: default; }",
        // About 3.9:1 on a row in both themes (D-464).
        "--disabled: 0.45;",
        "--disabled: 0.55;",
        ".btn:disabled { opacity: var(--disabled); cursor: default; }",
        "transition: background-color var(--dur-base) var(--ease-out), border-color var(--dur-base) var(--ease-out), color var(--dur-base) var(--ease-out), opacity var(--dur-base) var(--ease-out);",
    ] {
        assert!(css.contains(rule), "the shared states lost `{rule}`");
    }
    assert!(!css.contains("opacity: 0.45"), "a disabled rule bypasses --disabled");
    let tokens =
        std::fs::read_to_string(render::root().join("ui/src/tokens.css")).expect("tokens read");
    assert!(tokens.contains("--dur-base: 150ms;"), "transitions are not 150ms");
}

/// A tab with a count keeps one width, so the tabs after it stay put; the seat strip
/// fades each edge with tabs past it (D-464).
#[test]
fn a_counted_tab_holds_its_width_and_the_seat_strip_fades_where_tabs_continue() {
    let Some(all) = rendered() else { return };
    let panel = markup(&all, "right_panel");
    assert!(
        panel.contains("ptab ptab--counted\"><span>Overview<span class=\"ptab__n mono ptab__n--hot\">2</span></span><span class=\"ptab__room\" aria-hidden=\"true\">Overview<span class=\"ptab__n mono\">88</span></span>"),
        "{panel}"
    );
    let css = std::fs::read_to_string(render::root().join("ui/src/styles.css")).expect("css reads");
    for rule in [
        ".ptab__room { visibility: hidden; }",
        ".ctabs__scroll--right { mask-image: linear-gradient(to right, var(--fg) calc(100% - var(--tab-fade)), transparent); }",
        "--tab-fade: 2.5rem;",
    ] {
        assert!(css.contains(rule), "lost `{rule}`");
    }
    let base = css.lines().find(|l| l.starts_with(".ctabs__scroll {")).expect("the strip's rule");
    assert!(!base.contains("mask-image"), "a strip whose tabs all fit has no fade: {base}");
    let centre =
        std::fs::read_to_string(render::root().join("ui/src/shell/Centre.tsx")).expect("reads");
    assert!(
        centre.contains("el.scrollLeft + el.clientWidth < el.scrollWidth - 1"),
        "the right fade follows the overflow"
    );
}

#[test]
fn every_registered_colour_token_fades_on_a_theme_switch() {
    let read = |f: &str| std::fs::read_to_string(render::root().join(f)).expect("css reads");
    let css = read("ui/src/styles.css");
    let start = css.find(":root[data-theme-morph] {").expect("the morph rule");
    let morph = &css[start..start + css[start..].find('}').expect("the rule closes")];
    for line in (read("ui/src/tokens.css") + &css).lines() {
        let Some(name) = line.strip_prefix("@property ").and_then(|l| l.split(' ').next()) else {
            continue;
        };
        assert!(
            morph.contains(&format!("    {name},")) || morph.contains(&format!("    {name};")),
            "{name} snaps while the rest fades"
        );
    }
}

#[test]
fn the_feed_keeps_one_edge_and_a_narrow_panel_wraps_a_rows_buttons() {
    let css = std::fs::read_to_string(render::root().join("ui/src/styles.css")).expect("css reads");
    for rule in [
        ".events-view > .feed--messages { padding-inline: 0; }",
        ".events-view > .inbox { padding-inline: 0; }",
        ".events-view > .composer { padding-inline: 1.3125rem; background: none; }",
        ".msg { background: var(--row); }",
        ".composer__send:disabled { background: var(--raised); color: var(--fg-mute); border-color: transparent; opacity: 1; }",
        ".chat-input__send:disabled { background: var(--raised); color: var(--fg-mute); opacity: 1;",
        ".limitline { font-family: var(--sans); font-variant-numeric: tabular-nums; }",
        "@container (max-width: 36rem) { .ctop__seat { display: none; } }",
        ".overview { container-type: inline-size; }",
        ".need__acts { grid-column: 2;",
    ] {
        assert!(css.contains(rule), "missing: {rule}");
    }
    let root = render::root();
    let feed = std::fs::read_to_string(root.join("ui/src/components/MessageFeed.tsx"))
        .expect("feed reads");
    let inbox = std::fs::read_to_string(root.join("ui/src/components/OperatorInbox.tsx"))
        .expect("inbox reads");
    for seat in [
        "mono msg__from",
        "mono msg__to",
        "mono inbox__from",
        "<span className=\"mono\">{OPERATOR}",
    ] {
        assert!(!feed.contains(seat) && !inbox.contains(seat), "a seat name is mono: {seat}");
    }
}
