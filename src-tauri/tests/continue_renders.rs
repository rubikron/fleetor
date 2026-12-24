//! WP-46's Home renders what D-445 and D-446 say: the card in its three states,
//! history rows that cannot reopen offering no Open, the delete confirmation naming
//! what it keeps, and Continue's draft leaving out empty sections.

const PROBE: &str = "src-tauri/tests/continue_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(
        PROBE,
        &[
            PROBE,
            "ui/src/components/LastRunCard.tsx",
            "ui/src/components/ReturningHome.tsx",
            "ui/src/components/DeleteConfirm.tsx",
            "ui/src/fleet/continueRun.ts",
        ],
        "Continue render",
    )
}

#[test]
fn the_card_leads_with_the_handoff_and_continue() {
    let Some(all) = rendered() else { return };
    let card = markup(&all, "card");
    assert!(card.contains("Hand-written config files load without errors"), "{card}");
    assert!(
        card.contains("orch:</span>") && card.contains("I&#x27;d start the next round there"),
        "{card}"
    );
    assert!(
        card.contains("done <span class=\"mono\">4</span>")
            && card.contains("open <span class=\"mono\">2</span>")
            && card.contains("receipts passed <span class=\"mono\">3</span>"),
        "{card}"
    );
    assert!(card.contains("<span class=\"mono\">orch</span> Claude Code · opus"), "{card}");
    assert!(card.contains("reopened 1×"));
    assert!(card.contains(">Continue this goal</button>") && card.contains(">New goal</button>"));
    assert!(!card.contains("Read the review"), "no review link until S6 can build one");
    assert!(markup(&all, "with_review").contains("Read the review"));
}

#[test]
fn a_card_that_cannot_continue_says_why_and_offers_new_goal() {
    let Some(all) = rendered() else { return };
    let card = markup(&all, "blocked");
    assert!(card.contains("Can’t continue: worker-2’s session is no longer on disk"), "{card}");
    assert!(card.contains("disabled=\"\">Continue this goal"), "Continue is not clickable: {card}");
    assert!(card.contains("last-run__btn--pri\">New goal"), "New goal is primary: {card}");
    assert!(!card.contains("orch:</span>"), "{card}");
}

#[test]
fn a_running_fleet_only_offers_the_way_to_it() {
    let Some(all) = rendered() else { return };
    let card = markup(&all, "running");
    assert!(card.contains("Go to the fleet"), "{card}");
    assert!(!card.contains("Continue this goal") && !card.contains("New goal"), "{card}");
}

#[test]
fn a_history_row_that_cannot_reopen_offers_no_open() {
    let Some(all) = rendered() else { return };
    let home = markup(&all, "home");
    let rows: Vec<&str> = home.split("<li class=\"history-row").skip(1).collect();
    assert_eq!(rows.len(), 2, "the card's own lineage is not repeated below it: {home}");
    let closed =
        rows.iter().find(|r| r.contains("own copy of the repo")).expect("the pre-clone row");
    assert!(!closed.contains(">Open<"), "{closed}");
    assert!(closed.contains("Its log and transcripts are intact"));
    let open = rows.iter().find(|r| r.contains("Fuzz target")).unwrap();
    assert!(open.contains(">Open<") && open.contains("3 done · 1 open"), "{open}");
}

#[test]
fn the_delete_confirmation_names_what_it_keeps_and_takes_it_only_on_a_tick() {
    let Some(all) = rendered() else { return };
    let ask = markup(&all, "confirm");
    assert!(ask.contains("3 archived sittings"), "{ask}");
    assert!(ask.contains("worker-2</span> (3 commits not in your branches)"), "{ask}");
    assert!(
        ask.contains("type=\"checkbox\"") && !ask.contains("checked"),
        "unticked by default: {ask}"
    );
    assert!(ask.contains(">Keep<") && !ask.contains("dialog"), "asked in place (D-384): {ask}");
    assert!(!markup(&all, "confirm_nothing_kept").contains("checkbox"));
}

#[test]
fn the_draft_carries_open_tasks_and_findings_and_drops_empty_sections() {
    let Some(all) = rendered() else { return };
    let draft = markup(&all, "draft");
    assert!(draft
        .starts_with("Picking this goal back up: Hand-written config files load without errors."));
    assert!(draft.contains("- #14 The parser accepts trailing commas in nested arrays (worker-3, in progress; last receipt exit 1)"), "{draft}");
    assert!(draft.contains("- #16 Comments are allowed after values (unowned)"), "{draft}");
    assert!(
        draft.contains("Standing orders from the review:\n- Run `cargo test -p parser`"),
        "{draft}"
    );
    let bare = markup(&all, "draft_bare");
    assert!(!bare.contains("Still open") && !bare.contains("Standing orders"), "{bare}");
}

#[test]
fn continue_reads_the_card_before_the_reopen_and_drafts_only_after_one() {
    let Some(all) = rendered() else { return };
    let steps = |k: &str| {
        all[k]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(steps("continue_ok"), ["card", "open", "draft"]);
    assert_eq!(steps("continue_refused"), ["card", "open"], "no draft when no fleet came up");
    assert_eq!(steps("continue_no_card"), ["card", "open"], "an unreadable card still reopens");
}
