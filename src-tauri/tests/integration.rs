//! The Integration view's reads, against scratch repositories (WP-36, D-180..D-183).

use std::path::{Path, PathBuf};
use std::process::Command;

use fleetor_shell::integration::{
    snapshot, stage_facts, BranchRow, IntegrationSnapshot, Prediction, Query, ReceiptRef,
};

const INT: &str = "fleet/integration";

struct Repo {
    root: PathBuf,
    repo: PathBuf,
}

impl Repo {
    fn new(tag: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("fleetor-integration-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let repo = root.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let this = Self { root, repo };
        this.git(&["init", "-q", "-b", "main"]);
        std::fs::write(this.repo.join("shared.txt"), "base\n").unwrap();
        std::fs::write(this.repo.join("other.txt"), "base\n").unwrap();
        this.git(&["add", "."]);
        this.git(&["commit", "-qm", "base"]);
        this
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.repo)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit_on(&self, branch: &str, from: &str, file: &str, text: &str) -> String {
        if self.git(&["branch", "--list", branch]).is_empty() {
            self.git(&["branch", branch, from]);
        }
        let tree = self.root.join(format!("wt-{}", branch.replace('/', "-")));
        if !tree.exists() {
            self.git(&["worktree", "add", "-q", tree.to_str().unwrap(), branch]);
        }
        std::fs::write(tree.join(file), text).unwrap();
        let run = |args: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(&tree)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .output()
                .unwrap()
        };
        run(&["add", "."]);
        run(&["commit", "-qm", text]);
        self.git(&["rev-parse", branch])
    }

    fn query<'a>(&'a self, receipts: &'a [ReceiptRef], predict: bool) -> Query<'a> {
        Query {
            target: &self.repo,
            scratch: Box::leak(Box::new(self.root.join("scratch"))),
            integration_branch: INT,
            seats: (1..=4).map(|n| (n, format!("fleet/w{n}"))).collect(),
            receipts,
            predict,
        }
    }

    fn snap(&self, predict: bool) -> IntegrationSnapshot {
        snapshot(&self.query(&[], predict))
    }

    fn objects(&self) -> usize {
        fn count(dir: &Path) -> usize {
            std::fs::read_dir(dir)
                .map(|d| {
                    d.flatten().map(|e| if e.path().is_dir() { count(&e.path()) } else { 1 }).sum()
                })
                .unwrap_or(0)
        }
        count(&self.repo.join(".git/objects"))
    }

    fn state(&self) -> (String, String, String, usize) {
        (
            self.git(&["rev-parse", "HEAD"]),
            self.git(&["for-each-ref"]),
            self.git(&["status", "--porcelain"]),
            self.objects(),
        )
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn row(s: &IntegrationSnapshot, slot: fleetor_core::pane::Slot) -> &BranchRow {
    s.rows.iter().find(|r| r.slot == slot).unwrap_or_else(|| panic!("no row for worker-{slot}"))
}

#[test]
fn counts_each_branch_against_trunk_and_the_integration_branch() {
    let r = Repo::new("counts");
    r.commit_on("fleet/w1", "main", "a.txt", "1");
    r.commit_on("fleet/w1", "main", "b.txt", "2");
    r.commit_on("fleet/w2", "main", "c.txt", "3");
    let before = r.snap(false);
    assert_eq!(before.trunk.as_ref().unwrap().name, "main");
    assert!(before.integration.is_none(), "no integration branch yet");
    assert_eq!(row(&before, 1).vs_trunk.as_ref().map(|c| (c.ahead, c.behind)), Some((2, 0)));
    assert!(row(&before, 1).vs_integration.is_none());
    assert!(before.rows.iter().all(|r| r.slot <= 2), "a branch that does not exist has no row");

    r.git(&["branch", INT, "main"]);
    r.commit_on("fleet/w3", "main", "d.txt", "4");
    r.commit_on(INT, "main", "e.txt", "5");
    let s = r.snap(false);
    assert_eq!(row(&s, 2).vs_integration.as_ref().map(|c| (c.ahead, c.behind)), Some((1, 1)));
    assert_eq!(row(&s, 2).in_integration, Some(false));
}

#[test]
fn trunk_is_the_targets_checked_out_branch_and_unknown_when_detached() {
    let r = Repo::new("trunk");
    r.git(&["checkout", "-q", "-b", "develop"]);
    r.commit_on("fleet/w1", "develop", "a.txt", "1");
    let s = r.snap(false);
    assert_eq!(s.trunk.as_ref().unwrap().name, "develop");
    assert!(row(&s, 1).vs_trunk.is_some());

    r.git(&["checkout", "-q", "--detach"]);
    let s = r.snap(false);
    assert!(s.detached && s.trunk.is_none());
    assert!(row(&s, 1).vs_trunk.is_none(), "no trunk, no count");
}

#[test]
fn a_directory_that_is_not_a_repository_has_no_git() {
    let dir =
        std::env::temp_dir().join(format!("fleetor-integration-nogit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let q = Query {
        target: &dir,
        scratch: &dir,
        integration_branch: INT,
        seats: vec![(1, "fleet/w1".into())],
        receipts: &[],
        predict: true,
    };
    let s = snapshot(&q);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!s.git && s.rows.is_empty());
}

#[test]
fn predicts_a_conflict_and_a_clean_merge_without_touching_the_repository() {
    let r = Repo::new("predict");
    r.git(&["branch", INT, "main"]);
    r.commit_on(INT, "main", "shared.txt", "integration\n");
    r.commit_on("fleet/w1", "main", "shared.txt", "worker\n");
    r.commit_on("fleet/w2", "main", "other.txt", "worker\n");
    let before = r.state();

    let s = r.snap(true);
    assert_eq!(
        row(&s, 1).prediction,
        Some(Prediction::Conflict { paths: vec!["shared.txt".into()] })
    );
    assert_eq!(row(&s, 2).prediction, Some(Prediction::Clean));
    assert_eq!(r.state(), before, "HEAD, refs, status and the object count are unchanged");

    let fast = r.snap(false);
    assert!(fast.rows.iter().all(|r| r.prediction.is_none()), "predict:false runs no prediction");
}

#[test]
fn a_merged_branch_is_in_the_integration_branch_and_is_not_predicted() {
    let r = Repo::new("merged");
    let tip = r.commit_on("fleet/w1", "main", "a.txt", "1");
    r.git(&["branch", INT, &tip]);
    let s = r.snap(true);
    assert_eq!(row(&s, 1).in_integration, Some(true));
    assert!(row(&s, 1).prediction.is_none());
}

#[test]
fn a_receipt_is_joined_to_its_branch_by_name_and_commit() {
    let r = Repo::new("receipts");
    let first = r.commit_on("fleet/w1", "main", "a.txt", "1");
    r.git(&["branch", INT, &first]);
    let tip = r.commit_on("fleet/w1", "main", "b.txt", "2");
    let w2 = r.commit_on("fleet/w2", "main", "c.txt", "3");
    let receipts = [
        ReceiptRef { branch: "fleet/w1".into(), commit: first[..7].into() },
        ReceiptRef { branch: "fleet/w2".into(), commit: w2[..7].into() },
        ReceiptRef { branch: "fleet/w3".into(), commit: "deadbee".into() },
        ReceiptRef { branch: "fleet/w4".into(), commit: "--oops".into() },
    ];
    let s = snapshot(&r.query(&receipts, false));
    let _ = tip;

    let w1 = row(&s, 1).receipt.as_ref().unwrap();
    assert_eq!((w1.known, w1.at_tip, w1.in_integration), (true, Some(false), Some(true)));
    let w2 = row(&s, 2).receipt.as_ref().unwrap();
    assert_eq!((w2.known, w2.at_tip, w2.in_integration), (true, Some(true), Some(false)));
    let gone = row(&s, 3);
    assert!(!gone.exists && gone.tip.is_none());
    assert!(
        !gone.receipt.as_ref().unwrap().known,
        "a receipt naming a missing commit is not known"
    );
    assert!(s.rows.iter().all(|r| r.slot != 4), "a receipt that is not a commit id is ignored");
}

/// The stage strip's ancestry reads (D-201): not merged, merged to integration,
/// merged to trunk, squash-merged (reads as not landed), and a missing commit.
#[test]
fn stage_facts_tell_where_each_receipt_commit_has_landed() {
    let r = Repo::new("stage");
    let open = r.commit_on("fleet/w1", "main", "a.txt", "1");
    let integrated = r.commit_on("fleet/w2", "main", "b.txt", "2");
    let trunked = r.commit_on("fleet/w3", "main", "c.txt", "3");
    let squashed = r.commit_on("fleet/w4", "main", "d.txt", "4");
    r.git(&["branch", INT, &integrated]);
    r.git(&["merge", "-q", "--ff-only", &trunked]);
    r.git(&["merge", "-q", "--squash", &squashed]);
    r.git(&["commit", "-qm", "squash w4"]);
    let before = r.state();

    let missing = "deadbeef00000000000000000000000000000000".to_string();
    let commits = [open, integrated, trunked, squashed, missing];
    let facts = stage_facts(&r.repo, INT, &commits);
    let at = |i: usize| (facts[i].known, facts[i].in_integration, facts[i].in_trunk);
    assert_eq!(at(0), (true, Some(false), Some(false)), "not merged");
    assert_eq!(at(1), (true, Some(true), Some(false)), "merged to integration only");
    assert_eq!(at(2), (true, Some(false), Some(true)), "merged to trunk only");
    assert_eq!(at(3), (true, Some(false), Some(false)), "a squash merge reads as not landed");
    assert_eq!(at(4), (false, None, None), "a missing commit is unknown, not unlanded");
    assert!(facts[1].integration_at.is_some() && facts[1].trunk_at.is_none(), "{:?}", facts[1]);
    assert!(facts[2].trunk_at.is_some() && facts[2].integration_at.is_none(), "{:?}", facts[2]);
    assert_eq!(r.state(), before, "the reads changed the repo");
}

#[test]
fn stage_facts_leave_trunk_unknown_when_detached_and_skip_non_commits() {
    let r = Repo::new("stage-detached");
    let sha = r.commit_on("fleet/w1", "main", "a.txt", "1");
    r.git(&["merge", "-q", "--ff-only", &sha]);
    r.git(&["checkout", "-q", "--detach"]);
    let facts = stage_facts(&r.repo, INT, &[sha.clone(), "not-a-commit".into()]);
    assert_eq!(facts.len(), 1, "a non-hex id is dropped");
    assert_eq!((facts[0].known, facts[0].in_integration, facts[0].in_trunk), (true, None, None));
}

/// The module may read git and nothing else; a derived flag that grew a write
/// would become the review gate WP-06 ruled out.
#[test]
fn the_integration_module_spells_no_write() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let src = std::fs::read_to_string(root.join("src-tauri/src/integration.rs")).unwrap();
    let code = src.split("\n#[cfg(test)]").next().unwrap();
    let code: String =
        code.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");

    for verb in [
        "merge",
        "commit",
        "checkout",
        "update-ref",
        "push",
        "reset",
        "add",
        "branch",
        "worktree",
        "fetch",
        "stash",
        "rebase",
        "tag",
        "config",
        "gc",
        "prune",
        "restore",
        "switch",
        "-f",
        "-B",
        "hash-object",
        "commit-tree",
        "mktree",
        "write-tree",
        "pack-refs",
        "notes",
        "replace",
        "cherry-pick",
        "revert",
        "clean",
        "apply",
        "am",
        "mv",
        "rm",
        "init",
        "clone",
    ] {
        assert!(
            !code.contains(&format!("\"{verb}\"")),
            "integration.rs spells the git verb {verb:?}"
        );
    }
    for write in ["fs::write", "File::create", "OpenOptions", "fs::rename", "fs::copy"] {
        assert!(!code.contains(write), "integration.rs spells {write}");
    }
    assert_eq!(code.matches("Command::new").count(), 1, "git runs through one helper");
    let stage =
        code.split("pub fn stage_facts").nth(1).and_then(|f| f.split("\npub fn ").next()).unwrap();
    assert!(
        !stage.contains("run(") && !stage.contains("Command"),
        "stage_facts reaches git only through the read helpers"
    );
    let fleet = std::fs::read_to_string(root.join("src-tauri/src/fleet.rs")).unwrap();
    let command = fleet
        .split("pub async fn fleet_stage_git")
        .nth(1)
        .and_then(|f| f.split("\n}\n").next())
        .unwrap();
    assert!(
        !command.contains("Command") && !command.contains("\"git\""),
        "the stage command only calls stage_facts"
    );
    for needle in ["merge-tree", "merge-base"] {
        assert!(code.contains(needle), "the read-only allowlist lost {needle}; fix this test");
    }
}

#[test]
fn an_unborn_head_falls_back_to_main_and_says_so() {
    let r = Repo::new("fallback");
    r.commit_on("fleet/w1", "main", "a.txt", "1");
    r.git(&["symbolic-ref", "HEAD", "refs/heads/unborn"]);
    let s = r.snap(false);
    assert_eq!(s.trunk.as_ref().map(|t| t.name.as_str()), Some("main"));
    assert!(s.trunk_fallback && !s.detached);
}

#[test]
fn the_readiness_read_says_clean_or_conflict_and_how_far_ahead_without_touching_the_repository() {
    let r = Repo::new("readiness");
    r.git(&["branch", INT, "main"]);
    r.commit_on(INT, "main", "other.txt", "integration 1\n");
    r.commit_on(INT, "main", "extra.txt", "integration 2\n");
    let before = r.state();

    let clean = r.snap(true);
    assert_eq!(clean.integration_vs_trunk.as_ref().map(|c| c.ahead), Some(2));
    assert_eq!(clean.trunk_merge, Some(Prediction::Clean));
    assert_eq!(r.state(), before, "the object count is unchanged after a clean readiness read");

    std::fs::write(r.repo.join("shared.txt"), "trunk\n").unwrap();
    r.git(&["commit", "-qam", "trunk moves"]);
    r.commit_on(INT, "main", "shared.txt", "integration\n");
    let before = r.state();
    let conflict = r.snap(true);
    assert_eq!(
        conflict.trunk_merge,
        Some(Prediction::Conflict { paths: vec!["shared.txt".into()] })
    );
    assert_eq!(
        r.state(),
        before,
        "the object count is unchanged after a conflicting readiness read"
    );

    assert!(r.snap(false).trunk_merge.is_none(), "predict:false runs no merge-tree");
}

#[test]
fn nothing_ahead_of_trunk_no_integration_branch_and_a_detached_head_have_no_merge_to_predict() {
    let r = Repo::new("readiness-plain");
    let none = r.snap(true);
    assert!(none.integration.is_none() && none.integration_vs_trunk.is_none());
    assert!(none.trunk_merge.is_none());

    r.git(&["branch", INT, "main"]);
    let level = r.snap(true);
    assert_eq!(level.integration_vs_trunk.as_ref().map(|c| c.ahead), Some(0));
    assert!(level.trunk_merge.is_none(), "nothing ahead means nothing to merge");

    r.commit_on(INT, "main", "other.txt", "x\n");
    r.git(&["checkout", "-q", "--detach"]);
    let detached = r.snap(true);
    assert!(detached.trunk.is_none() && detached.detached);
    assert!(detached.integration.is_some());
    assert!(detached.integration_vs_trunk.is_none() && detached.trunk_merge.is_none());
}
