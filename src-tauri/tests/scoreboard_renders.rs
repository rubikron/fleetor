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

/// **Nothing is ranked or graded** (D-092, D-160): no rendering says rank, best, winner
/// or grade.
#[test]
fn nothing_is_ranked_or_graded() {
    let Some(all) = rendered() else { return };
    for key in ["populated", "apart", "early", "empty"] {
        let lower = markup(&all, key).to_ascii_lowercase();
        for word in ["rank", "best", "winner", "grade"] {
            assert!(!lower.contains(word), "the Scoreboard ({key}) says `{word}`:\n{lower}");
        }
    }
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
