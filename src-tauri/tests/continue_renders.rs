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
fn the_card_draws_the_goal_as_its_sittings_and_leads_to_continue() {
    let Some(all) = rendered() else { return };
    let card = markup(&all, "card");
    assert!(card.contains("Hand-written config files load without errors"), "{card}");
    assert!(card.contains("2 sittings · 3 h 33 m · last Dec 21"), "{card}");
    assert!(
        card.contains("orch:</span>") && card.contains("I&#x27;d start the next round there"),
        "{card}"
    );
    assert!(card.contains("Sitting 1") && card.contains("Sitting 2"), "{card}");
    assert!(card.contains("Dec 20 · 1 h 19 m · orch + 3"), "{card}");
    assert!(
        card.contains("Accepted Trailing commas at the top level and Error lines name the column."),
        "{card}"
    );
    assert!(card.contains("Landed 4 commits."), "a sitting says what its Land merged: {card}");
    assert!(card.contains("Next sitting"), "{card}");
    assert!(
        card.contains(
            "Reopens the same seats with their context, 2 open tasks and 1 standing order."
        ),
        "{card}"
    );
    assert!(!card.contains("receipts passed"), "counts are sentences, not tags: {card}");
    assert!(
        card.contains("btn--accent\">Continue this fleet</button>")
            && card.contains(">New fleet</button>")
    );
    assert!(!card.contains("Land sitting"), "nothing waits to land: {card}");
    assert!(!card.contains("Read the review"), "no review link until S6 can build one");
    assert!(markup(&all, "with_review").contains("Read the review"));
}

#[test]
fn unlanded_commits_offer_landing_the_newest_sitting_first() {
    let Some(all) = rendered() else { return };
    let card = markup(&all, "unlanded");
    assert!(card.contains(">Land sitting 2 first</button>"), "{card}");
    assert!(card.contains("6 commits not landed yet."), "{card}");
    assert!(card.contains("and the 6 commits waiting to land."), "{card}");
}

#[test]
fn a_card_that_cannot_continue_says_why_and_offers_new_goal() {
    let Some(all) = rendered() else { return };
    let card = markup(&all, "blocked");
    assert!(card.contains("Can’t continue: worker-2’s session is no longer on disk"), "{card}");
    assert!(card.contains("Start a new fleet instead."), "{card}");
    assert!(!card.contains("Continue this fleet"), "Continue is hidden: {card}");
    assert!(card.contains(">New fleet</button>"), "{card}");
}

#[test]
fn a_running_fleet_only_offers_the_way_to_it() {
    let Some(all) = rendered() else { return };
    let card = markup(&all, "running");
    assert!(card.contains("Sitting 3, running"), "{card}");
    assert!(
        card.contains("Hand-written config files load without errors"),
        "keeps the goal: {card}"
    );
    assert!(
        card.contains("Sitting 1") && card.contains("orch:</span>"),
        "and its sittings: {card}"
    );
    assert!(card.contains("Reopened with the same seats and their context"), "{card}");
    assert!(card.contains("Go to the fleet"), "{card}");
    assert!(!card.contains("Continue this fleet") && !card.contains("New fleet"), "{card}");
}

#[test]
fn a_history_row_that_cannot_reopen_offers_no_open() {
    let Some(all) = rendered() else { return };
    let home = markup(&all, "home");
    let rows: Vec<&str> = home.split("<li class=\"history-row").skip(1).collect();
    assert_eq!(rows.len(), 2, "the card's own lineage is not repeated below it: {home}");
    let closed =
        rows.iter().find(|r| r.contains("own copy of the repo")).expect("the pre-clone row");
    assert!(!closed.contains(">Open<") && !closed.contains("row--go"), "{closed}");
    assert!(closed.contains("Its log and transcripts are intact"));
    assert!(
        closed.contains(">2 done · can’t reopen<"),
        "zero counts drop; the row says why: {closed}"
    );
    let open = rows.iter().find(|r| r.contains("Fuzz target")).unwrap();
    assert!(
        open.contains("row--go")
            && open.contains("<button type=\"button\" class=\"history-row__title"),
        "the row opens from its title too (D-490): {open}"
    );
    assert!(open.contains(">Open<") && open.contains("3 done · 1 open · landed"), "{open}");
    assert!(
        open.contains(">Export<") && open.contains(">Delete<"),
        "Home's rows carry Export and Delete, as the prototype draws them (D-483): {open}"
    );
    assert!(home.contains(">Delete the last run<"), "{home}");
}

#[test]
fn the_delete_confirmation_names_what_it_keeps_and_takes_it_only_on_a_tick() {
    let Some(all) = rendered() else { return };
    let ask = markup(&all, "confirm");
    assert!(ask.contains("3 archived sittings"), "{ask}");
    assert!(ask.contains("worker-2</code> (3 commits not in your branches)"), "{ask}");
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
