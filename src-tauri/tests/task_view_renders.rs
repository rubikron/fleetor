//! The Tasks view, rendered from the real component under node (D-100, Seam 3).
//! The harness is `history_row_renders.rs`'s; see that file for why it skips
//! loudly rather than fails when the JS toolchain is absent.

const COMPONENT: &str = "ui/src/components/TaskBoard.tsx";
const PROBE: &str = "src-tauri/tests/task_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(PROBE, &[PROBE, COMPONENT], "Tasks view render")
}

fn rows(list: &str) -> Vec<String> {
    list.split("<button type=\"button\" class=\"task-row").skip(1).map(str::to_string).collect()
}

/// The list groups tasks under their goal, counts a goal's tasks by status as
/// text, and gives each row its status, owner, latest entry and comment count.
#[test]
fn the_list_groups_tasks_under_their_goal_and_each_row_answers_at_a_glance() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "list");
    let rows = rows(&list);
    assert_eq!(rows.len(), 4, "a goal, its two tasks and one stray:\n{list}");

    assert!(rows[0].contains("task-row--goal") && rows[0].contains("#1"), "{}", rows[0]);
    assert!(rows[0].contains("1 done · 1 dropped"), "counts are text, by status: {}", rows[0]);
    assert!(
        !list.contains("<progress") && !list.contains("✓"),
        "nothing claims completion:\n{list}"
    );

    assert!(rows[1].contains("#2") && rows[1].contains("stage-strip"), "{}", rows[1]);
    assert!(rows[1].contains("worker-2"), "the owner: {}", rows[1]);
    assert!(rows[1].contains("marked it done"), "the latest entry: {}", rows[1]);
    assert!(rows[1].contains("1 comment"), "{}", rows[1]);
    assert!(rows[2].contains("unowned"), "{}", rows[2]);

    let stray = list.split("No goal").nth(1).expect("a No goal group");
    assert!(stray.contains("#4") && stray.contains("the tokenizer leaks"), "{stray}");
    assert!(!list.contains("task-page"), "no page until a row is opened");
    assert!(!list.contains("read-only"), "a live fleet's store is not read-only");

    let open = markup(&all, "openTab");
    let open_rows = self::rows(&open);
    assert_eq!(
        open_rows.len(),
        1,
        "Open is the default tab, and a goal with no open task has no header:\n{open}"
    );
    assert!(open_rows[0].contains(">#4<") && open.contains("No goal"), "{open}");
}

fn strip_of(markup: &str, number: &str) -> String {
    let row = rows(markup).into_iter().find(|r| r.contains(&format!(">#{number}<"))).unwrap();
    let from = row.find("class=\"stage-strip\"").expect("a stage strip");
    // Each step sits in its tooltip's span (D-461), so the strip ends at four closings.
    format!("{}</span>", row[from..].split("</span></span></span></span>").next().unwrap())
}

fn step<'a>(strip: &'a str, label: &str) -> &'a str {
    let at =
        strip.find(&format!(">{label}<")).unwrap_or_else(|| panic!("no step {label}: {strip}"));
    let head = &strip[..at];
    &head[head.rfind("<span class=\"stage-strip__step").unwrap()..]
}

/// A latest receipt that did not exit 0 is a dashed failed step labelled with its
/// status, and nothing past it lights.
#[test]
fn a_failed_receipt_is_a_failed_step_labelled_so() {
    let Some(all) = rendered() else { return };
    let strip = strip_of(&markup(&all, "stripFailed"), "2");
    let failed = step(&strip, "receipt: exit 101");
    assert!(failed.contains("is-failed") && failed.contains("is-cur"), "{strip}");
    assert!(step(&strip, "claimed").contains("is-reached"), "{strip}");
    for later in ["integration", "trunk"] {
        assert!(step(&strip, later).contains("is-off"), "{later} stays unlit: {strip}");
    }
    assert!(!strip.contains("review"), "there is no review step: {strip}");
    let page = markup(&all, "stripPage");
    let head = page.split("</header>").next().unwrap();
    assert!(
        page[head.len()..].contains("stage-strip") && page.contains("receipt: exit 101"),
        "{page}"
    );
}

/// A receipt commit that is an ancestor of trunk lights every step; a commit git
/// cannot find lights none of the git steps.
#[test]
fn a_task_that_reached_trunk_lights_every_step_and_a_missing_commit_lights_none_of_git() {
    let Some(all) = rendered() else { return };
    let strip = strip_of(&markup(&all, "stripTrunk"), "2");
    assert_eq!(strip.matches("stage-strip__step").count(), 4, "{strip}");
    for label in ["claimed", "receipt", "integration", "trunk"] {
        assert!(step(&strip, label).contains("is-reached"), "{label}: {strip}");
    }
    assert!(step(&strip, "trunk").contains("is-cur"), "trunk is the current step: {strip}");

    let strip = strip_of(&markup(&all, "stripUnknown"), "2");
    assert!(step(&strip, "receipt").contains("is-reached is-cur"), "{strip}");
    for git in ["integration", "trunk"] {
        assert!(step(&strip, git).contains("is-off"), "{git}: {strip}");
    }
}

/// The task page shows the current text and the whole chain: who did what,
/// both texts of an edit, and where one session ended.
#[test]
fn the_task_page_shows_the_chain_with_edits_and_run_boundaries() {
    let Some(all) = rendered() else { return };
    let page = markup(&all, "page");
    let page = page.split("<article class=\"task-page\"").nth(1).expect("an open task page");

    assert!(page.contains("clippy is clean"), "the edited criteria are current: {page}");
    assert!(page.contains("#1 one grammar"), "the goal it serves: {page}");
    let entries: Vec<&str> = page.split("<li class=\"chain__").skip(1).collect();
    let kinds: Vec<&str> = entries.iter().map(|e| e.split('"').next().unwrap()).collect();
    assert_eq!(
        kinds,
        vec![
            "entry chain__entry--opened",
            "entry chain__entry--taken-up",
            "entry chain__entry--commented chain__entry--box",
            "entry chain__entry--edited",
            "run",
            "entry chain__entry--status",
        ],
        "one line per entry, and a boundary where the run id changes",
    );
    assert!(entries[2].contains("worker-3") && entries[2].contains("the tokenizer leaks a buffer"));
    let edit = entries[3];
    assert!(
        edit.contains("added <ins>clippy is clean</ins>") && !edit.contains("<del>"),
        "an edit shows what changed: {edit}"
    );
    assert!(
        entries[4].contains("ended with this open") && entries[4].contains("started"),
        "{}",
        entries[4]
    );
    assert!(entries[5].contains("cargo test passes"), "a status keeps its note: {}", entries[5]);
}

/// Messages quoting the task and commits in its window sit in the timeline in
/// time order: a message reads "sent", never "delivered", and a commit has its
/// hash and counts in mono.
#[test]
fn the_timeline_interleaves_messages_and_commits_by_time() {
    let Some(all) = rendered() else { return };
    let page = markup(&all, "timeline");
    let page = page.split("<ol class=\"chain\"").nth(1).expect("a timeline");
    let entries: Vec<&str> = page.split("<li class=\"chain__").skip(1).collect();
    let kinds: Vec<&str> = entries.iter().map(|e| e.split('"').next().unwrap()).collect();
    assert_eq!(
        &kinds[..4],
        [
            "entry chain__entry--opened",
            "entry chain__entry--message",
            "entry chain__entry--taken-up",
            "entry chain__entry--commit",
        ],
        "by time, among the chain entries"
    );

    let message = entries[1];
    assert!(message.contains("take #2, reviewer will be worker-3"), "{message}");
    assert!(message.contains("worker-2") && message.contains("chain__sent\">sent<"), "{message}");
    assert!(!message.contains("delivered"), "sent, never delivered: {message}");

    let commit = entries[3];
    assert!(commit.contains("<code class=\"chain__hash\">0ef0436</code>"), "{commit}");
    assert!(commit.contains("baseline check") && commit.contains("(+1 −0)"), "{commit}");
    assert!(commit.contains("committed"), "{commit}");
}

/// The title row's buttons: Edit, Flag, Remove, Release or Restore.
fn acts_of(page: &str) -> &str {
    let from = page.find("<span class=\"task__acts\">").expect("the title row's buttons");
    page[from..].split("</header>").next().unwrap()
}

fn criteria(page: &str) -> Vec<&str> {
    let table = page.split("<div class=\"task-crits\">").nth(1).expect("the criteria table");
    table.split("<div class=\"task-crit").skip(1).collect()
}

/// No criterion carries a mark: nothing judges them. A receipt shows its exit in
/// a chip and is never a tick (D-108).
#[test]
fn criteria_rows_carry_no_tick_and_a_receipt_is_never_one() {
    let Some(all) = rendered() else { return };
    for key in ["verdict", "metPage"] {
        let page = markup(&all, key);
        let rows = criteria(&page);
        for kind in ["technical", "evidence", "vision"] {
            let tag = format!("task-crit__kind\">{kind}<");
            assert!(rows.iter().any(|r| r.contains(&tag)), "no {kind} row: {page}");
        }
        assert!(!rows.iter().any(|r| r.contains("task-crit__kind\">review<")), "{page}");
        for gone in ["task-crit__mark", "task-crit--bad", "✓", "○", "✗"] {
            assert!(!page.contains(gone), "{gone}: {page}");
        }
    }
    let met = markup(&all, "metPage");
    assert!(met.contains("task-exit task-exit--ok\">exit 0<"), "{met}");
}

/// The kill criterion, declared files, backbrief and tags are on the page, and the
/// facts name the overlap and whether the receipt's commit has landed.
#[test]
fn the_page_shows_the_claim_and_whether_the_work_is_accepted() {
    let Some(all) = rendered() else { return };
    let page = markup(&all, "briefed");
    let rows = criteria(&page);
    for (kind, value) in [
        ("kill", "the grammar needs backtracking"),
        ("files", "src/parser · docs/grammar.md"),
        ("approach", "recursive descent"),
        ("out", "error recovery"),
    ] {
        let tag = format!("task-crit__kind\">{kind}<");
        assert!(rows.iter().any(|r| r.contains(&tag) && r.contains(value)), "{kind}: {page}");
    }
    assert!(page.contains("[integrate] [look] ready for you"), "{page}");

    let fact = |page: &str, key: &str| {
        page.split(&format!("task-fact__k\">{key}</span>"))
            .nth(1)
            .unwrap_or_else(|| panic!("no {key} fact: {page}"))
            .split("class=\"task-fact__k")
            .next()
            .unwrap()
            .to_string()
    };
    assert!(fact(&page, "Files").contains("src/parser · docs/grammar.md"), "{page}");
    let overlap = fact(&page, "Overlap");
    assert!(overlap.contains("worker-3") && overlap.contains("src/parser"), "{overlap}");
    assert!(fact(&page, "Latest receipt").contains("exit 0"), "{page}");
    assert!(fact(&page, "Accepted").contains("yes"), "{page}");
    assert!(fact(&markup(&all, "unlanded"), "Accepted").contains(">no<"));

    let list = markup(&all, "briefedList");
    let row = row(&rows_of(&list), "2").to_string();
    assert!(row.contains("task-row__files mono\">src/parser · docs/grammar.md<"), "{row}");
    assert!(row.contains("task-row__overlap\">overlaps #3 worker-3<"), "{row}");
    assert!(row.contains("task-row__tag\">look<"), "the latest tag: {row}");

    let feed = markup(&all, "briefedActivity");
    for line in [
        "worker-2 took #2 · 2 files",
        "commented on #2 — [integrate] [look] ready for you",
        "released #3 (kill criterion tripped)",
    ] {
        assert!(feed.contains(line), "{line}: {feed}");
    }
    assert!(markup(&all, "killed").contains("released this (kill criterion tripped)"));
}

/// The sidebar's change link is neutral and muted, never coral (D-208).
#[test]
fn the_sidebar_change_links_are_neutral() {
    let Some(all) = rendered() else { return };
    let page = markup(&all, "verdict");
    assert!(!page.contains("Change reviewer") && !page.contains(">Reviewer<"), "{page}");
    assert!(page.contains("<label class=\"task-change\">Move to another goal"), "{page}");
    let css = std::fs::read_to_string(render::root().join("ui/src/styles.css")).unwrap();
    let rules: Vec<&str> = css.lines().filter(|l| l.starts_with(".task-change")).collect();
    assert!(!rules.is_empty() && rules.iter().all(|r| !r.contains("coral")), "{rules:?}");
}

fn actions_line(page: &str) -> &str {
    let from =
        page.find("<li class=\"chain__entry chain__entry--actions").expect("an actions line");
    page[from..].split("</li>").next().unwrap()
}

/// A stretch's tool calls are one collapsed line that names the count, the notable
/// edit and commands, and says "by time window, approximate" (D-202).
#[test]
fn the_actions_line_is_collapsed_by_default_and_always_approximate() {
    let Some(all) = rendered() else { return };
    let line = actions_line(&markup(&all, "acted")).to_string();
    assert!(line.contains("aria-expanded=\"false\""), "{line}");
    assert!(line.contains("6 actions"), "{line}");
    assert!(line.contains("edited notes/baseline.txt"), "{line}");
    assert!(line.contains("ran git commit, fleet done"), "{line}");
    assert!(
        line.contains("<em class=\"chain__approx\">by time window, approximate</em>"),
        "{line}"
    );
    assert!(!line.contains("chain__calls"), "no call list until it is opened: {line}");
}

/// Opened, the line lists each call with its time, what it did and to what.
#[test]
fn an_open_actions_line_lists_each_call() {
    let Some(all) = rendered() else { return };
    let line = markup(&all, "actedOpen");
    assert!(line.contains("aria-expanded=\"true\""), "{line}");
    assert_eq!(line.matches("chain__call-tool").count(), 6, "{line}");
    assert!(line.contains("<span class=\"chain__call-tool\">edited</span><span class=\"chain__call-what\">notes/baseline.txt</span>"), "{line}");
    assert!(line.contains("by time window, approximate"), "still approximate when open: {line}");
}

/// Past six calls the list stops and one row names how many more and their verbs;
/// opening it shows the rest in place.
#[test]
fn a_long_actions_list_shows_six_then_a_row_naming_the_rest() {
    let Some(all) = rendered() else { return };
    let cut = markup(&all, "manyOpen");
    assert_eq!(cut.matches("chain__call-tool").count(), 6, "{cut}");
    assert!(cut.contains("<span>8 more</span><span>ran, read</span>"), "{cut}");
    assert!(cut.contains("14 actions"), "the count is still all of them: {cut}");
    let full = markup(&all, "manyAll");
    assert_eq!(full.matches("chain__call-tool").count(), 14, "{full}");
    assert!(!full.contains("chain__more"), "{full}");
}

/// A harness whose transcript cannot be read says so, in place of a list.
#[test]
fn a_harness_with_no_readable_transcript_says_actions_are_not_available() {
    let Some(all) = rendered() else { return };
    let line = actions_line(&markup(&all, "blind")).to_string();
    assert!(line.contains("actions not available for opencode"), "{line}");
    assert!(!line.contains("<button") && !line.contains("approximate"), "{line}");
}

/// With no fleet running no task is shown, and the view says why (D-117).
#[test]
fn with_no_fleet_the_view_shows_no_tasks() {
    let Some(all) = rendered() else { return };
    let idle = markup(&all, "readonly");
    assert!(idle.contains("no fleet running · start one to see this repo&#x27;s tasks"), "{idle}");
    assert!(rows(&idle).is_empty(), "{idle}");
    for label in ["New goal", "New task"] {
        let tag =
            idle.split(&format!(">{label}<")).next().unwrap().rsplit("<button").next().unwrap();
        assert!(
            tag.contains("disabled") && tag.contains("start a fleet to change tasks"),
            "{label}: {tag}"
        );
    }
}

fn fields(form: &str) -> Vec<String> {
    form.split("class=\"task-form__k\">")
        .skip(1)
        .map(|f| f.split('<').next().unwrap().to_string())
        .filter(|f| !f.is_empty())
        .collect()
}

/// The operator's forms carry the fields `fleet task post` and `edit` take.
#[test]
fn the_operators_forms_carry_the_same_fields_an_agent_uses() {
    let Some(all) = rendered() else { return };

    let goal = markup(&all, "newGoal");
    assert!(goal.contains("New goal"));
    let goal =
        goal.split("<form class=\"task-form task-form--new\"").nth(1).expect("the new goal form");
    assert_eq!(fields(goal), vec!["Outcome", "Vision"], "a goal needs no technical checks");

    let task = markup(&all, "newTask");
    let task =
        task.split("<form class=\"task-form task-form--new\"").nth(1).expect("the new task form");
    assert_eq!(
        fields(task),
        vec!["Outcome", "Technical checks", "Vision", "Kill criterion", "Instructions", "Goal"]
    );
    assert!(
        task.contains(">No goal<") && task.contains("#1 one grammar"),
        "a goal is optional: {task}"
    );
    assert!(
        !task.contains("type=\"checkbox\""),
        "a post assigns nobody, so there is nobody to message: {task}"
    );

    let edit = markup(&all, "editing");
    let edit =
        edit.split("<form class=\"task-form task-form--edit\"").nth(1).expect("the edit form");
    assert!(
        edit.contains("Edit #2") && edit.contains("value=\"nested groups parse\""),
        "prefilled: {edit}"
    );
    assert!(
        edit.contains("value=\"cargo test -p parser\"")
            && edit.contains("value=\"clippy is clean\""),
        "the whole current list, to restate: {edit}"
    );
}

/// A live record offers comment, edit and close; a closed one offers reopen.
#[test]
fn a_live_record_offers_comment_edit_close_and_reopen() {
    let Some(all) = rendered() else { return };
    let controls = |key: &str| {
        let page = markup(&all, key);
        page.split("<article class=\"task-page\"").nth(1).expect("the task page").to_string()
    };
    let done = controls("page");
    for label in ["Edit", "Close as dropped", "Reopen", "Comment"] {
        assert!(done.contains(&format!(">{label}<")), "a done task offers {label}: {done}");
    }
    assert!(!done.contains("start a fleet"), "nothing is off while a fleet runs: {done}");
    let dropped = controls("dropped");
    assert!(dropped.contains(">Reopen<") && !dropped.contains(">Close as dropped<"), "{dropped}");
}

/// The list's tabs count tasks: Open, Closed, All, and Removed only when there
/// is one. A goal stays while one of its tasks is in the tab (D-121).
#[test]
fn the_list_tabs_count_tasks_and_keep_the_goal_of_a_matching_task() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "list");
    for label in ["Open 1", "Closed 2", "All 3"] {
        assert!(list.contains(&format!(">{label}</button>")), "the {label} tab is offered: {list}");
    }
    assert!(!list.contains(">Removed "), "no Removed tab while nothing is removed");
    assert!(
        markup(&all, "removed").contains(">Removed 1</button>"),
        "a removed task stays reachable"
    );

    let closed = markup(&all, "closed");
    let rows = rows(&closed);
    assert_eq!(rows.len(), 3, "the goal and its done and dropped tasks:\n{closed}");
    assert!(
        rows[0].contains("task-row--goal") && rows[0].contains("1 done · 1 dropped"),
        "the goal still counts every task: {}",
        rows[0]
    );
    assert!(rows[1].contains("#2") && rows[2].contains("#3"), "{closed}");
    assert!(!closed.contains("No goal"), "a group with no match is hidden");

    let none = markup(&all, "noMatch");
    assert!(self::rows(&none).is_empty() && none.contains("No matching tasks."), "{none}");
}

/// "this run" keeps the tasks with an entry from the live run; with no live
/// run the choice is not offered.
#[test]
fn the_run_filter_keeps_tasks_touched_in_this_run() {
    let Some(all) = rendered() else { return };
    let this = markup(&all, "thisRun");
    let rows = rows(&this);
    assert_eq!(rows.len(), 2, "the goal and #2, the one task with a run-2 entry:\n{this}");
    assert!(rows[0].contains("task-row--goal") && rows[1].contains(">#2<"), "{this}");
    assert!(markup(&all, "list").contains("filter tasks by run"));
    assert!(!markup(&all, "noRun").contains("filter tasks by run"), "no live run, no run filter");
}

/// Task entries sit in the Activity feed where they arrived among the run-log
/// events, newest first.
#[test]
fn task_entries_join_the_activity_feed_in_arrival_order() {
    let Some(all) = rendered() else { return };
    let feed = markup(&all, "activity");
    let lines: Vec<&str> =
        feed.split("line__text\">").skip(1).map(|l| l.split('<').next().unwrap()).collect();
    assert_eq!(
        lines,
        vec![
            "third",
            "worker-2 marked #2 done — cargo test passes",
            "second",
            "worker-2 took #2 — starting",
            "first",
        ],
    );
    assert!(feed.contains(">seq 3<"), "the head still names the latest run-log seq: {feed}");
}

/// A release is one chain entry showing all four fields and who it was for,
/// and it leaves the task planned and unowned.
#[test]
fn a_release_shows_its_four_fields_and_returns_the_task_to_planned() {
    let Some(all) = rendered() else { return };
    let page = markup(&all, "released");
    let page = page.split("<article class=\"task-page\"").nth(1).expect("an open task page");
    let facts = page.split("<aside class=\"task-facts\">").nth(1).expect("the facts column");
    assert!(facts.contains("pill--quiet\">planned<") && facts.contains("unowned"), "{facts}");

    let releases: Vec<&str> =
        page.split("<li class=\"chain__entry chain__entry--released").skip(1).collect();
    assert_eq!(releases.len(), 2, "{page}");
    for label in ["why", "done", "left", "where"] {
        assert!(releases[0].contains(&format!("<dt>{label}</dt>")), "{label}: {}", releases[0]);
    }
    assert!(
        releases[0].contains("out of context")
            && releases[0].contains("fleet/logstat/worker-3 @ a1b2c3d")
    );
    assert!(releases[0].contains(">released this<"), "the owner's own release: {}", releases[0]);
    assert!(releases[1].contains("released this on behalf of worker-1"), "{}", releases[1]);

    let feed = markup(&all, "released_activity");
    assert!(feed.contains("released #5 on behalf of worker-1 — left: the parser"), "{feed}");
}

/// An owner from another session reads as an earlier run, is counted in the
/// "Carried over" banner while its task is open, and can be released for.
#[test]
fn an_earlier_runs_owner_is_named_counted_and_can_be_released_for() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "releasingList");
    let rows = rows(&list);
    let held = rows.iter().find(|row| row.contains("#6")).expect("task #6");
    assert!(held.contains("task-carried") && held.contains("from run "), "{held}");
    assert!(held.contains(">worker-4<"), "the owner slot names the owner: {held}");
    assert!(list.contains("<strong>Carried over</strong> 1 open task owned by an"), "{list}");
    let view = markup(&all, "releasing");
    assert!(
        !markup(&all, "list").contains("Carried over"),
        "nothing open is carried in the first board"
    );

    let form = view.split("task-form--release").nth(1).expect("the release form");
    let form = form.split("</form>").next().unwrap();
    assert_eq!(fields(form), ["Why", "Done", "Left", "Where"],);
    let submit = form.split("<button type=\"submit\"").nth(1).unwrap().split('>').next().unwrap();
    assert!(
        submit.contains("disabled") && submit.contains("all four fields are required"),
        "{submit}"
    );

    let offered = markup(&all, "released");
    let controls = acts_of(&offered);
    assert!(!controls.contains(">Release<"), "an unowned task has nothing to release: {controls}");
}

/// A receipt shows what was run, how it exited and where, and says so when
/// the work was uncommitted or the message never reached orch.
#[test]
fn a_receipt_shows_the_check_its_exit_and_where_it_ran() {
    let Some(all) = rendered() else { return };
    let page = markup(&all, "released");
    let receipt = page
        .split("<li class=\"chain__entry chain__entry--receipt")
        .nth(1)
        .expect("a receipt entry");
    let receipt = receipt.split("</li>").next().unwrap();
    assert!(
        receipt.contains("sent a receipt") && receipt.contains("task-exit--bad\">exit 101<"),
        "{receipt}"
    );
    assert!(!receipt.contains("chain__out"), "an old receipt has no output: {receipt}");
    assert!(receipt.contains("cargo test -p parser"), "{receipt}");
    assert!(
        receipt.contains("fleet/logstat/worker-1 @ d4e5f6a")
            && receipt.contains("+ uncommitted changes"),
        "{receipt}"
    );
    assert!(receipt.contains("to orch was not accepted"), "{receipt}");
    assert!(!receipt.contains("delivered"), "never delivered (Tier 1.5): {receipt}");
    assert!(
        !receipt.contains("✓") && !receipt.contains("passed"),
        "a receipt asserts nothing: {receipt}"
    );

    let feed = markup(&all, "released_activity");
    assert!(feed.contains("ran `cargo test -p parser` for #5 · exit 101"), "{feed}");

    let tailed = markup(&all, "verdict");
    let out = tailed
        .split("<pre class=\"chain__out\">")
        .nth(1)
        .expect("the output tail")
        .split("</pre>")
        .next()
        .unwrap();
    assert_eq!(
        out, "$ cargo test -p parser\nrunning 12 tests\ntest result: ok. 12 passed; 0 failed",
        "{out}"
    );
    assert!(tailed.contains("task-exit--ok\">exit 0<"), "{tailed}");
}

fn row<'a>(rows: &'a [String], number: &str) -> &'a str {
    rows.iter()
        .find(|row| row.contains(&format!(">#{number}<")))
        .unwrap_or_else(|| panic!("no row #{number}"))
}

/// Monitor flags are read off the chain: a closed goal with open tasks, a done
/// with no receipt since its take-up, and an old run's assignment nobody took up.
#[test]
fn monitor_flags_show_what_the_chain_is_missing() {
    let Some(all) = rendered() else { return };
    let list = markup(&all, "monitor");
    let rows = rows(&list);

    assert!(
        row(&rows, "1").contains("task-flag\">closed with 2 open tasks<"),
        "{}",
        row(&rows, "1")
    );

    let done = row(&rows, "2");
    assert!(!done.contains("task-flag"), "nothing waits on a verdict: {done}");
    assert!(done.contains("task-row__receipt\">exit 0<") && !done.contains("verdict"), "{done}");

    assert!(row(&rows, "4").contains("done, no receipt"), "{}", row(&rows, "4"));
    assert!(
        !row(&rows, "5").contains("task-flag"),
        "an in-progress task has nothing missing: {}",
        row(&rows, "5")
    );

    let late = row(&rows, "3");
    assert!(
        late.contains("task-row__waiting is-late")
            && late.contains("assigned 14m ago, not taken up"),
        "{late}"
    );
    let early_list = markup(&all, "early");
    let early_rows = rows_of(&early_list);
    let early = row(&early_rows, "3");
    assert!(
        early.contains("assigned 4m ago, not taken up") && !early.contains("is-late"),
        "{early}"
    );

    let answered = markup(&all, "answeredList");
    let answered_rows = rows_of(&answered);
    let old = row(&answered_rows, "2");
    let signals = old.split("task-row__signals").nth(1).expect("the row's signals");
    assert!(
        !signals.contains("not met") && !old.contains("task-row__aware"),
        "history only: {old}"
    );
    assert!(old.contains("not met (before review was removed)"), "{old}");
}

fn rows_of(list: &str) -> Vec<String> {
    rows(list)
}

/// The task page shows receipts as evidence under the criteria, old verdicts as
/// muted history, and the goal's handoff as a chain entry.
#[test]
fn the_page_shows_the_evidence_old_verdicts_and_the_handoff() {
    let Some(all) = rendered() else { return };
    let page = markup(&all, "verdict");
    let page = page.split("<article class=\"task-page\"").nth(1).expect("an open task page");
    assert!(
        page.contains(">evidence<") && page.contains(
                "cargo test -p parser <span class=\"task-exit task-exit--ok\">exit 0</span> @ a1b2c3d"
            ),
        "{page}"
    );
    assert!(!page.contains("✓"), "evidence, never a tick");

    let verdicts: Vec<&str> = page
        .split("chain__entry--reviewed ")
        .skip(1)
        .map(|e| e.split("</li>").next().unwrap())
        .collect();
    assert_eq!(verdicts.len(), 2, "{page}");
    assert!(
        verdicts[0].contains("worker-4")
            && verdicts[0].contains("gave a verdict (unrequested)")
            && verdicts[0].contains(">met (before review was removed)<"),
        "{}",
        verdicts[0]
    );
    assert!(
        verdicts[1].contains("gave a verdict")
            && verdicts[1].contains(">not met (before review was removed)<")
            && verdicts[1].contains("depth 3 still fails"),
        "{}",
        verdicts[1]
    );

    assert!(verdicts.iter().all(|v| v.contains("chain__entry--history")), "{verdicts:?}");

    let goal = markup(&all, "handoff");
    let handoff = goal
        .split("chain__entry--handoff")
        .nth(1)
        .expect("a handoff entry")
        .split("</li>")
        .next()
        .unwrap();
    assert!(
        handoff.contains("handed off this goal")
            && handoff.contains("the parser accepts nested groups"),
        "{handoff}"
    );
    assert!(handoff.contains("tasks still open") && handoff.contains("#3 #5"), "{handoff}");
    assert!(goal.contains("pill--quiet\">done<"), "the handoff closed the goal");

    let form = markup(&all, "laterForm");
    assert!(!fields(&form).contains(&"Reviewer".to_string()), "{:?}", fields(&form));
}

fn card_in(cards: &str, pane: &str) -> String {
    cards
        .split("<button class=\"mc-card")
        .skip(1)
        .find(|card| card.contains(&format!("data-pane=\"{pane}\"")))
        .unwrap_or_else(|| panic!("no card for {pane}"))
        .to_string()
}

/// A worker's card shows the task it holds, for how long, its latest entry,
/// and the flags on the tasks it owns. With nothing held it shows the task it
/// finished last; a flag on that task drops the number shown above it (D-120).
#[test]
fn a_worker_card_shows_its_task_how_long_it_has_held_it_and_its_flags() {
    let Some(all) = rendered() else { return };
    let cards = markup(&all, "cards");
    let card = |pane: &str| card_in(&cards, pane);
    let one = card("worker-1");
    assert!(one.contains("#5") && one.contains("errors carry a span"), "its current task: {one}");
    assert!(one.contains("in-progress 3 min"), "{one}");
    assert!(
        one.contains("named worker-2 reviewer (before review was removed)"),
        "the task's latest entry: {one}"
    );
    assert!(one.contains("#3 assigned, never taken up"), "{one}");

    let two = card("worker-2");
    assert!(
        two.contains(">#2<") && two.contains("mc-card__state--done"),
        "its latest task, done: {two}"
    );
    assert!(!two.contains("in-progress"), "a done task is not held: {two}");
    assert!(!two.contains("task-flag"), "no verdict is awaited: {two}");
    let four = card("worker-4");
    assert!(four.contains(">done, no receipt<") && four.contains("marked done"), "{four}");
}

/// Old verdicts and reviewer names give a pane no work of its own.
#[test]
fn a_named_reviewer_card_is_idle() {
    let Some(all) = rendered() else { return };
    for key in ["cards", "cardsMet", "cardsNotMet", "cardsNoReview"] {
        let card = card_in(&markup(&all, key), "worker-3");
        assert!(card.contains("No task claimed") && !card.contains("review"), "{key}: {card}");
        assert!(!card.contains("task-flag"), "{key}: {card}");
    }
}

/// Home's grid is orch and the four workers, the same card as beside the terminals.
#[test]
fn home_shows_orch_and_the_four_worker_cards() {
    let Some(all) = rendered() else { return };
    let home = markup(&all, "homeCards");
    assert_eq!(home.matches("<button class=\"mc-card").count(), 5, "{home}");
    assert!(card_in(&home, "orch").contains("mc-card--orch"), "{home}");
    assert!(card_in(&home, "worker-1").contains("in-progress 3 min"), "{home}");
    let two = card_in(&home, "worker-2");
    assert!(two.contains("mc-card__state--done") && !two.contains("verdict"), "{two}");
}

/// A worker's task sits under "No goal" until it is attached, and a row counts
/// the panes that flagged it, not the flags.
#[test]
fn a_flagged_task_counts_its_flaggers_and_an_attached_one_joins_its_goal() {
    let Some(all) = rendered() else { return };
    let page = markup(&all, "flagged");
    let curated = markup(&all, "curatedList");
    let list = curated.as_str();
    let stray = list.split("No goal").nth(1).expect("a No goal group");
    assert!(
        stray.contains(">#2<") && !stray.contains(">#3<"),
        "the attached task left the group: {stray}"
    );
    assert!(row(&rows(list), "2").contains("flagged by 2"), "three flags, two panes: {list}");
    assert!(!row(&rows(list), "3").contains("flagged by"), "{list}");

    let chain = page.split("<ol class=\"chain\">").nth(1).expect("the chain");
    for text in [
        "flagged it as not worth doing",
        "the suite reads those fixtures",
        "and so does CI",
        "agreed",
    ] {
        assert!(chain.contains(text), "the chain says {text:?}: {chain}");
    }
    let controls = acts_of(&page);
    for label in ["Flag", "Remove", "Release"] {
        assert!(controls.contains(&format!(">{label}<")), "a live task offers {label}: {controls}");
    }
    assert!(!controls.contains(">Restore<"), "{controls}");

    let attached = markup(&all, "attached");
    assert!(
        attached.contains("put it under #1") && attached.contains("#1 one grammar"),
        "{attached}"
    );
    let goal = attached
        .split("<span class=\"task-fact__k\">Goal</span>")
        .nth(1)
        .expect("the goal control");
    assert!(goal.contains("<option value=\"1\" selected=\"\">#1 one grammar"), "{goal}");

    let unowned = markup(&all, "unowned");
    let rows = rows(&unowned);
    assert_eq!(rows.len(), 2, "the goal and its one unowned task:\n{unowned}");
    assert!(rows[1].contains(">#3<") && unowned.contains("filter tasks by owner"), "{unowned}");
}

/// A row that needs awareness gets a gold edge and a gold pill (D-208); a failed
/// receipt is ink, with no coral.
#[test]
fn a_row_says_its_signal_in_words_without_a_pill_or_an_edge() {
    let Some(all) = rendered() else { return };
    let curated = markup(&all, "curatedList");
    let flagged = row(&rows(&curated), "2").to_string();
    assert!(
        flagged.contains("task-row__aware task-row__flagged\">flagged by 2<"),
        "flagged is aware text: {flagged}"
    );
    assert!(
        !flagged.contains("rowedge") && !flagged.contains("pill--wait"),
        "no edge, no pill (D-307): {flagged}"
    );
    assert!(
        !row(&rows(&curated), "3").contains("flagged"),
        "a row with nothing flagged says nothing: {curated}"
    );

    let red = markup(&all, "redList");
    let failed = row(&rows(&red), "2").to_string();
    assert!(failed.contains("task-row__receipt is-failed\">exit 101<"), "{failed}");
    assert!(!failed.contains("rowedge") && !failed.contains("pill--bad"), "{failed}");

    let css =
        std::fs::read_to_string(render::root().join("ui/src/styles.css")).expect("styles.css");
    for marker in [
        ".pill--bad::before { clip-path: polygon(",
        ".pill--wait::before { background: none; border: 1.5px solid currentColor;",
        ".pill--ok::before { border-radius: 50%; }",
        ".rowedge--ink::before { background: var(--fg-mute); }",
    ] {
        assert!(css.contains(marker), "the stylesheet draws {marker}");
    }
    for rule in css
        .lines()
        .filter(|l| [".stage-strip", ".task-exit", ".ig-pill"].iter().any(|p| l.starts_with(p)))
    {
        assert!(!rule.contains("coral") && !rule.contains("green"), "ink only: {rule}");
    }
}

/// Flag and remove each ask for one reason, and neither can be sent without it.
#[test]
fn flagging_and_removing_ask_for_a_reason() {
    let Some(all) = rendered() else { return };
    for (key, title, label) in [
        ("flagging", "Flag #2", "why it is not worth doing"),
        ("removing", "Remove #2", "why it is destructive or counterproductive"),
    ] {
        let page = markup(&all, key);
        let form = page
            .split("task-form--reason")
            .nth(1)
            .unwrap_or_else(|| panic!("no reason form: {page}"));
        assert!(form.contains(title) && form.contains(label), "{form}");
        assert!(form.contains("disabled=\"\"") && form.contains("a reason is required"), "{form}");
    }
}

/// A removed task leaves the list and its goal's counts, shows under Removed
/// with its whole chain, and comes back with the status it had.
#[test]
fn a_removed_task_is_hidden_until_asked_for_and_can_be_restored() {
    let Some(all) = rendered() else { return };
    let removed = markup(&all, "removed");
    assert!(
        !removed.contains(">#2<") && !removed.contains("No goal"),
        "hidden by default:\n{removed}"
    );

    let only = markup(&all, "removedOnly");
    let removed_list = markup(&all, "removedList");
    let rows = rows(&removed_list);
    assert_eq!(rows.len(), 1, "only the removed task:\n{removed_list}");
    assert!(
        rows[0].contains("task__status--removed") && rows[0].contains("flagged by 2"),
        "{}",
        rows[0]
    );
    let chain = only.split("<ol class=\"chain\">").nth(1).expect("the chain");
    assert!(
        chain.contains("removed it") && chain.contains("it deletes what the suite reads"),
        "{chain}"
    );
    assert!(
        chain.contains("opened this") && chain.contains("took this up"),
        "the chain is kept: {chain}"
    );
    let controls = only.split("<article class=\"task-page\"").nth(1).expect("the task page");
    assert!(controls.contains(">Restore<"), "{controls}");
    for label in ["Edit", "Remove", "Close as dropped", "Release"] {
        assert!(
            !controls.contains(&format!(">{label}<")),
            "a removed task offers no {label}: {controls}"
        );
    }

    let restored = markup(&all, "restored");
    let restored_list = markup(&all, "restoredList");
    let back = row(&self::rows(&restored_list), "2").to_string();
    assert!(
        back.contains("stage-strip")
            && !back.contains("task__status--removed")
            && back.contains("worker-2"),
        "{back}"
    );
    assert!(restored.contains("restored it") && restored.contains("it was a rename"), "{restored}");

    let feed = markup(&all, "curated_activity");
    for line in [
        "worker-3 flagged #2 as not worth doing — the suite reads those fixtures",
        "orch put #3 under goal #1",
        "orch removed #2 — it deletes what the suite reads",
        "operator restored #2 — it was a rename",
    ] {
        assert!(feed.contains(line), "the feed says {line:?}: {feed}");
    }
}

/// Releasing or removing only writes the record, so the form offers to message
/// the owner, and only an owner that is a pane of this session.
#[test]
fn release_and_remove_offer_to_tell_a_live_owner_to_stop() {
    let Some(all) = rendered() else { return };
    assert!(markup(&all, "releasingLive").contains("message worker-1 to stop work on it"));
    assert!(markup(&all, "removing").contains("message worker-2 to stop work on it"));
    for key in ["releasing", "flagging"] {
        assert!(!markup(&all, key).contains("to stop work on it"), "{key} offers no stop message");
    }
}

/// The "not taken up" clock does not run for an owner from an earlier session.
#[test]
fn an_earlier_runs_assignment_is_not_waited_on() {
    let Some(all) = rendered() else { return };
    let stale = markup(&all, "stale");
    assert!(stale.contains("task-carried") && stale.contains("from run "), "{stale}");
    assert!(!stale.contains("not taken up") && !stale.contains("never taken up"), "{stale}");
}

/// Now orders open tasks by latest activity, names the stale one, and the
/// ordering, threshold and landed count hold on timed fixtures (D-200).
#[test]
fn now_lists_open_tasks_newest_activity_first_and_marks_the_stale_one() {
    let Some(all) = rendered() else { return };
    let pure = &all["pure"];
    assert_eq!(pure["stale"], 900_000, "the stale threshold is 15 minutes");
    assert_eq!(
        pure["order"],
        serde_json::json!([4, 3, 2]),
        "newest activity first, not taken up left out"
    );
    assert_eq!(pure["workerThree"], serde_json::json!([4]));
    assert_eq!(
        pure["staleAt"],
        serde_json::json!([true, false, false]),
        "exactly 15 minutes is not stale"
    );
    assert_eq!(
        pure["edge"],
        serde_json::json!([false, true]),
        "one millisecond past the threshold is"
    );
    assert_eq!(pure["landed"], serde_json::json!([1, 1, 0]), "landed counts the run's own dones");
    assert_eq!(
        pure["declared"],
        serde_json::json!(["./crates/parser/lex.rs", "crates/parser-cli"])
    );
    assert_eq!(
        pure["overlaps"],
        serde_json::json!([{
            "a": {"task": 3, "owner": "worker-2"},
            "b": {"task": 4, "owner": "worker-3"},
            "paths": ["crates/parser/lex.rs"],
        }]),
        "a directory meets what is under it, not a sibling sharing its prefix"
    );
    assert_eq!(pure["mine"], serde_json::json!([3, 4]));
    assert_eq!(pure["otherLineage"], serde_json::json!([]));

    let list = markup(&all, "nowList");
    let rows = rows(&list);
    assert_eq!(rows.len(), 3, "three tasks in flight:\n{list}");
    for (row, number) in rows.iter().zip(["#4", "#3", "#2"]) {
        assert!(
            row.contains(&format!(">{number}<")) && row.contains("task-row--now"),
            "{number}: {row}"
        );
    }
    assert!(rows[0].contains("5m ago") && !rows[0].contains("stale"), "{}", rows[0]);
    assert!(rows[0].contains("task-row__tag\">blocked<"), "{}", rows[0]);
    assert!(rows[0].contains("[blocked] tokenizer first"), "{}", rows[0]);
    assert!(rows[1].contains(">exit 0<") && rows[1].contains("15m ago"), "{}", rows[1]);
    assert!(!rows[1].contains("stale"), "15 minutes exactly is not stale: {}", rows[1]);
    assert!(!rows[1].contains("task-row__aware"), "a receipt waits on nobody: {}", rows[1]);
    assert!(rows[1].contains("overlaps #4 worker-3"), "{}", rows[1]);
    assert!(rows[2].contains("task-row__aware\">stale 30m<"), "{}", rows[2]);
    assert!(rows[2].contains("#1 one grammar") && rows[2].contains("stage-strip"), "{}", rows[2]);
    assert!(list.contains("landed this run (1)"), "{list}");
    assert!(list.contains(">Now<") && list.contains(">By goal<"), "{list}");
    assert!(!list.contains("Closed"), "the status tabs belong to By goal:\n{list}");
}

#[test]
fn now_with_nothing_in_flight_says_so_and_keeps_the_landed_line() {
    let Some(all) = rendered() else { return };
    let empty = markup(&all, "nowEmpty");
    assert!(empty.contains("nothing in flight"), "{empty}");
    assert!(empty.contains("every task is closed or not yet taken up"), "{empty}");
    assert!(empty.contains("landed this run (1)"), "{empty}");
    assert!(rows(&empty).is_empty(), "no rows:\n{empty}");
}

#[test]
fn by_goal_carries_the_tab_bar_and_the_status_tabs() {
    let Some(all) = rendered() else { return };
    let tabs = markup(&all, "nowByGoal");
    assert!(tabs.contains("aria-label=\"Tasks view\""), "{tabs}");
    assert!(tabs.contains("Open 4") && tabs.contains("Closed 2"), "{tabs}");
    assert!(!tabs.contains("task-row--now") && !tabs.contains("landed this run"), "{tabs}");
}
