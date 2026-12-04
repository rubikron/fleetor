//! The start gate's setup hint renders as decided (WP-38 ticket 05; D-204, D-205).
//!
//! Bundles `tests/gate_hint_probe/render.tsx`, which mounts the real `SeatRow` with
//! synthetic setups, the same shape as `gate_seat_row_renders.rs`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMPONENT: &str = "ui/src/components/SetupHintLine.tsx";
const PROBE: &str = "src-tauri/tests/gate_hint_probe/render.tsx";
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

/// What the probe printed, or `None` with a banner explaining what this machine
/// did not measure.
///
/// **A missing probe or a missing component is a failure, never a skip** — a
/// deleted render or a deleted picker, not an absent toolchain. Only a missing
/// `esbuild`/`node` skips.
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
            format!("SKIPPED: the seat-row render tier — {BUNDLER} is not installed."),
            "  Run `npm install`. Nothing below was measured: that the harness".into(),
            "  picker and the model field actually render, uncrushed and".into(),
            "  uncut (WP-26 redesign).".into(),
            "  This machine is running a strictly weaker suite.".into(),
        ]);
        return None;
    }

    let bundle = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("gate_hint_probe-{:?}.cjs", std::thread::current().id()));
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
                format!("SKIPPED: the seat-row render tier — could not run {BUNDLER}: {e}."),
                "  Nothing about SeatRow's markup was measured.".into(),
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
                format!("SKIPPED: the seat-row render tier — no `{RUNTIME}` on PATH ({e})."),
                "  SeatRow was not rendered, so nothing about it was measured.".into(),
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

/// n >= 5: confirmed with its interval, a price only when the cost is a price, runs, link.
#[test]
fn enough_data_reads_confirmed_interval_price_runs_and_a_link() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "enough");
    let m = text(&html);
    assert!(m.contains("confirmed · ~$0.31 per accepted task · 4 runs › Scoreboard"), "{m}");
    assert!(!m.contains("(45"), "the interval moved into the block: {m}");
    assert!(m.contains("7 of 9") && m.contains("45–94%"), "{m}");
    assert!(
        html.contains("sb-track") && html.contains("--lo:45") && html.contains("class=\"dot\""),
        "{html}"
    );
    assert!(html.contains("sb-wh--conf") && html.contains("seat-row__hint-link"), "{html}");
}

#[test]
fn a_cost_that_is_not_a_price_is_dropped_never_worded_on_the_gate() {
    let Some(all) = rendered() else { return };
    for key in ["tokens_only", "not_comparable", "not_available"] {
        let m = text(&markup(&all, key));
        assert!(m.contains("confirmed · ") && m.contains(" runs › Scoreboard"), "{key}: {m}");
        assert!(markup(&all, key).contains("sb-track"), "{key} lost its track");
        for word in ["tokens only", "not comparable", "not available", "per accepted"] {
            assert!(!m.contains(word), "{key} printed `{word}`: {m}");
        }
    }
}

#[test]
fn under_five_it_says_tasks_so_far_with_a_link() {
    let Some(all) = rendered() else { return };
    let m = text(&markup(&all, "few"));
    assert!(m.contains("3 tasks so far › Scoreboard"), "{m}");
    assert!(!m.contains("confirmed"), "{m}");
    let html = markup(&all, "few");
    assert!(html.contains("sb-pips") && !html.contains("sb-track"), "{html}");
    assert_eq!(html.matches("<i class=").count(), 3, "{html}");
    assert_eq!(html.matches("<i class=\"f\"").count(), 2, "filled for confirmed: {html}");
}

#[test]
fn no_row_says_no_history_and_has_no_link() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "none");
    assert!(text(&html).contains("no history for this setup"), "{html}");
    assert!(!html.contains("seat-row__hint-link"), "{html}");
}

#[test]
fn the_orchestrator_reads_goals() {
    let Some(all) = rendered() else { return };
    let few = text(&markup(&all, "orch_few"));
    assert!(few.contains("3 goals so far › Scoreboard"), "{few}");
    let enough = text(&markup(&all, "orch_enough"));
    assert!(
        enough.contains("4 of 6") && enough.contains("goals met · 2 runs › Scoreboard"),
        "{enough}"
    );
    assert!(markup(&all, "orch_enough").contains("sb-track"));
    assert!(markup(&all, "orch_few").contains("sb-pips"));
    assert!(!enough.contains('$'), "{enough}");
}

#[test]
fn a_seat_that_will_record_no_model_gets_no_line_and_a_loading_gate_none() {
    let Some(all) = rendered() else { return };
    for key in ["sentinel", "not_loaded"] {
        assert!(!markup(&all, key).contains("seat-row__hint"), "{key} showed a hint");
    }
}

#[test]
fn changing_the_model_changes_the_hint_from_the_same_data() {
    let Some(all) = rendered() else { return };
    let a = text(&markup(&all, "enough"));
    let b = text(&markup(&all, "same_data_other_model"));
    assert!(a.contains("7 of 9") && a.contains("confirmed"), "{a}");
    assert!(b.contains("3 of 5") && b.contains("confirmed"), "{b}");
    assert_ne!(a, b);
    let c = text(&markup(&all, "same_data_other_harness"));
    assert!(c.contains("no history for this setup"), "{c}");
}

#[test]
fn the_scoreboard_focus_shows_one_setup_and_a_removable_chip() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "focused_scoreboard");
    assert!(html.contains("sb-chip--focus"), "{html}");
    assert!(text(&html).contains("setup: worker · claude · claude-sonnet-4-6 ×"), "{html}");
    assert_eq!(html.matches("class=\"sb-row ").count(), 2, "head plus one row: {html}");
    assert!(!html.contains("no clear difference"), "{html}");
    let open = markup(&all, "unfocused_scoreboard");
    assert!(!open.contains("sb-chip--focus"), "{open}");
}

/// The record is read once, when the gate mounts: one effect with no dependencies, and
/// no seat or gate file reads it again.
#[test]
fn the_gate_reads_the_setups_once_and_never_per_seat() {
    let root = repo_root();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).expect(p);
    let hook = read("ui/src/fleet/useScoreboard.ts");
    let gate_hook = &hook[hook.find("export function useGateSetups").expect("useGateSetups")..];
    assert_eq!(gate_hook.matches("scoreboardSetups(").count(), 1);
    assert!(gate_hook.contains("}, []);"), "the read must not depend on any seat");
    for file in ["ui/src/components/Homepage.tsx", "ui/src/components/StartGate.tsx"] {
        assert!(!read(file).contains("scoreboardSetups"), "{file} reads the record itself");
    }
    assert!(read("ui/src/components/Homepage.tsx").contains("role=\"orch\""));
}

/// The hint's markup, as the words an operator reads.
fn text(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
