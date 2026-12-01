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
        .replace("<!-- -->", "")
}

fn rows(html: &str) -> Vec<String> {
    html.replace("class=\"ig-br\"", "class=\"ig-br \"")
        .split("class=\"ig-br ")
        .skip(1)
        .map(str::to_string)
        .collect()
}

fn row_of(html: &str, title: &str) -> String {
    let want = format!("<b>{title}</b>");
    rows(html)
        .into_iter()
        .find(|r| r.contains(&want))
        .unwrap_or_else(|| panic!("no row titled {title}:\n{html}"))
}

fn at(html: &str, needle: &str) -> usize {
    html.find(needle).unwrap_or_else(|| panic!("no {needle}:\n{html}"))
}

/// Incoming lists one row per worker branch with one state each, and the old
/// seven-column table, refs block and read-only sentence are gone.
#[test]
fn the_populated_view_answers_at_a_glance() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "populated");
    assert_eq!(rows(&html).len(), 4, "{html}");
    assert!(html.contains("<b>Incoming</b><span>4 worker branches</span>"), "{html}");
    for gone in ["ig-head", "ig-refs", "Read-only", "Session", "vs integration", "Landing"] {
        assert!(!html.contains(gone), "{gone} belongs to the removed table:\n{html}");
    }

    let w3 = row_of(&html, "worker-3 \u{b7} #16");
    assert!(
        w3.contains("<span class=\"pill pill--bad\">conflict</span>")
            && w3.contains("rowedge--hot"),
        "{w3}"
    );
    assert!(
        w3.contains(
            "conflicts with integration in <span class=\"mono\">src/parser/comments.rs</span> and 1 more \u{b7} not met"
        ),
        "{w3}"
    );
    assert!(w3.contains("3 ahead") && w3.contains("exit 0 @ 88b20c4"), "{w3}");

    let w2 = row_of(&html, "worker-2 \u{b7} #14");
    assert!(
        w2.contains("<span class=\"pill pill--wait\">waiting on review</span>")
            && w2.contains("rowedge--warm")
            && w2.contains("no verdict yet \u{b7} clean against integration"),
        "{w2}"
    );

    let w1 = row_of(&html, "worker-1 \u{b7} #15");
    assert!(
        w1.contains(">merged<") && w1.contains("met by orch") && w1.contains("0 ahead"),
        "{w1}"
    );
    assert!(
        w1.contains("exit 0 @ c3a91b2") && !w1.contains("ig-flag"),
        "a reviewed merge is not flagged: {w1}"
    );

    let w4 = row_of(&html, "worker-4 \u{b7} #17");
    assert!(w4.contains("<span class=\"ig-flag\">merged, no verdict</span>"), "{w4}");

    assert_eq!(html.matches("<button").count(), 1, "only the conflict row opens: {html}");
    assert!(
        html.contains("<b class=\"mono\">main</b>") || html.contains("merges into main cleanly"),
        "{html}"
    );
    assert!(!html.contains("Merge"), "there is no merge control:\n{html}");
}

/// Every state shows its pill, its row edge and its detail line.
#[test]
fn each_state_has_its_pill_and_detail_line() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "states");
    assert_eq!(rows(&html).len(), 7, "{html}");
    let cases = [
        (
            "worker-1 \u{b7} #21",
            "pill pill--bad\">conflict<",
            "conflicts with integration in <span class=\"mono\">src/parser.rs</span> and 1 more \u{b7} not met by worker-4",
        ),
        (
            "worker-2 \u{b7} #22",
            "pill pill--bad\">receipt stale<",
            "branch is at <span class=\"mono\">2b2b2b2</span>, after the receipt \u{b7} met by worker-4",
        ),
        (
            "worker-5 \u{b7} #25",
            "pill pill--wait\">waiting on review<",
            "no verdict from worker-4 yet \u{b7} clean against integration",
        ),
        (
            "worker-7 \u{b7} #27",
            "pill pill--wait\">waiting on review<",
            "verdict by worker-4 predates the receipt \u{b7} clean against integration",
        ),
        (
            "worker-6 \u{b7} #26",
            "pill pill--ok\">ready<",
            "met by worker-4 \u{b7} clean against integration",
        ),
        (
            "worker-3 \u{b7} #23",
            "pill pill--ok ig-pill--muted\">merged<",
            "in <span class=\"mono\">fleet/integration</span> at <span class=\"mono\">3333333</span> \u{b7} met by worker-4",
        ),
        ("worker-4 \u{b7} #24", "pill ig-pill--quiet\">nothing to land<", "0 ahead of integration"),
    ];
    for (title, pill, line) in cases {
        let r = row_of(&html, title);
        assert!(r.contains(pill), "{title} pill {pill}: {r}");
        assert!(
            r.contains(&format!("<span class=\"ig-br__sub\">{line}")),
            "{title} line {line}: {r}"
        );
    }
    assert!(row_of(&html, "worker-1 \u{b7} #21").contains("rowedge--hot"));
    assert!(row_of(&html, "worker-2 \u{b7} #22").contains("rowedge--hot"));
    assert!(row_of(&html, "worker-5 \u{b7} #25").contains("rowedge--warm"));
    for quiet in ["worker-6 \u{b7} #26", "worker-3 \u{b7} #23", "worker-4 \u{b7} #24"] {
        assert!(!row_of(&html, quiet).contains("rowedge"), "{quiet} has no edge");
    }
}

/// Conflict and receipt stale first, then waiting on review, ready, merged, nothing to
/// land; seat order breaks ties.
#[test]
fn incoming_rows_sort_by_state_then_seat() {
    let Some(all) = rendered() else { return };
    let html = markup(&all, "states");
    let order =
        [1, 2, 5, 7, 6, 3, 4].map(|w| at(&html, &format!("<b>worker-{w} \u{b7} #2{w}</b>")));
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}\n{html}");
}

/// The state is one pure function of the facts, first match wins.
#[test]
fn the_state_follows_its_precedence() {
    let Some(all) = rendered() else { return };
    let words = all.get("stateWords").expect("stateWords");
    let word = |k: &str| words.get(k).and_then(|v| v.as_str()).unwrap_or_else(|| panic!("no {k}"));
    for (case, expect) in [
        ("conflict", "conflict"),
        ("conflictBeatsStale", "conflict"),
        ("stale", "receipt stale"),
        ("staleBeatsMerged", "receipt stale"),
        ("merged", "merged"),
        ("mergedBeatsNothing", "merged"),
        ("nothing", "nothing to land"),
        ("nothingBeatsWaiting", "nothing to land"),
        ("nothingWithoutIntegration", "nothing to land"),
        ("waitingNoVerdict", "waiting on review"),
        ("waitingNotMet", "waiting on review"),
        ("waitingOlderVerdict", "waiting on review"),
        ("waitingUnpredicted", "waiting on review"),
        ("ready", "ready"),
    ] {
        assert_eq!(word(case), expect, "{case}");
    }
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
        html.contains("no integration branch yet") && html.contains("with its first merge"),
        "{html}"
    );
    assert!(
        !html.contains("predicted") && !html.contains(">merged<"),
        "nothing is guessed: {html}"
    );
    let empty = markup(&all, "noBranches");
    assert!(
        empty.contains("<strong>no worker branches</strong>")
            && empty.contains("no seat has committed since this run started")
            && empty.contains("<span>0 worker branches</span>")
            && !empty.contains("ig-br"),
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
    let gone = row_of(&html, "worker-3 \u{b7} #16");
    assert!(gone.contains("nothing to land") && gone.contains("branch not found"), "{gone}");
    assert!(!html.contains(">in integration<") || html.contains("trunk unknown"), "{html}");
}

/// A failed read shows the error and no rows; a non-git target gets the
/// shared-checkout notice; no fleet is a plain line.
#[test]
fn error_shared_checkout_and_no_fleet_replace_the_table() {
    let Some(all) = rendered() else { return };
    let err = markup(&all, "error");
    assert!(err.contains("Could not read") && err.contains("git exited with status 128"), "{err}");
    assert!(err.contains("retrying every 10 s") && !err.contains("ig-br"), "{err}");
    let shared = markup(&all, "shared");
    assert!(
        shared.contains("Review has no meaning here") && shared.contains("/work/repo"),
        "{shared}"
    );
    assert!(!shared.contains("ig-br"), "{shared}");
    let idle = markup(&all, "idle");
    assert!(idle.contains("No fleet running") && !idle.contains("ig-br"), "{idle}");
}

fn card(html: &str) -> String {
    let rest = html.split("class=\"ig-card ").nth(1).unwrap_or_else(|| panic!("no card:\n{html}"));
    rest.split("class=\"ig-sec\"").next().unwrap().to_string()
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
