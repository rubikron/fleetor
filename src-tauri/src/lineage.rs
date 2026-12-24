//! Deleting a lineage's worktrees and branches (R15, D-446). Work that never
//! reached the operator's own branches is kept unless the operator takes it too.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::placement::{self, git, git_out, Layout, SessionsId};
use crate::runs;

/// One branch or worktree a delete keeps, and why.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    pub why: String,
}

/// What deleting a row removes and keeps: the confirm sheet's contents.
#[derive(Debug, Clone, Serialize)]
pub struct DeletePlan {
    pub sittings: usize,
    pub worktrees: usize,
    pub branches: usize,
    /// The repository the branches live in: fLeetor's clone, or the operator's
    /// folder for a lineage from before D-362.
    pub repo: Option<String>,
    pub kept: Vec<Kept>,
}

/// A lineage's checkouts and branches, and how to tell landed work apart.
struct Footprint {
    repo: PathBuf,
    worktrees: Vec<PathBuf>,
    branches: Vec<String>,
    landed: Landed,
}

enum Landed {
    /// In fLeetor's clone: landed means reachable from the operator's folder.
    InOrigin,
    /// In the operator's own repository (pre-D-362): reachable from a branch
    /// that is not a fleet's.
    OutsideFleet,
}

pub fn plan(layout: &Layout, id: &str) -> Result<DeletePlan, String> {
    let runs = runs::runs_dir(layout.root());
    refuse_older_sitting(&runs, id)?;
    let facts = runs::lineage_facts(&runs, id);
    let footprint = footprint(layout, &facts);
    let kept = footprint.as_ref().map(|f| kept(f, false).1).unwrap_or_default();
    let (worktrees, branches) = footprint
        .as_ref()
        .map(|f| {
            let gone = |name: &str| !kept.iter().any(|k| k.name == name);
            (
                f.worktrees.iter().filter(|w| gone(&w.display().to_string())).count(),
                f.branches.iter().filter(|b| gone(b)).count(),
            )
        })
        .unwrap_or((0, 0));
    Ok(DeletePlan {
        sittings: facts.sittings,
        worktrees,
        branches,
        repo: footprint.map(|f| f.repo.display().to_string()),
        kept,
    })
}

/// Remove the lineage's worktrees and branches, then its archives and sessions.
/// `take_unlanded` also removes what [`plan`] listed as kept.
pub fn delete(layout: &Layout, id: &str, take_unlanded: bool) -> Result<(), String> {
    let runs = runs::runs_dir(layout.root());
    refuse_older_sitting(&runs, id)?;
    let facts = runs::lineage_facts(&runs, id);
    if let Some(f) = footprint(layout, &facts) {
        let (keep, _) = kept(&f, take_unlanded);
        for wt in f.worktrees.iter().filter(|w| !keep.contains(&w.display().to_string())) {
            let path = wt.to_string_lossy();
            if !git(&f.repo, &["worktree", "remove", "--force", &path]) {
                let _ = std::fs::remove_dir_all(wt);
            }
        }
        let _ = git(&f.repo, &["worktree", "prune"]);
        for branch in f.branches.iter().filter(|b| !keep.contains(*b)) {
            let _ = git(&f.repo, &["branch", "-D", branch]);
        }
        if let Some(dir) = f.worktrees.first().and_then(|w| w.parent()) {
            let _ = std::fs::remove_dir(dir);
        }
    }
    runs::delete(&runs, &layout.shell(), id)
}

fn refuse_older_sitting(runs: &Path, id: &str) -> Result<(), String> {
    match runs::reopened_as(runs, id) {
        Some(newer) => {
            Err(format!("delete this row from its newest sitting: it continued as {newer}"))
        }
        None => Ok(()),
    }
}

fn footprint(layout: &Layout, facts: &runs::LineageFacts) -> Option<Footprint> {
    let (sessions, target) = (facts.sessions.as_ref()?, facts.target.as_ref()?);
    if facts.clone.is_some() {
        let f = placement::lineage_footprint(layout, target, sessions);
        return Some(Footprint {
            repo: f.clone,
            worktrees: f.worktrees,
            branches: f.branches,
            landed: Landed::InOrigin,
        });
    }
    legacy_footprint(layout, target, sessions)
}

/// Where R23's layout put a session before D-362: worktrees under `_shell` and
/// branches in the operator's own repository.
fn legacy_footprint(layout: &Layout, target: &Path, sessions: &SessionsId) -> Option<Footprint> {
    let dir = layout
        .shell()
        .join("worktrees")
        .join(placement::target_slug(target))
        .join(sessions.as_str());
    let mut worktrees: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|it| it.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    worktrees.sort();
    let prefix = placement::worker_branch_prefix(target, sessions);
    let branches: Vec<String> =
        git_out(target, &["branch", "--format=%(refname:short)", "--list", &format!("{prefix}/*")])
            .map(|out| out.lines().map(str::to_string).collect())
            .unwrap_or_default();
    (!worktrees.is_empty() || !branches.is_empty()).then(|| Footprint {
        repo: target.to_path_buf(),
        worktrees,
        branches,
        landed: Landed::OutsideFleet,
    })
}

/// What a delete keeps when it may not take unlanded work: dirty worktrees, the
/// branches they hold, and branches with commits the operator never received.
/// Returns the kept names and, for the sheet, why each is kept.
fn kept(f: &Footprint, take_unlanded: bool) -> (Vec<String>, Vec<Kept>) {
    if take_unlanded {
        return (Vec::new(), Vec::new());
    }
    let origin_read =
        matches!(f.landed, Landed::OutsideFleet) || git(&f.repo, &["fetch", "-q", "origin"]);
    let mut kept = Vec::new();
    for wt in &f.worktrees {
        let dirty = git_out(wt, &["status", "--porcelain"]).is_some_and(|out| !out.is_empty());
        if dirty {
            kept.push(Kept {
                name: wt.display().to_string(),
                why: "has uncommitted changes".into(),
            });
            if let Some(branch) = git_out(wt, &["symbolic-ref", "-q", "--short", "HEAD"]) {
                kept.push(Kept {
                    name: branch,
                    why: "is checked out in a worktree that is kept".into(),
                });
            }
        }
    }
    for branch in &f.branches {
        if kept.iter().any(|k| &k.name == branch) {
            continue;
        }
        let why = if !origin_read {
            Some("your folder could not be read, so its work may not have landed".to_string())
        } else {
            unlanded(f, branch).filter(|n| *n > 0).map(|n| {
                format!("{n} commit{} not in your branches", if n == 1 { "" } else { "s" })
            })
        };
        if let Some(why) = why {
            kept.push(Kept { name: branch.clone(), why });
        }
    }
    (kept.iter().map(|k| k.name.clone()).collect(), kept)
}

fn unlanded(f: &Footprint, branch: &str) -> Option<u32> {
    let not = match f.landed {
        Landed::InOrigin => vec!["--not", "--remotes=origin"],
        Landed::OutsideFleet => vec!["--not", "--exclude=fleet/*", "--branches"],
    };
    let mut args = vec!["rev-list", "--count", branch];
    args.extend(not);
    git_out(&f.repo, &args)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Bench {
        layout: Layout,
        target: PathBuf,
    }

    impl Bench {
        fn new(tag: &str) -> Self {
            let base = std::env::temp_dir()
                .join(format!("fleetor-lineage-{tag}-{}", fleetor_core::ids::new_id("t")));
            let target = base.join("repo");
            std::fs::create_dir_all(&target).unwrap();
            std::fs::write(target.join("README"), "hi\n").unwrap();
            let layout = Layout::under(base.join("fleet"));
            placement::ensure_project(&layout, &target, None, true).expect("a project clone");
            Self { layout, target }
        }

        /// An archived one-sitting lineage on `sessions`, with worker-1's
        /// worktree and branch in the clone.
        fn archived_lineage(&self, sessions: &str) -> String {
            let sid = SessionsId::new(sessions);
            placement::ensure_fleet(&self.layout, &self.target, &sid)
                .expect("the fleet's checkouts");
            let clone = self.layout.clone_root(&self.target);
            let wt = self.layout.worktree(&self.target, &sid, 1);
            let branch = placement::worker_branch(&self.target, &sid, 1);
            let start = placement::integration_branch(&self.target, &sid);
            assert!(git(
                &clone,
                &["worktree", "add", "-b", &branch, &wt.to_string_lossy(), &start]
            ));

            let shell = self.layout.shell();
            std::fs::create_dir_all(&shell).unwrap();
            let id = format!("run-{sessions}");
            runs::begin_as(
                &shell,
                &id,
                1_800_000_000_000,
                &self.target,
                &sid,
                None,
                Some((&clone, &start)),
            );
            fleetor_db::SqliteStore::open(&shell.join("state.db")).unwrap();
            runs::rotate(&shell, &runs::runs_dir(self.layout.root()), 0);
            id
        }

        fn commit_on_worker(&self, sessions: &str) {
            let wt = self.layout.worktree(&self.target, &SessionsId::new(sessions), 1);
            std::fs::write(wt.join("work.txt"), "unlanded\n").unwrap();
            assert!(git(&wt, &["add", "work.txt"]));
            assert!(git(
                &wt,
                &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "work"]
            ));
        }

        fn branches(&self) -> Vec<String> {
            git_out(&self.layout.clone_root(&self.target), &["branch", "--format=%(refname:short)"])
                .unwrap_or_default()
                .lines()
                .map(str::to_string)
                .collect()
        }

        fn worktree_list(&self) -> String {
            git_out(&self.layout.clone_root(&self.target), &["worktree", "list", "--porcelain"])
                .unwrap()
        }
    }

    /// D-446: a branch with commits the operator never received is kept by
    /// default and named in the plan; everything else of the lineage goes, and
    /// a second lineage is untouched.
    #[test]
    fn unlanded_work_is_kept_unless_taken() {
        let bench = Bench::new("keep");
        let a = bench.archived_lineage("sess-a");
        bench.archived_lineage("sess-b");
        bench.commit_on_worker("sess-a");
        let worker_a = placement::worker_branch(&bench.target, &SessionsId::new("sess-a"), 1);

        let plan = plan(&bench.layout, &a).unwrap();
        assert_eq!(plan.sittings, 1);
        assert_eq!(plan.kept.len(), 1, "{:?}", plan.kept);
        assert_eq!(plan.kept[0].name, worker_a);
        assert!(plan.kept[0].why.contains("1 commit not in your branches"), "{:?}", plan.kept);
        assert_eq!(plan.branches, 1, "integration goes");

        delete(&bench.layout, &a, false).unwrap();

        let branches = bench.branches();
        assert!(branches.contains(&worker_a), "unlanded work kept: {branches:?}");
        assert!(!branches.iter().any(|b| b.contains("sess-a") && b != &worker_a), "{branches:?}");
        assert!(branches.iter().any(|b| b.contains("sess-b")), "the other lineage is untouched");
        let list = bench.worktree_list();
        assert!(!list.contains("sess-a"), "{list}");
        assert!(!list.contains("prunable"), "{list}");
        assert!(list.contains("sess-b"));
        assert!(runs::list(&runs::runs_dir(bench.layout.root())).iter().all(|r| r.id != a));
    }

    #[test]
    fn taking_unlanded_work_leaves_nothing_of_the_lineage() {
        let bench = Bench::new("take");
        let a = bench.archived_lineage("sess-a");
        bench.commit_on_worker("sess-a");
        std::fs::write(
            bench.layout.worktree(&bench.target, &SessionsId::new("sess-a"), 1).join("dirty.txt"),
            "x",
        )
        .unwrap();
        assert!(plan(&bench.layout, &a)
            .unwrap()
            .kept
            .iter()
            .any(|k| k.why.contains("uncommitted")));

        delete(&bench.layout, &a, true).unwrap();

        assert!(!bench.branches().iter().any(|b| b.contains("sess-a")), "{:?}", bench.branches());
        assert!(!bench.worktree_list().contains("sess-a"));
        assert!(bench.layout.clone_root(&bench.target).is_dir(), "the clone stays, as a cache");
    }

    /// The operator's folder gaining nothing is D-362's property; deleting must
    /// not reach into it either.
    #[test]
    fn delete_never_touches_the_operators_folder() {
        let bench = Bench::new("folder");
        let a = bench.archived_lineage("sess-a");
        let before = git_out(&bench.target, &["for-each-ref"]).unwrap();
        delete(&bench.layout, &a, true).unwrap();
        assert_eq!(git_out(&bench.target, &["for-each-ref"]).unwrap(), before);
    }
}
