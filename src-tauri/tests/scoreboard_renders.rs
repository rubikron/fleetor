//! **The Scoreboard renders setups with their intervals, small samples as counts and
//! absences said** (WP-34, WP-38, D-160, D-205).
//!
//! `fleetor_core::scoreboard` proves the counts. What it cannot prove is that they
//! reach a screen: a component that dropped a column, drew a rate under n = 5 or
//! worded a comparison nobody earned would pass every backend test. This renders the real
//! component and asserts on the markup React produced, `history_row_renders.rs`'s
//! move (C63).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMPONENT: &str = "ui/src/components/Scoreboard.tsx";
const PROBE: &str = "src-tauri/tests/scoreboard_probe/render.tsx";
const BUNDLER: &str = "node_modules/.bin/esbuild";
const RUNTIME: &str = "node";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("src-tauri has a parent").to_path_buf()
}

fn announce(lines: &[String]) {
    let banner = format!(
        "\n\
         ┌──────────────────────────────────────────────────────────────────┐\n\
         {}\n\
         └──────────────────────────────────────────────────────────────────┘\n",
        lines.iter().map(|l| format!("│ {l}")).collect::<Vec<_>>().join("\n")
    );
    let stderr = std::io::stderr();
    let mut stderr = stderr.lock();
    let _ = stderr.write_all(banner.as_bytes());
    let _ = stderr.flush();
}

/// What the probe printed, or `None` with a banner explaining what this machine did
/// not measure. A missing probe or component is a failure, never a skip (D-081);
/// only a missing `esbuild`/`node` skips.
fn rendered() -> Option<serde_json::Value> {
    let root = repo_root();

    for required in [PROBE, COMPONENT] {
        assert!(
            root.join(required).is_file(),
            "{required} is part of this test. It is missing, which is a deleted component or a \
             deleted probe rather than an absent toolchain (C63). Restore it; do not delete \
             this test."
        );
    }

    let bundler = root.join(BUNDLER);
    if !bundler.is_file() {
        announce(&[
            format!("SKIPPED: the Scoreboard render tier — {BUNDLER} is not installed."),
            "  Run `npm install`. Nothing below was measured: that the Scoreboard".into(),
            "  mounts and prints its setup rows, intervals and honest absences (WP-38).".into(),
            "  This machine is running a strictly weaker suite.".into(),
        ]);
        return None;
    }

    let bundle = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("scoreboard_probe-{:?}.cjs", std::thread::current().id()));
    let built = Command::new(&bundler)
        .arg(root.join(PROBE))
        .args(["--bundle", "--platform=node", "--format=cjs", "--jsx=automatic"])
        .arg(format!("--outfile={}", bundle.display()))
        .arg("--log-level=warning")
        .current_dir(&root)
        .output();

    let built = match built {
        Ok(out) => out,
        Err(e) => {
            announce(&[
                format!("SKIPPED: the Scoreboard render tier — could not run {BUNDLER}: {e}."),
                "  Nothing about the Scoreboard's markup was measured.".into(),
            ]);
            return None;
        }
    };
    assert!(
        built.status.success(),
        "bundling {PROBE} failed. The probe imports the real {COMPONENT}, so this is that \
         component failing to build:\n{}\n{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );

    let ran = match Command::new(RUNTIME).arg(&bundle).current_dir(&root).output() {
        Ok(out) => out,
        Err(e) => {
            announce(&[
                format!("SKIPPED: the Scoreboard render tier — no `{RUNTIME}` on PATH ({e})."),
                "  The view was not rendered, so nothing about it was measured.".into(),
            ]);
            return None;
        }
    };
    assert!(
        ran.status.success(),
        "{PROBE} did not render. This is the component throwing, not a missing toolchain:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );

    let out = String::from_utf8_lossy(&ran.stdout).to_string();
    Some(serde_json::from_str(&out).unwrap_or_else(|e| {
        panic!("{PROBE} must print the renderings as JSON: {e}\n--- stdout ---\n{out}")
    }))
}

/// One rendering, by the key the probe printed it under.
fn markup(all: &serde_json::Value, key: &str) -> String {
    all.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| panic!("{PROBE} printed no `{key}`: {all}"))
        .to_string()
}

/// **Rows are setups, named role · harness · model as recorded, with the old
/// per-lineage table, scope tabs and lineage pills gone** (D-204).
#[test]
fn rows_are_setups_and_the_per_lineage_table_is_gone() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    for needle in [
        "claude · claude-sonnet-4-6",
        "opencode · beam-free",
        "claude · claude-opus-4-7",
        ">worker<",
        ">orch<",
        "confirmed",
        "rework",
        "check gap",
    ] {
        assert!(html.contains(needle), "the Scoreboard no longer renders `{needle}`:\n{html}");
    }
    for gone in ["score-expand", "This run", "All archived", "pick a lineage", "score-card"] {
        assert!(!html.contains(gone), "the per-lineage view is back (`{gone}`):\n{html}");
    }
    let unrecorded = markup(&all, "unrecorded");
    assert!(unrecorded.contains("not recorded · not recorded"), "{unrecorded}");
}

/// **Rows with n of 5 or more show a percentage, "k of n" and a dot with whiskers; rows
/// under it show counts and pips only, below a divider** (D-205, D-206).
#[test]
fn interval_rows_plot_and_small_rows_show_pips_under_the_divider() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    for needle in
        ["78%", "45–94", "7 of 9", "class=\"iv\"", "class=\"dot\"", "--lo:45.2", "--p:77.7"]
    {
        assert!(html.contains(needle), "the interval row no longer renders `{needle}`:\n{html}");
    }
    let (above, below) = html
        .split_once("not enough data (n &lt; 5)")
        .unwrap_or_else(|| panic!("no divider:\n{html}"));
    assert!(above.contains("class=\"dot\"") && !above.contains("sb-pips"), "{above}");
    assert!(
        !below.contains("class=\"dot\"") && !below.contains("class=\"iv\""),
        "a row under n = 5 draws no whisker:\n{below}"
    );
    for needle in ["2 of 3", "goals met 2 of 3", "not available", "sb-pips"] {
        assert!(below.contains(needle), "the small rows no longer render `{needle}`:\n{below}");
    }
    assert_eq!(below.matches("<i class=\"f\"></i>").count(), 5, "{below}");
    assert_eq!(below.matches("<i class=\"\"></i>").count(), 7, "{below}");
    let (orch, worker) = below.split_once("cursor").expect("cursor row");
    assert!(orch.contains("claude-opus-4-7") && !worker.contains("claude-opus-4-7"), "orch first");
}

/// **The footnote about independence appears under an interval row and not otherwise.**
#[test]
fn the_footnote_states_that_tasks_are_not_independent() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    assert!(
        html.contains("Intervals treat tasks as independent; tasks in one run aren’t."),
        "{html}"
    );
    assert!(!markup(&all, "early").contains("Intervals treat tasks"), "no interval, no footnote");
}

/// **"No clear difference on confirmed" is worded only when the view says every
/// compared interval overlaps, and the shared band is drawn only then** (D-205).
#[test]
fn no_clear_difference_is_worded_only_when_every_interval_overlaps() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    assert!(
        html.contains(
            "no clear difference on confirmed between these three setups: their intervals overlap"
        ),
        "{html}"
    );
    assert_eq!(html.matches("class=\"band\"").count(), 3, "one band per compared row:\n{html}");
    let apart = markup(&all, "apart");
    assert!(!apart.contains("no clear difference") && !apart.contains("class=\"band\""), "{apart}");
    assert!(apart.contains("class=\"dot\""), "the rows themselves still draw:\n{apart}");
}

/// **When every setup is under n = 5 the view says so and shows counts only.**
#[test]
fn the_early_state_says_there_is_not_enough_data() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "early");
    for needle in [
        "not enough data yet: 11 tasks across all runs",
        "every setup is under n = 5, so rows show counts only",
        "3 of 4",
    ] {
        assert!(html.contains(needle), "the early state no longer renders `{needle}`:\n{html}");
    }
    assert!(
        !html.contains("class=\"dot\"") && !html.contains("n &lt; 5)"),
        "no whisker and no divider when nothing is above it:\n{html}"
    );
}

/// **Nothing is ranked or graded** (D-092, D-160, D-206): no rendering says rank, best,
/// winner or grade. The sort control and the carets are allowed; a word that orders
/// setups by merit is not.
#[test]
fn nothing_is_ranked_or_graded() {
    let Some(all) = rendered() else { return };
    let mut pages: Vec<(String, String)> =
        ["populated", "apart", "early", "empty", "unsorted", "filtered", "filteredEmpty"]
            .iter()
            .map(|k| (k.to_string(), markup(&all, k)))
            .collect();
    for (key, html) in all["sorts"].as_object().expect("sorts") {
        pages.push((format!("sorted {key}"), html.as_str().expect("markup").to_string()));
    }
    for (key, html) in all["drills"].as_object().expect("drills") {
        pages.push((format!("drill {key}"), html.as_str().expect("markup").to_string()));
    }
    for (key, html) in all["teams"].as_object().expect("teams") {
        match html.as_str() {
            Some(html) => pages.push((format!("teams {key}"), html.to_string())),
            None => {
                for (sort, html) in html.as_object().expect("team sorts") {
                    pages
                        .push((format!("teams sorted {sort}"), html.as_str().unwrap().to_string()));
                }
            }
        }
    }
    assert!(pages.len() > 40, "the sorted and drill-in renderings are part of this guard");
    for (key, html) in pages {
        let lower = html.to_ascii_lowercase();
        for word in ["rank", "best", "winner", "grade"] {
            assert!(!lower.contains(word), "the Scoreboard ({key}) says `{word}`:\n{lower}");
        }
    }
}

fn sorted(all: &serde_json::Value, key: &str) -> String {
    all["sorts"][key].as_str().unwrap_or_else(|| panic!("no sort {key}")).to_string()
}

fn at(html: &str, name: &str) -> usize {
    html.find(&format!("· {name}<")).unwrap_or_else(|| panic!("no row {name}:\n{html}"))
}

/// **Interventions, cost per accepted and median time render, each cost in its own words
/// and no other** (D-164, D-165, D-205).
#[test]
fn the_new_columns_render_each_cost_wording_and_the_time() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    for needle in [
        "interventions",
        "per task",
        "cost per accepted",
        "median time",
        "<b>0.44</b>",
        "4 of 9 tasks",
        "$0.31<br/><span class=\"sb-mute\">list price</span>",
        "tokens only",
        "not comparable",
        "1 across 3 tasks",
        "2 across 3 goals",
        ">11m<",
        ">1h 5m<",
        ">9m<",
        ">14m<",
    ] {
        assert!(html.contains(needle), "a new column no longer renders `{needle}`:\n{html}");
    }
    assert_eq!(html.matches("list price").count(), 1, "only the priced setup has a price");
    assert_eq!(html.matches('$').count(), 1, "{html}");
    assert_eq!(html.matches("tokens only").count(), 1, "{html}");
    assert!(html.matches("not available").count() >= 3, "cursor and orch say why: {html}");
    assert!(html.contains("—"), "an orch row has no median time");
}

/// **The active sort header carries a caret, only it does, and it shows direction** (D-206).
#[test]
fn the_sorted_header_has_a_caret_and_the_others_have_none() {
    let Some(all) = rendered() else { return };
    let plain = markup(&all, "unsorted");
    assert!(!plain.contains('▴') && !plain.contains('▾'), "default order has no caret:\n{plain}");
    assert!(!plain.contains("is-sorted"), "{plain}");
    let asc = sorted(&all, "cost:asc");
    assert!(asc.contains("cost per accepted<span class=\"sb-caret\"> ▴</span>"), "{asc}");
    assert_eq!((asc.matches('▴').count(), asc.matches("is-sorted").count()), (1, 1), "{asc}");
    let desc = sorted(&all, "cost:desc");
    assert!(desc.contains("cost per accepted<span class=\"sb-caret\"> ▾</span>"), "{desc}");
    assert!(sorted(&all, "median:asc").contains("median time<span class=\"sb-caret\">"));
}

/// **A header sorts by that measure alone, and a cell with no number sorts last whichever
/// way the column runs** (D-206).
#[test]
fn each_column_sorts_alone_and_cells_with_no_number_sort_last() {
    let Some(all) = rendered() else { return };
    let order = |key: &str, names: [&str; 3]| {
        let html = sorted(&all, key);
        let p: Vec<usize> = names.iter().map(|n| at(&html, n)).collect();
        assert!(p[0] < p[1] && p[1] < p[2], "{key} orders {names:?} wrongly:\n{html}");
    };
    let plain = markup(&all, "unsorted");
    assert!(
        at(&plain, "mid-a") < at(&plain, "low-b") && at(&plain, "low-b") < at(&plain, "none-c")
    );
    order("cost:asc", ["low-b", "mid-a", "none-c"]);
    order("cost:desc", ["mid-a", "low-b", "none-c"]);
    order("median:asc", ["low-b", "mid-a", "none-c"]);
    order("median:desc", ["mid-a", "low-b", "none-c"]);
    order("confirmed:asc", ["mid-a", "none-c", "low-b"]);
    order("confirmed:desc", ["low-b", "none-c", "mid-a"]);
    order("rework:asc", ["low-b", "mid-a", "none-c"]);
    order("check_gap:asc", ["low-b", "mid-a", "none-c"]);
    order("interventions:asc", ["low-b", "mid-a", "none-c"]);
    order("interventions:desc", ["none-c", "mid-a", "low-b"]);
}

/// **Rows under n = 5 stay under the divider and above it only rows with enough tasks,
/// whatever the sort** (D-206).
#[test]
fn small_rows_never_rise_above_the_divider_under_any_sort() {
    let Some(all) = rendered() else { return };
    let divider = "not enough data (n &lt; 5)";
    let mut pages: Vec<(String, String)> = vec![("unsorted".into(), markup(&all, "unsorted"))];
    for (key, html) in all["sorts"].as_object().expect("sorts") {
        pages.push((key.clone(), html.as_str().expect("markup").to_string()));
    }
    assert_eq!(pages.len(), 13);
    for (key, html) in pages {
        let (above, below) =
            html.split_once(divider).unwrap_or_else(|| panic!("{key}: no divider"));
        for small in ["tiny-d", "orch-small"] {
            assert!(!above.contains(small) && below.contains(small), "{key}: {small}\n{html}");
        }
        for big in ["mid-a", "low-b", "none-c"] {
            assert!(above.contains(big) && !below.contains(big), "{key}: {big}\n{html}");
        }
    }
}

/// **A filter with no rows says so in a dashed box and keeps the filters to change**, and
/// the plain empty state does not claim a filter did it.
#[test]
fn an_empty_filter_result_says_so_and_keeps_the_chips() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "filteredEmpty");
    for needle in ["no runs match these filters", "class=\"sb-empty\"", "all repos", "harness-test"]
    {
        assert!(
            html.contains(needle),
            "the empty filter result no longer renders `{needle}`:\n{html}"
        );
    }
    assert!(!html.contains("No tasks counted yet") && !html.contains("sb-row"), "{html}");
    assert!(!markup(&all, "empty").contains("no runs match"), "no filter, no such claim");
}

/// **Repo and time chips list all and each repo seen, and mark the ones in force** (D-204).
#[test]
fn the_filters_list_every_repo_and_mark_the_active_ones() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    for needle in [
        "<span>Repo</span>",
        ">Time</span>",
        "<button type=\"button\" class=\"sb-chip is-on\" aria-pressed=\"true\">all repos</button>",
        "aria-pressed=\"false\">dubhacks26</button>",
        "aria-pressed=\"false\">harness-test</button>",
        "aria-pressed=\"true\">all</button>",
        "aria-pressed=\"false\">30d</button>",
        "aria-pressed=\"false\">7d</button>",
    ] {
        assert!(html.contains(needle), "the filters no longer render `{needle}`:\n{html}");
    }
    let on = markup(&all, "filtered");
    assert!(
        on.contains("class=\"sb-chip is-on\" aria-pressed=\"true\">harness-test</button>"),
        "{on}"
    );
    assert!(on.contains("class=\"sb-chip is-on\" aria-pressed=\"true\">7d</button>"), "{on}");
}

/// **Loading, nothing counted and a bad file are each said in words**, and a bad file
/// does not blank the rows.
#[test]
fn empty_loading_and_read_error_states_are_worded() {
    let Some(all) = rendered() else { return };
    let empty = markup(&all, "empty");
    assert!(empty.contains("No tasks counted yet") && !empty.contains("sb-row"), "{empty}");
    assert!(markup(&all, "loading").contains("Reading archives"));
    let errors = markup(&all, "errors");
    assert!(
        errors.contains("Could not read")
            && errors.contains("run 2026-10-30: its log could not be read"),
        "{errors}"
    );
    assert!(errors.contains("claude-sonnet-4-6"), "a bad file does not blank the rows:\n{errors}");
}

/// The open row's drill-in alone, without the table around it.
fn drill(all: &serde_json::Value, key: &str) -> String {
    let page = all["drills"][key].as_str().unwrap_or_else(|| panic!("no drill {key}"));
    let from = page.find("<div class=\"sb-dr").unwrap_or_else(|| panic!("no drill-in:\n{page}"));
    let rest = &page[from..];
    rest[..rest.find("<div class=\"sb-row").unwrap_or(rest.len())].to_string()
}

/// **An open row shows its six blocks, the tasks linked only where the app can open them,
/// four at a time with the rest counted, each outcome in its own pill** (D-204, D-205).
#[test]
fn an_open_row_renders_the_drill_in_blocks() {
    let Some(all) = rendered() else { return };
    let html = drill(&all, "full");
    for needle in [
        "Tasks behind these numbers",
        "9, newest first",
        "… 2 more",
        "messages per task",
        "<span>1.56</span>",
        "clears / compacts per task",
        "<span>0.11</span>",
        "survival after trunk",
        "As reviewer",
        "gave 6 verdicts · 5 met · 1 later contradicted (#9 reopened after met)",
        "contradicted = reopened, reworked, or never reached trunk after a met verdict",
        "Guardrail blocks",
        "2 across 9 tasks",
        "write outside worktree refused · 14:02",
        "Availability",
    ] {
        assert!(html.contains(needle), "the drill-in no longer renders `{needle}`:\n{html}");
    }
    let page = all["drills"]["full"].as_str().expect("markup");
    assert!(page.contains("aria-expanded=\"true\"") && page.contains("▾"), "{page}");
    assert_eq!(html.matches("<li>").count(), 4, "four tasks show before the rest:\n{html}");
    assert!(html.contains("pill pill--ok\">confirmed after rework<"), "{html}");
    assert!(html.contains("pill pill--ok\">confirmed<"), "{html}");
    assert!(html.contains("pill pill--wait\">needed rework<"), "{html}");
    assert!(html.contains("pill pill--quiet\">dropped<"), "{html}");
    assert!(!html.contains("an old open task"), "the fifth task waits behind `… 2 more`");
    assert_eq!(html.matches("sb-dr__link\"").count(), 1, "only #14 is a live task:\n{html}");
    assert!(
        html.contains("<span class=\"sb-dr__title\">lexer keeps line numbers</span>"),
        "{html}"
    );
    assert!(!html.contains('$'), "no per-task price is invented:\n{html}");
    let closed = markup(&all, "populated");
    assert!(!closed.contains("sb-dr") && closed.contains("aria-expanded=\"false\""), "{closed}");
}

/// **A guardrail journal that cannot be read says "not available", never zero; a journal
/// with no line for the setup says zero across its tasks** (D-205).
#[test]
fn guardrail_blocks_say_not_available_and_never_zero() {
    let Some(all) = rendered() else { return };
    let missing = drill(&all, "noPair");
    assert!(
        missing.contains("Guardrail blocks <span>not available</span>"),
        "an unreadable journal is not available:\n{missing}"
    );
    assert!(!missing.contains("across 9 tasks"), "{missing}");
    let zero = drill(&all, "zero");
    assert!(zero.contains("0 across 9 tasks") && !zero.contains("not available"), "{zero}");
}

/// **Availability shows time rate-limited and errored, a count of exits and the share of seat
/// time across the runs that recorded; a setup with no record says "collecting"** (D-207).
#[test]
fn availability_shows_the_record_or_says_collecting() {
    let Some(all) = rendered() else { return };
    let full = drill(&all, "full");
    for needle in [
        "<div class=\"sb-dr__h\">Availability</div>",
        "<span>rate-limited</span><span>12m</span>",
        "<span>errored</span><span>0</span>",
        "<span>exited</span><span>1</span>",
        "<span>across 4 runs</span><span>4% of seat time</span>",
        "older rows without recorded runs show &quot;availability: collecting (recorded from this version on)&quot;",
    ] {
        assert!(full.contains(needle), "the Availability block no longer renders `{needle}`:\n{full}");
    }
    assert!(!full.contains("<span class=\"sb-mute\">collecting (recorded"), "{full}");

    let none = drill(&all, "collectingAvailability");
    assert!(
        none.contains("<span class=\"sb-mute\">collecting (recorded from this version on)</span>"),
        "{none}"
    );
    assert!(!none.contains("seat time") && !none.contains("rate-limited"), "{none}");

    let small = drill(&all, "smallAvailability");
    assert!(small.contains("<span>1h 5m</span>"), "{small}");
    assert!(small.contains("<span>across 1 run</span><span>&lt;1% of seat time</span>"), "{small}");
    assert!(small.contains("<span>&lt;1m</span>"), "{small}");

    let bare = drill(&all, "noSeatTime");
    assert!(bare.contains("<span>collecting</span>") && !bare.contains("NaN"), "{bare}");
}

/// **Head-to-head appears only when the view hands over a pair, with its caveat** (D-204).
#[test]
fn head_to_head_is_absent_when_no_pair_exists() {
    let Some(all) = rendered() else { return };
    let none = drill(&all, "noPair");
    assert!(!none.contains("Head-to-head") && !none.contains("shown because"), "{none}");
    let some = drill(&all, "full");
    for needle in [
        "Head-to-head",
        "#12 lexer keeps line numbers: sonnet met first review · opus needed 1 rework",
        "shown because this pair worked the same task; one task is an example, not a comparison",
    ] {
        assert!(some.contains(needle), "head-to-head no longer renders `{needle}`:\n{some}");
    }
}

/// **Survival after trunk reads "collecting" until a commit could be checked, then k of n**
/// (D-205), and a seat that wrote no verdict says so rather than "0 met".
#[test]
fn survival_reads_collecting_until_there_is_data() {
    let Some(all) = rendered() else { return };
    let collecting = drill(&all, "full");
    assert!(collecting.contains("<span class=\"sb-mute\">collecting</span>"), "{collecting}");
    assert!(!collecting.contains("reached trunk</span>"), "{collecting}");
    let reached = drill(&all, "reached");
    assert!(reached.contains("<span>5 of 7 reached trunk</span>"), "{reached}");
    assert!(!reached.contains("<span class=\"sb-mute\">collecting</span>"), "{reached}");
    let quiet = drill(&all, "noVerdicts");
    assert!(quiet.contains("gave no verdicts") && !quiet.contains("0 met"), "{quiet}");
    assert!(drill(&all, "loading").contains("Reading the evidence"));
}

fn teams(all: &serde_json::Value, key: &str) -> String {
    all["teams"][key].as_str().unwrap_or_else(|| panic!("no teams rendering {key}")).to_string()
}

const NO_DIFFERENCE: &str = "≈ no clear difference on confirmed — the two intervals overlap";

/// **A Teams row is one fleet composition: its name, runs, tasks, both measures, the
/// interventions and the cost, each cost in the Setups wording** (D-204, D-205).
#[test]
fn teams_render_one_row_per_composition_with_its_name_and_measures() {
    let Some(all) = rendered() else { return };
    let html = teams(&all, "populated");
    for needle in [
        "<b>opus orch + 4× sonnet</b>",
        "<b>opus orch + 4× beam-free</b>",
        "<b>opus orch + 2× sonnet + 2× codex</b>",
        ">team<",
        ">runs<",
        ">tasks<",
        ">confirmed",
        ">rework",
        "interventions",
        "cost per accepted",
        "77%",
        "57–90",
        "17 of 22",
        "<b>0.41</b>",
        "9 of 22 tasks",
        "$0.31<br/><span class=\"sb-mute\">list price</span>",
        "tokens only",
        "not comparable",
        "2 across 4 tasks",
        "3 of 4",
    ] {
        assert!(html.contains(needle), "Teams no longer renders `{needle}`:\n{html}");
    }
    assert_eq!(html.matches("sb-row--team").count(), 4, "a header and three rows:\n{html}");
    assert!(!html.contains("check gap") && !html.contains("median time"), "{html}");
    assert!(!html.contains("sb-dr") && !html.contains("aria-expanded"), "no drill-in on Teams");
}

/// **The overlap line sits between two adjacent rows with enough tasks whose confirmed
/// intervals overlap, and nowhere else** (D-205).
#[test]
fn the_overlap_line_appears_exactly_between_adjacent_rows_whose_intervals_overlap() {
    let Some(all) = rendered() else { return };
    let line = format!("<div class=\"sb-nodiff\">{NO_DIFFERENCE}</div>");
    let html = teams(&all, "populated");
    assert_eq!(html.matches(&line).count(), 1, "{html}");
    let (before, after) = html.split_once(&line).unwrap();
    assert!(before.contains("4× sonnet") && !before.contains("beam-free"), "{html}");
    assert!(after.contains("beam-free"), "{html}");
    assert_eq!(html.matches("class=\"band\"").count(), 2, "both rows draw the shared band");

    let apart = teams(&all, "apart");
    assert!(!apart.contains("no clear difference") && !apart.contains("class=\"band\""), "{apart}");
    assert!(apart.contains("class=\"dot\""), "the rows themselves still draw:\n{apart}");

    let gap = teams(&all, "gap");
    assert!(
        !gap.contains("no clear difference"),
        "high-a and high-c overlap but a low row sits between them:\n{gap}"
    );
    let reordered = all["teams"]["sorts"]["confirmed:desc"].as_str().unwrap();
    assert_eq!(reordered.matches(&line).count(), 1, "{reordered}");
    let (before, after) = reordered.split_once(&line).unwrap();
    assert!(before.contains("high-a") && after.contains("high-c"), "{reordered}");
    assert!(!after.contains("low-b") || after.find("high-c") < after.find("low-b"), "{reordered}");
}

/// **A row under n = 5 never joins the overlap line and sits under the divider; with
/// nothing above it there is no divider and the early state says so** (D-205, D-206).
#[test]
fn teams_under_n_5_sit_below_the_divider_and_never_get_an_overlap_line() {
    let Some(all) = rendered() else { return };
    let html = teams(&all, "populated");
    let (above, below) = html
        .split_once("not enough data (n &lt; 5)")
        .unwrap_or_else(|| panic!("no divider:\n{html}"));
    assert!(above.contains("4× sonnet") && above.contains("beam-free"), "{above}");
    assert!(below.contains("2× codex") && below.contains("sb-pips"), "{below}");
    assert!(!below.contains("class=\"dot\"") && !below.contains("no clear difference"), "{below}");

    let early = teams(&all, "early");
    assert!(early.contains("not enough data yet: 7 tasks across all runs"), "{early}");
    assert!(
        !early.contains("n &lt; 5)") && !early.contains("no clear difference"),
        "no divider and no overlap line with nothing above it:\n{early}"
    );
}

/// **Teams sort by one column alone, small rows stay under the divider, and the default
/// order is most runs first** (D-160, D-206).
#[test]
fn teams_sort_by_one_column_and_keep_the_default_order_otherwise() {
    let Some(all) = rendered() else { return };
    let pos = |html: &str, name: &str| html.find(name).unwrap_or_else(|| panic!("no {name}"));
    let plain = teams(&all, "gap");
    assert!(
        pos(&plain, "high-a") < pos(&plain, "low-b")
            && pos(&plain, "low-b") < pos(&plain, "high-c")
    );
    let cheap = all["teams"]["sorts"]["cost:asc"].as_str().unwrap();
    assert!(
        pos(cheap, "low-b") < pos(cheap, "high-c") && pos(cheap, "high-c") < pos(cheap, "high-a")
    );
    assert!(cheap.contains("cost per accepted<span class=\"sb-caret\"> ▴</span>"), "{cheap}");
    let desc = all["teams"]["sorts"]["cost:desc"].as_str().unwrap();
    assert!(pos(desc, "high-a") < pos(desc, "high-c") && pos(desc, "high-c") < pos(desc, "low-b"));
}

/// **The tab strip marks the tab in force and each tab shows only its own table; the
/// setup focus chip belongs to Setups alone** (D-204, D-216).
#[test]
fn the_tabs_switch_tables_and_the_focus_chip_stays_on_setups() {
    let Some(all) = rendered() else { return };
    let setups = markup(&all, "populated");
    assert!(
        setups.contains("class=\"task-tab is-on\" aria-pressed=\"true\">Setups</button>"),
        "{setups}"
    );
    assert!(
        setups.contains("class=\"task-tab \" aria-pressed=\"false\">Teams</button>"),
        "{setups}"
    );
    assert!(!setups.contains("sb-row--team"), "Setups shows no team rows");

    let html = teams(&all, "populated");
    assert!(html.contains("class=\"task-tab \" aria-pressed=\"false\">Setups</button>"), "{html}");
    assert!(
        html.contains("class=\"task-tab is-on\" aria-pressed=\"true\">Teams</button>"),
        "{html}"
    );
    assert!(
        !html.contains("claude-sonnet-4-6") && !html.contains(">worker<"),
        "no setup rows on Teams"
    );
    assert!(
        html.contains("all repos") && html.contains(">30d<"),
        "Teams keeps the repo and time chips"
    );
    assert!(teams(&all, "filteredEmpty").contains("harness-test"), "the chips stay to change");

    assert!(teams(&all, "setupsFocused").contains("sb-chip--focus"), "Setups shows its chip");
    assert!(!teams(&all, "focused").contains("sb-chip--focus"), "Teams never shows it");
    assert_eq!(
        teams(&all, "focused").matches("sb-row--team").count(),
        4,
        "a setup focus does not filter Teams"
    );
}

/// **Teams say nothing counted, a filter with no match, and loading, each in words.**
#[test]
fn teams_empty_filtered_and_loading_states_are_worded() {
    let Some(all) = rendered() else { return };
    let empty = teams(&all, "empty");
    assert!(empty.contains("No teams counted yet") && !empty.contains("sb-row--team"), "{empty}");
    assert!(teams(&all, "filteredEmpty").contains("no runs match these filters"));
    assert!(!empty.contains("no runs match"), "no filter, no such claim");
    assert!(teams(&all, "loading").contains("Reading archives"));
}
