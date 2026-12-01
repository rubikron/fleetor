//! The Integration view, rendered from the real component under node (WP-36).
//! The harness is `task_view_renders.rs`'s; it skips loudly rather than fails
//! when the JS toolchain is absent (developing.md §3, C63).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const COMPONENT: &str = "ui/src/components/IntegrationView.tsx";
const PROBE: &str = "src-tauri/tests/integration_probe/render.tsx";
const BUNDLER: &str = "node_modules/.bin/esbuild";
const RUNTIME: &str = "node";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("src-tauri has a parent").to_path_buf()
}

fn announce(lines: &[String]) {
    let banner = lines.iter().map(|l| format!("| {l}")).collect::<Vec<_>>().join("\n");
    let stderr = std::io::stderr();
    let mut stderr = stderr.lock();
    let _ = stderr.write_all(format!("\n{banner}\n").as_bytes());
    let _ = stderr.flush();
}

fn rendered() -> Option<serde_json::Value> {
    let root = repo_root();
    for required in [PROBE, COMPONENT] {
        assert!(
            root.join(required).is_file(),
            "{required} is part of this test; it is a deleted component or probe, not an absent \
             toolchain (C63). Restore it; do not delete this test."
        );
    }
    let bundler = root.join(BUNDLER);
    if !bundler.is_file() {
        announce(&[
            format!("SKIPPED: the Integration view render tier: {BUNDLER} is not installed."),
            "  Run `npm install`. Nothing about the view's markup was measured.".into(),
        ]);
        return None;
    }
    let bundle = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("integration_probe-{:?}.cjs", std::thread::current().id()));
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
            announce(&[format!(
                "SKIPPED: the Integration view render tier: could not run {BUNDLER}: {e}."
            )]);
            return None;
        }
    };
    assert!(
        built.status.success(),
        "bundling {PROBE} failed; it imports the real {COMPONENT}:\n{}\n{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = match Command::new(RUNTIME).arg(&bundle).current_dir(&root).output() {
        Ok(out) => out,
        Err(e) => {
            announce(&[format!(
                "SKIPPED: the Integration view render tier: no `{RUNTIME}` on PATH ({e})."
            )]);
            return None;
        }
    };
    assert!(
        ran.status.success(),
        "{PROBE} did not render; this is the component throwing:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let out = String::from_utf8_lossy(&ran.stdout).to_string();
    Some(
        serde_json::from_str(&out)
            .unwrap_or_else(|e| panic!("{PROBE} must print JSON: {e}\n{out}")),
    )
}

fn markup(all: &serde_json::Value, key: &str) -> String {
    all.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| panic!("{PROBE} printed no `{key}`"))
        .to_string()
}

fn rows(html: &str) -> Vec<String> {
    html.split("<div class=\"ig-row")
        .skip(1)
        .chain(html.split("<button type=\"button\" class=\"ig-row").skip(1))
        .map(str::to_string)
        .collect()
}

fn row_of(html: &str, seat: &str) -> String {
    html.split("class=\"ig-row")
        .skip(1)
        .find(|r| r.contains(seat))
        .unwrap_or_else(|| panic!("no row for {seat}:\n{html}"))
        .split("class=\"ig-row")
        .next()
        .unwrap()
        .to_string()
}

/// One row per worker branch with counts, task, receipt, verdict and landing;
/// coral marks only a predicted conflict and the merged gaps.
#[test]
fn the_populated_view_answers_at_a_glance() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    assert_eq!(rows(&html).len(), 4, "{html}");

    let w1 = row_of(&html, "worker-1 \u{b7} claude \u{b7} opus");
    assert!(w1.contains("fleet/parser/s1/worker-1") && w1.contains("#15"), "{w1}");
    assert!(w1.contains("+4 \u{2212}0") && w1.contains("+0 \u{2212}0"), "{w1}");
    assert!(
        w1.contains("c3a91b2") && w1.contains("at the tip") && w1.contains("<b>met</b>"),
        "{w1}"
    );
    assert!(
        w1.contains(">merged<") && !w1.contains("ig-flag"),
        "a reviewed merge is not flagged: {w1}"
    );

    let w2 = row_of(&html, "worker-2");
    assert!(w2.contains("predicted clean") && w2.contains("no verdict"), "{w2}");

    let w3 = row_of(&html, "worker-3");
    assert!(w3.contains("predicted conflict") && w3.contains("2 files"), "{w3}");
    assert!(
        w3.contains("moved since: tip is <span class=\"mono\">1d6e9a0</span>")
            && w3.contains(">not met<"),
        "{w3}"
    );

    let w4 = row_of(&html, "worker-4");
    assert!(w4.contains("<span class=\"ig-flag\">merged, no verdict</span>"), "{w4}");

    assert!(
        html.contains("Read-only. This view reads your repository and writes nothing to it."),
        "{html}"
    );
    assert!(
        html.contains("<b class=\"mono\">main</b> @ <span class=\"mono\">4d1e07a</span>")
            && html.contains("fleet/integration</b> @ <span class=\"mono\">9ac2f10</span>"),
        "{html}"
    );
    assert!(
        !html.contains("<button type=\"button\" class=\"ig-row\""),
        "no row is a button without detail"
    );
    assert!(!html.contains("Merge"), "there is no merge control:\n{html}");
}

/// A merge with no receipt says so, and takes precedence over no verdict.
#[test]
fn a_merge_before_any_receipt_is_flagged_as_such() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "noReceiptMerged");
    assert!(html.contains("merged, no receipt") && !html.contains("merged, no verdict"), "{html}");
    assert!(html.contains("no receipt"), "{html}");
}

/// A row with a prediction opens its paths and says the repository was untouched.
#[test]
fn a_conflict_row_opens_to_its_paths() {
    let Some(all) = rendered() else { return };
    let closed = markup(&all, "populated");
    assert!(!closed.contains("ig-detail"), "detail only after a selection:\n{closed}");
    let html = markup(&all, "opened");
    let detail = html.split("class=\"ig-detail\"").nth(1).expect("an open detail");
    assert!(
        detail.contains(
            "Would conflict with <span class=\"mono\">fleet/integration</span> @ <span class=\"mono\">9ac2f10</span>"
        ),
        "{detail}"
    );
    assert!(
        detail.contains("src/parser/comments.rs") && detail.contains("tests/parser_comments.rs"),
        "{detail}"
    );
    assert!(
        detail.contains("Receipt <span class=\"mono\">88b20c4</span> is no longer the tip"),
        "{detail}"
    );
    assert!(
        detail.contains("Your repository, branches and worktrees were not touched."),
        "{detail}"
    );
}

/// Integration cells stay blank until the branch exists, and the two empties differ.
#[test]
fn an_absent_integration_branch_blanks_its_cells_and_a_missing_run_has_no_table() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "noIntegration");
    assert!(
        html.contains(
            "fleet/integration does not exist yet. Orch creates it with its first merge."
        ),
        "{html}"
    );
    assert!(
        !html.contains("predicted") && !html.contains(">merged<"),
        "nothing is guessed: {html}"
    );
    let empty = markup(&all, "noBranches");
    assert!(
        empty.contains("No worker branches in this run yet.") && !empty.contains("ig-head"),
        "{empty}"
    );
}

/// Skeletons while loading; a pending cell in words while predictions run.
#[test]
fn loading_and_pending_say_so() {
    let Some(all) = rendered() else { return };
    let loading = markup(&all, "loading");
    assert!(loading.contains("reading\u{2026}") && loading.contains("ig-sk"), "{loading}");
    assert!(!loading.contains("+3"), "no numbers before the first read: {loading}");
    let pending = markup(&all, "pending");
    assert!(
        pending.contains("predicting conflicts\u{2026}") && pending.contains("checking\u{2026}"),
        "{pending}"
    );
}

/// A fact that cannot be read is blank or "not measured", never guessed.
#[test]
fn an_unreadable_fact_is_blank_or_not_measured() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "detached");
    assert!(html.contains("trunk unknown") && html.contains("ig-card--plain"), "{html}");
    assert!(html.contains("not measured") && html.contains("git merge-tree failed"), "{html}");
    let gone = row_of(&html, "worker-3");
    assert!(gone.contains("branch not found") && gone.contains("branch gone"), "{gone}");
    assert!(!html.contains(">in integration<") || html.contains("trunk unknown"), "{html}");
}

/// A failed read shows the error and no rows; a non-git target gets the
/// shared-checkout notice; no fleet is a plain line.
#[test]
fn error_shared_checkout_and_no_fleet_replace_the_table() {
    let Some(all) = rendered() else { return };
    let err = markup(&all, "error");
    assert!(err.contains("Could not read") && err.contains("git exited with status 128"), "{err}");
    assert!(err.contains("retrying every 10 s") && !err.contains("ig-head"), "{err}");
    let shared = markup(&all, "shared");
    assert!(
        shared.contains("Review has no meaning here") && shared.contains("/work/repo"),
        "{shared}"
    );
    assert!(!shared.contains("ig-head"), "{shared}");
    let idle = markup(&all, "idle");
    assert!(idle.contains("No fleet running") && !idle.contains("ig-head"), "{idle}");
}

fn card(html: &str) -> String {
    let rest = html.split("class=\"ig-card ").nth(1).unwrap_or_else(|| panic!("no card:\n{html}"));
    rest.split("<div class=\"ig-refs\">").next().unwrap().to_string()
}

/// A clean merge is green and counts commits; carried tasks name who met them,
/// and a merge with no verdict is the one coral phrase.
#[test]
fn the_readiness_card_says_the_branch_merges_cleanly() {
    let Some(all) = rendered() else { return };
    let c = card(&markup(&all, "populated"));
    assert!(c.starts_with("ig-card--ok"), "{c}");
    assert!(
        c.contains("merges into main cleanly")
            && c.contains("<span class=\"mono\">fleet/integration</span>")
            && c.contains("7 commits ahead of main"),
        "{c}"
    );
    assert!(
        c.contains("<b class=\"mono\">#15</b> Errors name the file and line")
            && c.contains(" \u{b7} <span>met by orch</span>"),
        "a met verdict is not coral: {c}"
    );
    assert!(
        c.contains("<b class=\"mono\">#17</b> Duplicate keys are reported")
            && c.contains("<span class=\"ig-bad\">no verdict</span>"),
        "merged with no verdict is coral: {c}"
    );
    assert!(!c.contains("conflicts with"), "{c}");
}

/// A predicted conflict turns the card coral and names the file.
#[test]
fn the_readiness_card_names_the_conflicting_file() {
    let Some(all) = rendered() else { return };
    let c = card(&markup(&all, "readyConflict"));
    assert!(c.starts_with("ig-card--bad"), "{c}");
    assert!(
        c.contains("conflicts with main in <span class=\"mono\">src/parser.rs</span> and 1 more"),
        "{c}"
    );
    assert!(c.contains("7 commits ahead of main") && !c.contains("cleanly"), "{c}");
    assert!(card(&markup(&all, "readyChecking")).contains("checking\u{2026}"));
}

/// No integration branch, a detached HEAD and nothing ahead each get a plain line.
#[test]
fn the_readiness_card_has_a_plain_line_for_each_state_without_a_merge() {
    let Some(all) = rendered() else { return };
    let none = card(&markup(&all, "noIntegrationCard"));
    assert!(
        none.starts_with("ig-card--plain") && none.contains("no integration branch yet"),
        "{none}"
    );
    assert!(!none.contains("cleanly") && !none.contains("conflicts"), "{none}");
    let detached = card(&markup(&all, "detachedCard"));
    assert!(
        detached.contains("trunk unknown")
            && detached.contains("HEAD is detached in <span class=\"mono\">/work/repo</span>"),
        "{detached}"
    );
    let level = card(&markup(&all, "nothingAhead"));
    assert!(level.contains("nothing ahead of main") && !level.contains("cleanly"), "{level}");
}
