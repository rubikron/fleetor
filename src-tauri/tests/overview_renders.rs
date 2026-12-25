//! **The overview renders** (WP-44, D-380, D-382; C63): the needs-you strip, empty
//! and full, and one seat row per seat with each attention word. Same shape as
//! `attention_renders.rs`; skips loudly without `esbuild` or `node`.

const PROBE: &str = "src-tauri/tests/overview_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(
        PROBE,
        &[PROBE, "ui/src/shell/Overview.tsx", "ui/src/fleet/needsYou.ts"],
        "overview render",
    )
}

/// The `<li>` of the seat row for `seat`.
fn row<'a>(seats: &'a str, seat: &str) -> &'a str {
    let start =
        seats.find(&format!(">{seat}<")).unwrap_or_else(|| panic!("no row for {seat}:\n{seats}"));
    let begin = seats[..start].rfind("<li").expect("row opens");
    let end = start + seats[start..].find("</li>").expect("row closes");
    &seats[begin..end]
}

#[test]
fn with_nothing_waiting_the_queue_says_you_are_clear() {
    let Some(all) = rendered() else { return };
    let empty = markup(&all, "empty");
    assert!(
        empty.contains("You&#x27;re clear")
            && empty.contains("Decisions that need you show up here."),
        "{empty}"
    );
    let stopping = markup(&all, "empty_stopping");
    assert!(stopping.contains("stop-confirm") && !stopping.contains("clear"), "{stopping}");
}

#[test]
fn logged_items_come_first_newest_first_then_prompts_then_panes() {
    let Some(all) = rendered() else { return };
    let order: Vec<String> =
        all["order"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert_eq!(
        order,
        [
            "limit:spend",
            "kill:7",
            "prompt:7",
            "prompt:6",
            "pane:worker-2",
            "pane:worker-4",
            "pane:worker-6",
            "pane:worker-7"
        ],
        "worker-3's prompt was answered at seq 5 and must be gone"
    );
}

#[test]
fn the_queue_opens_the_blocking_item_and_lines_up_the_rest() {
    let Some(all) = rendered() else { return };
    let order: Vec<&str> =
        all["queue_order"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(
        order,
        [
            "limit:spend",
            "pane:worker-4",
            "pane:worker-6",
            "pane:worker-7",
            "kill:7",
            "prompt:6",
            "prompt:7",
            "pane:worker-2"
        ],
        "blocked, then questions, then notices; oldest first within each"
    );
    let q = markup(&all, "queue");
    assert!(q.contains("nq__kind nq__kind--blocked\">Blocked<"), "{q}");
    assert!(q.contains("nq__open nq__open--blocked"), "a blocked open item has no outline:\n{q}");
    assert!(q.contains("nq__line nq__line--blocked"), "a blocked line has no outline:\n{q}");
    assert!(q.contains(">1<!-- --> of <!-- -->8<") || q.contains(">1 of 8<"), "{q}");
    assert!(q.contains("nq__title\">Spend reached $40.00 of $40.00<"), "{q}");
    assert!(q.contains("Then <span class=\"mono\">7</span>"), "{q}");
    assert_eq!(q.matches("nq__line-text").count(), 5, "five lines show:\n{q}");
    assert!(q.contains(">2<!-- --> more<") || q.contains(">2 more<"), "{q}");
    assert!(q.contains(">Dismiss <span class=\"nq__kbd mono\">E</span>"), "{q}");
    assert!(!q.contains("need--fresh") && !q.contains("::before"), "{q}");
}

#[test]
fn each_item_offers_its_own_actions() {
    let Some(all) = rendered() else { return };
    let a = &all["actions"];
    assert_eq!(a["limit:spend"], serde_json::json!(["Raise to $60", "Stop block 3"]));
    assert_eq!(a["pane:worker-4"], serde_json::json!(["Open terminal", "Restart"]));
    assert_eq!(a["pane:worker-7"], serde_json::json!(["Open terminal"]));
    assert_eq!(a["prompt:6"], serde_json::json!(["Reply"]));
    let q = markup(&all, "queue");
    assert!(
        q.contains("btn btn--primary\">Raise to $60<span class=\"nq__kbd mono\">↵</span>"),
        "the main action is first with ↵:\n{q}"
    );
}

#[test]
fn an_arrival_joins_quietly_an_action_offers_undo_and_a_cleared_item_offers_next() {
    let Some(all) = rendered() else { return };
    let arrived = markup(&all, "arrived");
    assert!(
        arrived.contains("nq__new\">1<!-- --> new<") || arrived.contains("nq__new\">1 new<"),
        "{arrived}"
    );
    assert!(arrived.contains("nq__line nq__line--new"), "{arrived}");
    let acted = markup(&all, "acted");
    assert!(
        acted.contains("Raise to $60 · Spend reached $40.00 of $40.00")
            && acted.contains(">Undo <span class=\"nq__kbd mono\">⌘Z</span>"),
        "{acted}"
    );
    let cleared = markup(&all, "cleared");
    assert!(
        cleared.contains("nq__kind\">Cleared<")
            && cleared.contains("worker-2 is working now. Nothing to do."),
        "{cleared}"
    );
    assert!(cleared.contains(">Next <span class=\"nq__kbd mono\">↵</span>"), "{cleared}");
}

#[test]
fn only_the_needs_you_words_take_colour() {
    let Some(all) = rendered() else { return };
    let seats = markup(&all, "seats");
    for (seat, word, hot) in [
        ("worker-1", ">working<", false),
        ("worker-2", ">rate-limited<", true),
        ("worker-3", ">idle<", false),
        ("worker-4", ">exited<", true),
        ("worker-5", ">quiet", false),
        ("worker-6", ">errored<", true),
        ("worker-7", ">permission<", true),
    ] {
        let r = row(&seats, seat);
        assert!(r.contains(word), "{seat} lost `{word}`:\n{r}");
        assert_eq!(r.contains("seat__word--hot"), hot, "{seat}'s colour is wrong:\n{r}");
    }
    assert!(row(&seats, "worker-5").contains("2 m"), "quiet no longer says for how long");
    assert!(row(&seats, "worker-2").contains("codex · gpt-5"), "the harness and model are gone");
    assert!(seats.contains("orch + <!-- -->7") || seats.contains("orch + 7"), "{seats}");
}

#[test]
fn a_seat_row_is_three_two_line_columns_with_no_header() {
    let Some(all) = rendered() else { return };
    let seats = markup(&all, "seats");
    assert!(!seats.contains("seat--head"), "the header row is back (D-307):\n{seats}");
    let w2 = row(&seats, "worker-2");
    assert_eq!(w2.matches("seat__col").count(), 3, "{w2}");
    assert!(!w2.contains("talks with"), "the spec's seat row has no partners line:\n{w2}");
    assert!(
        seats.contains(
            "orch adds seats as the work needs them and suspends them when it is done, up to 8."
        ),
        "{seats}"
    );
}

#[test]
fn seats_whose_declared_files_meet_are_marked_in_ink() {
    let Some(all) = rendered() else { return };
    let seats = markup(&all, "overlap_seats");
    let w1 = row(&seats, "worker-1");
    assert!(w1.contains("overlaps worker-3 · src/parser/config.rs"), "{w1}");
    let w3 = row(&seats, "worker-3");
    assert!(w3.contains("overlaps worker-1 · src/parser/config.rs"), "{w3}");
    assert!(!row(&seats, "worker-5").contains("overlaps"), "a claim that meets nobody is marked");
    assert!(
        !seats.contains("needs-you") && !seats.contains("seat__word--hot"),
        "overlap took colour:\n{seats}"
    );
}

#[test]
fn a_reached_plan_limit_names_its_seats_and_reset() {
    let Some(all) = rendered() else { return };
    let plans = all["plans"].as_array().unwrap();
    assert_eq!(plans.len(), 1, "only a reached limit needs you: {plans:?}");
    assert_eq!(plans[0]["key"], "plan:codex");
    assert_eq!(plans[0]["text"], "ChatGPT Pro is at its usage limit");
    assert_eq!(plans[0]["detail"], "worker-2, worker-6 · resets 22:30");
    let strip = markup(&all, "plan_strip");
    assert!(
        strip.contains(">Open terminal") && !strip.contains("Got it"),
        "a derived limit offers resolve:\n{strip}"
    );
}

#[test]
fn a_suspended_seat_says_by_whom_and_when_with_the_reason_on_hover() {
    let Some(all) = rendered() else { return };
    let seats = markup(&all, "seats_suspended");
    let w3 = row(&seats, "worker-3");
    assert!(w3.contains("seat seat--off"), "{w3}");
    assert!(w3.contains("title=\"its block closed\"") && w3.contains(">suspended<"), "{w3}");
    assert!(w3.contains("by orch 14:02"), "{w3}");
    assert!(!row(&seats, "worker-1").contains("suspended"), "{seats}");
    assert!(
        seats.contains(">orch + 1 live · 1 suspended<"),
        "the heading differs from the foot:\n{seats}"
    );
}
