//! **Each attention word renders on the card, the pane head and the rail**
//! (WP-35, D-170..D-175; C63).
//!
//! Same shape as `pane_head_renders.rs`: `tests/attention_probe/render.tsx`
//! renders the real components with data only, this file bundles it with the
//! repo's esbuild, runs it under `node` and asserts on the markup. It skips
//! loudly without `esbuild` or `node`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMPONENT: &str = "ui/src/components/AttentionWord.tsx";
const PROBE: &str = "src-tauri/tests/attention_probe/render.tsx";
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
/// not measure.
///
/// **A missing probe or a missing component is a failure, never a skip** (D-081) — a
/// deleted head or a deleted probe, not an absent toolchain. Only a missing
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
            format!("SKIPPED: the attention render tier — {BUNDLER} is not installed."),
            "  Run `npm install`. Nothing below was measured: that the card,".into(),
            "  the pane head and the rail render each attention word.".into(),
            "  This machine is running a strictly weaker suite.".into(),
        ]);
        return None;
    }

    let bundle = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("attention_probe-{:?}.cjs", std::thread::current().id()));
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
                format!("SKIPPED: the attention render tier — could not run {BUNDLER}: {e}."),
                "  Nothing about the attention markup was measured.".into(),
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
                format!("SKIPPED: the attention render tier — no `{RUNTIME}` on PATH ({e})."),
                "  Nothing about the attention markup was measured.".into(),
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

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn the_head_states_each_attention_word_in_the_status_slot() {
    let Some(all) = rendered() else { return };
    for (key, word, tone) in [
        ("head_working", ">working<", "pane__status--green"),
        ("head_quiet", ">quiet<", "pane__status--muted"),
        ("head_rate_limited", ">rate-limited<", "pane__status--coral"),
        ("head_errored", ">errored<", "pane__status--red"),
        ("head_exited", ">exited<", "pane__status--red"),
    ] {
        let head = markup(&all, key);
        assert!(head.contains(word), "{key} lost its word:\n{head}");
        assert!(head.contains(tone), "{key} lost its tone {tone}:\n{head}");
        assert_eq!(count(&head, "pane__status "), 1, "{key} renders two status words:\n{head}");
    }
    let quiet = markup(&all, "head_quiet");
    assert!(quiet.contains("4 m"), "the quiet head no longer says for how long:\n{quiet}");
    let working = markup(&all, "head_working");
    assert!(!working.contains("attention__for"), "working carries a duration:\n{working}");
}

#[test]
fn a_pane_with_no_signal_keeps_todays_status_word() {
    let Some(all) = rendered() else { return };
    let live = markup(&all, "head_none_live");
    assert!(live.contains(">live<"), "no signal no longer reads `live`:\n{live}");
    let idle = markup(&all, "head_none_idle");
    assert!(idle.contains(">standby<"), "no signal no longer reads `standby`:\n{idle}");
    for head in [&live, &idle] {
        for word in ["working", "quiet", "rate-limited", "errored", "exited", "idle"] {
            assert!(!head.contains(word), "a pane with no signal renders `{word}`:\n{head}");
        }
    }
}

#[test]
fn the_cards_carry_each_word_and_its_detail() {
    let Some(all) = rendered() else { return };
    let cards = markup(&all, "cards_all");
    for word in [">working<", ">rate-limited<", ">errored<"] {
        assert!(cards.contains(word), "the cards lost {word}:\n{cards}");
    }
    assert_eq!(count(&cards, ">quiet<"), 2, "orch and worker-2 are quiet:\n{cards}");
    assert!(cards.contains("2 m") && cards.contains("4 m"), "quiet lost its duration:\n{cards}");
    assert!(
        cards.contains("<code>authentication_failed</code>")
            && cards.contains("OAuth token revoked · Please run /login"),
        "the errored card lost the transcript's own words:\n{cards}"
    );
    assert!(cards.contains("paint and exit only"), "orch's card no longer says what it reads");
    assert!(cards.contains("cause not known"), "a quiet worker claims a cause");
    assert_eq!(
        count(&cards, "mc-card--attention"),
        2,
        "only rate-limited and errored take the coral border:\n{cards}"
    );
}

#[test]
fn an_exited_card_says_so_and_orch_stays_paint_and_exit_only() {
    let Some(all) = rendered() else { return };
    let exited = markup(&all, "cards_exited");
    assert!(exited.contains(">exited<"), "the exited card lost its word:\n{exited}");
    assert!(
        exited.contains("the process ended on its own · exit code not captured"),
        "the exited card lost its detail:\n{exited}"
    );
    for key in ["card_orch_working", "card_orch_exited", "card_orch_errored"] {
        let card = markup(&all, key);
        assert!(card.contains("paint and exit only"), "{key} lost its detail:\n{card}");
        assert!(!card.contains("transcript ·"), "{key} shows a transcript detail:\n{card}");
    }
}

#[test]
fn cards_with_no_signal_read_as_before_and_a_failed_read_says_so() {
    let Some(all) = rendered() else { return };
    let none = markup(&all, "cards_none");
    assert_eq!(count(&none, ">live<"), 5, "no signal no longer reads `live`:\n{none}");
    assert!(!none.contains("attention-banner") && !none.contains("mc-card__detail"));
    let failed = markup(&all, "cards_failed");
    assert!(failed.contains("attention read failed"), "a failed read is silent:\n{failed}");
    assert_eq!(count(&failed, ">live<"), 5, "a failed read replaces today's words:\n{failed}");
}

#[test]
fn the_rail_counts_only_what_needs_you() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_all");
    assert!(
        rail.contains("nav__count nav__count--attention\">2<"),
        "Terminals lost its count of rate-limited and errored:\n{rail}"
    );
    assert!(
        rail.contains("2 panes need you: worker-3 rate-limited, worker-4 errored"),
        "the count has no hover naming the panes:\n{rail}"
    );
    let with_exit = markup(&all, "rail_exited");
    assert!(
        with_exit.contains("nav__count--attention\">3<"),
        "exited is not counted:\n{with_exit}"
    );
    let quiet = markup(&all, "rail_quiet_only");
    assert!(
        !quiet.contains("nav__count") && !quiet.contains("nav__dot"),
        "working and quiet raised a count:\n{quiet}"
    );
    let collapsed = markup(&all, "rail_collapsed");
    assert!(collapsed.contains("nav__dot nav__dot--attention"), "no dot fallback:\n{collapsed}");
}

#[test]
fn the_probe_supplies_data_and_never_the_markup() {
    let probe = std::fs::read_to_string(repo_root().join(PROBE)).expect("probe reads");
    for phrase in ["pane__status", "mc-card__", "nav__count", "attention__for", "<span", "<small"] {
        assert!(
            !probe.contains(phrase),
            "{PROBE} spells `{phrase}`, which a component must produce"
        );
    }
}
