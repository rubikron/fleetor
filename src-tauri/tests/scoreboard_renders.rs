//! **The Scoreboard renders what it was handed, in rail order, with absences said**
//! (WP-34, D-160).
//!
//! `scoreboard.rs` proves the counts. What it cannot prove is that they reach a
//! screen: a component that dropped a column, sorted seats by result or printed a
//! missing spend as zero would pass every backend test. This renders the real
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
            "  mounts and prints its seat rows, counts and honest absences (WP-34).".into(),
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

/// **A seat row names its harness and model and shows accepted against claimed**,
/// so a small sample reads as small, and a seat with several runs offers to expand.
#[test]
fn a_seat_row_names_its_seat_and_states_accepted_against_claimed() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    for needle in [
        "worker-1",
        "claude-code · sonnet",
        "codex · gpt-5.6-terra",
        "<small> of 6</small>",
        "exit 0 · other",
        "/clear · /compact",
    ] {
        assert!(
            html.contains(needle),
            "the Scoreboard no longer renders `{needle}`:
{html}"
        );
    }
    assert_eq!(
        html.matches("class=\"score-expand\"").count(),
        1,
        "only the seat with two runs expands:\n{html}"
    );
}

/// **Rows keep rail order, never result order, and nothing is graded** (D-092):
/// worker-2 has more accepted tasks than worker-1 and still comes after it.
#[test]
fn seats_keep_rail_order_and_nothing_is_ranked() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    let at = |seat: &str| {
        html.find(&format!(">{seat}<"))
            .or_else(|| html.find(&format!("▸ {seat}")))
            .unwrap_or_else(|| panic!("no {seat}:\n{html}"))
    };
    assert!(at("orch") < at("worker-1") && at("worker-1") < at("worker-2"), "{html}");
    let lower = html.to_ascii_lowercase().replace("no score, no ranking", "");
    for word in ["rank", "best", "winner", "grade"] {
        assert!(!lower.contains(word), "the Scoreboard says `{word}`; it only counts:\n{html}");
    }
}

/// **Spend is the vendor's price in the harness's own unit, one card per harness**,
/// with the compactions the vendor wrote beside the ones the fleet sent, and every
/// absent figure said in words rather than shown as zero (D-164, D-165).
#[test]
fn spend_is_one_card_per_harness_and_absences_are_worded() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    for needle in [
        "list price at session end",
        "$28.64",
        "$8.90",
        "7 compactions (vendor) · 3 sent",
        "hasUnknownModelCost",
        "cursor writes no local spend figure",
        "state_5.sqlite: database is locked",
        "tokens used (vendor)",
        "8,102,193",
        "counts re-sent context on every call",
        "reasoning 756 · cache read 13k",
        "tokens in · out",
    ] {
        assert!(html.contains(needle), "the spend cards no longer render `{needle}`:\n{html}");
    }
    assert_eq!(
        html.matches("class=\"score-card\"").count(),
        4,
        "one card each for claude-code, cursor, codex and opencode, never merged:\n{html}"
    );
    let unpriced = html
        .split("worker-3 · sonnet")
        .nth(1)
        .and_then(|rest| rest.split("</span></div>").next())
        .unwrap_or_else(|| panic!("no unpriced seat line:\n{html}"));
    assert!(
        unpriced.contains("class=\"na\">unavailable") && !unpriced.contains('$'),
        "an unpriced seat says unavailable and shows no price:\n{unpriced}"
    );
    assert!(html.contains("class=\"bad\">unreadable<"), "{html}");
}

/// **An expanded seat shows what each run added**, so the runs read as the parts of
/// the total.
#[test]
fn an_expanded_seat_lists_what_each_run_added() {
    let Some(all) = rendered() else { return };
    let closed = markup(&all, "populated");
    assert!(!closed.contains("run 2026-10-18"), "collapsed by default:\n{closed}");
    let open = markup(&all, "expanded");
    for needle in ["aria-expanded=\"true\"", "run 2026-10-18", "$4.43", "$4.47", "reopened"] {
        assert!(open.contains(needle), "the expanded seat no longer renders `{needle}`:\n{open}");
    }
}

/// **A missing archive and a bad file are each said in words.**
#[test]
fn empty_and_read_error_states_are_worded() {
    let Some(all) = rendered() else { return };
    let empty = markup(&all, "empty");
    assert!(empty.contains("No finished runs yet") && empty.contains(">Open History<"), "{empty}");
    let errors = markup(&all, "errors");
    assert!(
        errors.contains("Could not read")
            && errors.contains("run 2026-10-30: its log could not be read"),
        "{errors}"
    );
    assert!(errors.contains("worker-1"), "a bad file does not blank the seats:\n{errors}");
    let nothing = markup(&all, "nothing");
    assert!(nothing.contains("Nothing to count in this lineage"), "{nothing}");
    let loading = markup(&all, "loading");
    assert!(loading.contains("Reading archives"), "{loading}");
}

/// **The live run shows what it added, says it is live and says when it was read**
/// (D-110: a read, not a poll). A reopened fleet's inherited work is not its own.
#[test]
fn the_live_run_shows_its_own_share_and_says_it_is_live() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "live");
    assert!(html.contains("<b>Live</b>") && html.contains("still going"), "{html}");
    assert!(html.contains("task-chip\">read "), "the read time is stated:\n{html}");
    assert!(
        !html.contains("<small> of 6</small>"),
        "the inherited 6 claimed tasks belong to the first run, not this one:\n{html}"
    );
    assert!(html.contains("aria-pressed=\"true\">This run<"), "{html}");
    assert!(
        html.contains("2.1M in · 200k out") && !html.contains("$28.64"),
        "a live seat shows tokens and no price:\n{html}"
    );
    assert!(!html.contains("pick a lineage"), "the lineage picker is not part of the live view");
}

/// **No fleet and a fresh fleet each say so, with no rows invented.**
#[test]
fn live_with_no_fleet_or_no_events_shows_no_rows() {
    let Some(all) = rendered() else { return };
    let none = markup(&all, "no_fleet");
    assert!(none.contains("No fleet is running"), "{none}");
    assert!(!none.contains("score-row"), "no rows without a fleet:\n{none}");
    let fresh = markup(&all, "live_empty");
    assert!(fresh.contains("Nothing to count yet. Seats appear here"), "{fresh}");
    assert!(!fresh.contains("score-row"), "five rows of zeros are not an answer:\n{fresh}");
    assert!(markup(&all, "live_loading").contains("Reading the live run"));
}

/// **The comparison keeps its order, withholds a partial price and marks no row
/// best** (D-160, D-166): the first row has the worst ratio and still comes first.
#[test]
fn the_comparison_keeps_fixed_order_and_withholds_a_partial_price() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "compare");
    let at = |needle: &str| {
        html.find(needle).unwrap_or_else(|| panic!("the comparison lost `{needle}`:\n{html}"))
    };
    assert!(
        at("2 claude-code sonnet") < at("orch claude-code opus + claude-code opus")
            && at("claude-code opus + claude-code opus") < at("cursor auto"),
        "rows follow the order they were handed, not the ratio:\n{html}"
    );
    for needle in [
        "$41.20",
        "$20.60",
        "3 seats · 3 runs · 2 lineages",
        "Per accepted task",
        "5 runs · 3 lineages",
    ] {
        assert!(html.contains(needle), "the comparison no longer renders `{needle}`:\n{html}");
    }
    let cursor = html.split("cursor auto").nth(1).unwrap();
    assert!(
        cursor.matches("class=\"na\">unavailable").count() == 2 && !cursor.contains('$'),
        "a row with an unpriced seat shows no partial sum:\n{cursor}"
    );
    let lower = html.to_ascii_lowercase().replace("no score, no ranking", "");
    for word in ["rank", "best", "winner", "grade"] {
        assert!(!lower.contains(&format!(" {word}")), "the comparison says `{word}`:\n{html}");
    }
    assert!(markup(&all, "compare_empty").contains("Nothing to compare"));
    assert!(markup(&all, "compare_loading").contains("Reading archives"));
}

/// **A goal row is counted tasks and tokens in task windows, unavailable where a seat
/// has no per-call record, and what no window holds is said** (D-166).
#[test]
fn goal_rows_state_tokens_in_windows_and_the_unattributed_remainder() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "goals");
    for needle in [
        "#11 Hand-written config files load",
        "4 tasks · worker-1, worker-2",
        "1.2M in · 90k out",
        "400k in · 30k out",
        "No goal",
        "Not in any task",
        "orch 434 in · 103k out",
    ] {
        assert!(html.contains(needle), "the goal table no longer renders `{needle}`:\n{html}");
    }
    let second = html.split("#21 Errors name the file and line").nth(1).unwrap();
    let row = second.split("No goal").next().unwrap();
    assert_eq!(
        row.matches("class=\"na\">unavailable").count(),
        2,
        "tokens and the per-task figure are unavailable, not zero:\n{row}"
    );
}
