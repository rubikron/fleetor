//! **A past session that cannot be reopened says why, says what survives, and
//! offers nothing to click** (WP-27 S2; R8, R10, R19).
//!
//! `runs.rs` proves the reopen gate produces a reason. What it cannot prove is that
//! the reason reaches a screen: a History row that dropped `cannot_reopen`, or
//! stayed clickable, would pass every backend test and be a refusal that explains
//! itself only after it fails. So this renders the real component and asserts on
//! markup React actually produced — `pane_head_renders.rs`'s move, for its reason:
//! the frontend has no test runner and this does not add one (C24).

const COMPONENT: &str = "ui/src/components/RunHistory.tsx";
const PROBE: &str = "src-tauri/tests/history_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(PROBE, &[PROBE, COMPONENT], "History row render")
}

/// The rows of one rendered list, each `<li>` on its own.
fn rows(list: &str) -> Vec<String> {
    list.split("<li class=\"run").skip(1).map(str::to_string).collect()
}

/// **The row that cannot open states its cause and what survives, and is not a
/// button** — beside a control row that is one, so a list that rendered no buttons
/// at all could not pass.
#[test]
fn a_row_that_cannot_reopen_says_why_and_offers_nothing_to_click() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "mixed");
    let rows = rows(&list);
    assert_eq!(rows.len(), 2, "the probe renders two sessions:\n{list}");

    let blocked = rows
        .iter()
        .find(|r| r.contains("worker-2’s session is no longer on disk"))
        .unwrap_or_else(|| panic!("the blocked row no longer renders its cause:\n{list}"));
    assert!(
        blocked.contains("Can’t reopen: worker-2’s session is no longer on disk"),
        "the cause must be stated as a refusal, not left as a bare fragment:\n{blocked}"
    );
    assert!(
        blocked.contains("intact and still export"),
        "a blocked row must say what survives the refusal:\n{blocked}"
    );
    assert!(!blocked.contains("row--go"), "nor does the row itself:\n{blocked}");
    assert!(
        !blocked.contains(">Open<"),
        "a row that cannot open must offer nothing to open:\n{blocked}"
    );

    let opens = rows.iter().find(|r| !r.contains("Can’t reopen")).expect("the openable row");
    assert!(opens.contains(">Open<"), "the control: a row that opens has Open:\n{opens}");
    assert!(
        opens.contains("row--go") && opens.contains("<button type=\"button\" class=\"run__label"),
        "and its title opens it (D-490):\n{opens}"
    );
}

/// **When nothing opens, what survives is said once, and every row still gives
/// its own cause** — the causes differ, the survivors do not.
#[test]
fn when_nothing_opens_what_survives_is_said_once() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "nothing_opens");
    assert_eq!(
        list.matches("intact and still export").count(),
        1,
        "said once for the whole list, not once per row:\n{list}"
    );
    let rows = rows(&list);
    assert_eq!(rows.len(), 2, "{list}");
    assert!(
        rows.iter().all(|r| r.contains("Can’t reopen: ")),
        "each row still states its own cause:\n{list}"
    );
}

/// **One row per run, in the state it is in** (D-099, stories 19, 21, 22): the
/// running row goes to the fleet rather than relaunching it, an archiving row
/// offers nothing, and only an archived row reopens or has archive actions.
#[test]
fn a_row_offers_what_its_state_allows() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "states");
    let rows = rows(&list);
    assert_eq!(rows.len(), 3, "{list}");
    let row = |label: &str| {
        rows.iter()
            .find(|r| r.contains(label))
            .unwrap_or_else(|| panic!("no row for {label}:\n{list}"))
    };
    let has_actions =
        |r: &str| r.contains(">Export<") || r.contains(">Rename<") || r.contains(">Delete<");

    let running = row("live work");
    assert!(running.contains("Running now"), "{running}");
    assert!(running.contains("title=\"Go to the running fleet\""), "it navigates:\n{running}");
    assert!(!running.contains("Open this fleet"), "and never reopens the run it is:\n{running}");
    assert!(!has_actions(running), "there is no archive to act on yet:\n{running}");

    let archiving = row("just left");
    assert!(archiving.contains("Archiving…"), "{archiving}");
    assert!(!archiving.contains("<button"), "an archiving row is inert:\n{archiving}");

    let archived = row("parser rewrite");
    assert!(archived.contains("Open this fleet"), "{archived}");
    assert!(has_actions(archived), "{archived}");
    assert!(!archived.contains("Running now") && !archived.contains("Archiving…"), "{archived}");
}

/// All fleets (D-307): one name per concept, and line 2 is Home's counts sentence,
/// not tags; the folder shows only when it isn't the open project's.
#[test]
fn a_goal_row_says_its_counts_in_one_sentence() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "meta");
    assert!(list.contains("1 goal · newest first"), "{list}");
    assert!(!list.contains("History") && !list.contains("session"), "{list}");
    assert!(list.contains("2 sittings · 9 done · 2 open · landed"), "{list}");
    assert!(!list.contains("run__chip"), "no count tags: {list}");
    assert!(list.contains("counts span every sitting · 12 messages · 5 transcripts"), "{list}");
    assert!(!list.contains("/work/logstat</"), "the open project's folder is not repeated: {list}");
    assert!(list.contains(">Review<"), "Review is always shown: {list}");
    assert!(markup(&all, "elsewhere").contains("· /work/logstat"), "another folder is named");
}

/// A goal is a lineage: its sittings are one row, its newest, and the heading counts goals.
#[test]
fn a_reopened_goal_is_one_row() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "one_goal");
    assert_eq!(rows(&list).len(), 1, "{list}");
    assert!(list.contains("1 goal · newest first") && list.contains("parser rewrite"), "{list}");
    assert!(!list.contains("first sitting"), "the older sitting is not its own row: {list}");
}
