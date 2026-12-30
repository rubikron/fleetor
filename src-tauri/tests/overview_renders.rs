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
fn an_empty_strip_is_one_quiet_line() {
    let Some(all) = rendered() else { return };
    let empty = markup(&all, "empty");
    assert!(empty.contains("Nothing is waiting on you."), "{empty}");
    let stopping = markup(&all, "empty_stopping");
    assert!(
        stopping.contains("stop-confirm") && !stopping.contains("Nothing is waiting on you."),
        "the calm line shows under the Stop card:\n{stopping}"
    );
    assert!(
        !empty.contains("class=\"need ") && !empty.contains("need--fresh"),
        "an empty strip shows an item:\n{empty}"
    );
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
            "ask:13",
            "ask:12",
            "prompt:7",
            "pane:worker-2",
            "pane:worker-4",
            "pane:worker-6",
            "pane:worker-7"
        ],
        "ask 14 and worker-3's prompt were answered and must be gone; orch's plain message is no ask"
    );
}

#[test]
fn each_item_offers_its_own_actions() {
    let Some(all) = rendered() else { return };
    let strip = markup(&all, "strip");
    for needle in [
        ">Raise to $60<",
        ">Stop block 3<",
        ">Open #3<",
        ">Got it<",
        ">Reply<",
        ">Restart<",
        ">Open terminal<",
        "worker-2 is rate-limited",
        "worker-7 is waiting for permission",
        "Bash · git push",
    ] {
        assert!(strip.contains(needle), "the strip lost `{needle}`:\n{strip}");
    }
    assert_eq!(
        strip.matches(">Restart<").count(),
        1,
        "only the exited pane offers Restart:\n{strip}"
    );
    assert_eq!(strip.matches("need--fresh").count(), 1, "exactly the newest item pulses:\n{strip}");
    assert!(
        strip.contains("orch asks") && strip.contains("Keep the v1 API as a shim, or break it?"),
        "{strip}"
    );
    assert!(strip.contains("#12: Keep the v1") && strip.contains(">Keep the shim<"), "{strip}");
    assert_eq!(strip.matches(">Reply<").count(), 1, "an ask is answered by number:\n{strip}");
    assert!(!strip.contains("A second line"), "a prompt shows only its first line:\n{strip}");
    assert!(
        strip.contains("usage limit, resets 22:30"),
        "a pane item lost the transcript's words:\n{strip}"
    );
    assert!(
        !strip.contains("draft") && !strip.contains("Limit raised"),
        "a draft is shown or sent from the strip:\n{strip}"
    );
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
            "orch adds and suspends seats as the work needs. Each seat writes only in its own worktree and reaches only your allowed hosts."
        ),
        "{seats}"
    );
}

#[test]
fn the_first_choice_is_the_one_accent_action() {
    let Some(all) = rendered() else { return };
    let strip = markup(&all, "strip");
    assert!(strip.contains("btn btn--primary\" data-main=\"true\">Raise to $60<"), "{strip}");
    assert_eq!(strip.matches("btn--primary").count(), 1, "more than one main action:\n{strip}");
    assert!(
        strip.find(">Stop block 3<") < strip.find(">Raise to $60<"),
        "the main action is not last:\n{strip}"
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
        strip.contains(">Open terminal<") && !strip.contains("Got it"),
        "a derived limit offers resolve:\n{strip}"
    );
}

/// D-508: a limit offers the operator's request to orch, unless orch is stopped by it too.
#[test]
fn a_worker_at_its_limit_can_be_handed_to_orch_to_move() {
    let Some(all) = rendered() else { return };
    assert!(markup(&all, "plan_strip").contains(">Ask orch to move them<"));
    assert!(markup(&all, "pane_strip").contains(">Ask orch to move it<"));
    assert!(!markup(&all, "orch_limited").contains("Ask orch"), "orch cannot answer");
    let one = all["move_words"][0].as_str().unwrap();
    assert!(one.starts_with("worker-2 is at the usage limit") && one.contains("fleet seat move"));
    assert!(all["move_words"][1].as_str().unwrap().starts_with("worker-2 and worker-6 are"));

    let moved = markup(&all, "moved_strip");
    assert!(moved.contains(">Read handover<") && moved.contains(">Got it<"), "{moved}");
    assert!(markup(&all, "seats_moved").contains("moved from codex 10:52"));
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

#[test]
fn a_row_shows_its_action_busy_then_its_result() {
    let Some(all) = rendered() else { return };
    let loading = markup(&all, "loading");
    assert!(
        loading.contains("Checking what needs you…") && !loading.contains("Nothing is waiting"),
        "{loading}"
    );
    let busy = markup(&all, "fb_busy");
    assert!(
        busy.contains("need__busy\" role=\"status\">Raise to $60<!-- -->…<")
            || busy.contains("need__busy\" role=\"status\">Raise to $60…<"),
        "{busy}"
    );
    assert!(
        busy.contains("aria-busy=\"true\"")
            && busy.contains("<fieldset class=\"need__hold\" disabled"),
        "{busy}"
    );
    let bad = markup(&all, "fb_bad");
    assert!(bad.contains("act-result act-result--bad\" role=\"alert\">Raise to $60 failed: the cap was already raised<"), "{bad}");
    let done = markup(&all, "fb_done");
    assert!(
        done.contains("need need--done")
            && done
                .contains("act-result act-result--ok\" role=\"status\">Raise to $60 · recorded<"),
        "{done}"
    );
    let error = markup(&all, "fb_error");
    assert!(
        error.contains(
            "needs__error act-result act-result--bad\" role=\"alert\">the hub refused the action<"
        ),
        "{error}"
    );
    let failed_fetch = markup(&all, "fb_error_empty");
    assert!(
        failed_fetch.contains("Couldn’t read what needs you: closed")
            && !failed_fetch.contains("Nothing is waiting"),
        "a failed fetch never reads as empty: {failed_fetch}"
    );
}

/// j and k move focus through the rows (D-462): every Needs-you row and seat takes
/// focus without joining the Tab order, and a row with a seat names it for r.
#[test]
fn every_row_takes_focus_from_j_and_k_and_a_seat_row_names_its_seat() {
    let Some(all) = rendered() else { return };
    let strip = markup(&all, "strip");
    let rows = strip.matches("<li class=\"need").count();
    assert!(rows > 3, "{strip}");
    assert_eq!(strip.matches("tabindex=\"-1\"").count(), rows, "{strip}");
    assert!(strip.contains("data-seat=\"worker-2\" aria-keyshortcuts=\"J K Enter R\""), "{strip}");
    let seats = markup(&all, "seats");
    let w2 = row(&seats, "worker-2");
    assert!(w2.contains("tabindex=\"-1\" data-seat=\"worker-2\""), "{w2}");
    let css = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/styles.css"),
    )
    .expect("css reads");
    assert!(
        css.contains(".need:not(.need--urgent):focus-visible::after, .seat:focus-visible::after { content: \"\"; position: absolute; inset: 0.2222rem var(--grid-1); border: 1px solid var(--focus-ring);"),
        "the row ring sits inside the row"
    );
}

/// Enter never fires a main action that stops or discards work (D-462): the button
/// says so, the key handler skips it, and a safe main action carries no such mark.
#[test]
fn a_destructive_main_action_is_marked_so_enter_skips_it() {
    let Some(all) = rendered() else { return };
    let stop = markup(&all, "stop_first");
    assert!(
        stop.contains(
            "class=\"btn btn--danger\" data-main=\"true\" data-destructive=\"true\">Stop block 3<"
        ),
        "{stop}"
    );
    assert!(
        !stop.contains("btn--primary"),
        "no filled button beside a destructive main one: {stop}"
    );
    let raise = markup(&all, "strip");
    assert!(
        raise.contains("class=\"btn btn--primary\" data-main=\"true\">Raise to $60<"),
        "{raise}"
    );
    let keys = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/shell/useRowKeys.ts"),
    )
    .expect("hook reads");
    assert!(keys.contains("main.dataset.destructive"), "Enter checks the mark");
    let css = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/styles.css"),
    )
    .expect("css reads");
    assert!(
        css.contains(".need--urgent:focus-visible::after { border-color: var(--focus-ring); }"),
        "an urgent row's part of the outline turns to the accent"
    );
}
