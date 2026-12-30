//! `fleet merge` (D-512): a worker's commits into the fleet's integration branch. The app
//! merges, one at a time, so no worker writes outside its own worktree and two merges
//! never meet in one worktree.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::placement::{git, git_out};

/// Where one worker's merge happens.
#[derive(Debug, Clone)]
pub struct Work {
    pub integration: PathBuf,
    pub into: String,
    pub worktree: PathBuf,
    pub branch: String,
}

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const MERGE: &[&str] = &["-c", "core.hooksPath=/dev/null", "merge", "--no-ff", "-m"];

/// Merge `work.branch`. Answers with the new commit; on an error nothing has changed.
pub fn merge(work: &Work, message: &str) -> Result<String, String> {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let Work { integration, into, worktree, branch } = work;
    let changed = |dir: &Path, args: &[&str]| {
        let out = git_out(dir, &[&["status", "--porcelain"], args].concat()).unwrap_or_default();
        out.lines().filter_map(|l| l.get(3..).map(str::to_string)).collect::<Vec<_>>()
    };
    let left = changed(worktree, &[]);
    if !left.is_empty() {
        return Err(format!(
            "commit your work first; these changes are not in {branch}: {}",
            listed(&left)
        ));
    }
    if git(integration, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]) {
        return Err(format!("{into} is in the middle of another merge; ask orch to finish it"));
    }
    let open = changed(integration, &["--untracked-files=no"]);
    if !open.is_empty() {
        return Err(format!("{into} has uncommitted changes in {}; ask orch", listed(&open)));
    }
    let tip =
        git_out(integration, &["rev-parse", "-q", "--verify", &format!("refs/heads/{branch}")])
            .ok_or_else(|| format!("{branch} has no commits to merge"))?;
    if git(integration, &["merge-base", "--is-ancestor", &tip, "HEAD"]) {
        return Err(format!("{branch} is already merged; there is nothing new"));
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(integration)
        .args(MERGE)
        .args([message, &tip])
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if out.status.success() {
        return git_out(integration, &["rev-parse", "--short", "HEAD"])
            .ok_or_else(|| "merged, but the new commit could not be read".into());
    }
    let files = git_out(integration, &["diff", "--name-only", "--diff-filter=U"])
        .map(|f| f.lines().map(str::to_string).collect::<Vec<_>>())
        .unwrap_or_default();
    let _ = git(integration, &["merge", "--abort"]);
    if files.is_empty() {
        let why = String::from_utf8_lossy(&out.stderr).trim().replace('\n', "; ");
        return Err(format!("git could not merge {branch}: {why}"));
    }
    Err(format!(
        "{branch} conflicts with {into} in {}. Nothing was merged. In {branch}'s worktree run \
         `git merge {into}`, resolve it, run the check, commit, and merge again",
        listed(&files)
    ))
}

fn listed(files: &[String]) -> String {
    const SHOWN: usize = 8;
    let more = files.len().saturating_sub(SHOWN);
    let shown = files.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
    if more == 0 {
        shown
    } else {
        format!("{shown} and {more} more")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Repo {
        dir: PathBuf,
    }

    impl Repo {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("fl-merge-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let repo = Self { dir };
            let main = repo.dir.join("main");
            std::fs::create_dir_all(&main).unwrap();
            repo.git(&main, &["init", "-q", "-b", "trunk"]);
            repo.git(&main, &["config", "user.email", "t@example.com"]);
            repo.git(&main, &["config", "user.name", "t"]);
            repo.commit(&main, "a.txt", "one\n");
            for name in ["integration", "worker-1", "worker-2", "worker-3"] {
                let at = repo.dir.join(name);
                let branch = format!("fleet/x/{name}");
                repo.git(&main, &["worktree", "add", "-q", "-b", &branch, at.to_str().unwrap()]);
            }
            repo
        }

        fn git(&self, at: &Path, args: &[&str]) {
            assert!(git(at, args), "git {args:?} in {}", at.display());
        }

        fn commit(&self, at: &Path, file: &str, text: &str) {
            std::fs::write(at.join(file), text).unwrap();
            self.git(at, &["add", "-A"]);
            self.git(at, &["commit", "-q", "-m", file]);
        }

        fn at(&self, name: &str) -> PathBuf {
            self.dir.join(name)
        }

        fn work(&self, name: &str) -> Work {
            Work {
                integration: self.at("integration"),
                into: "fleet/x/integration".into(),
                worktree: self.at(name),
                branch: format!("fleet/x/{name}"),
            }
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn commits_land_on_the_integration_branch_once() {
        let repo = Repo::new("lands");
        repo.commit(&repo.at("worker-1"), "b.txt", "b\n");
        let commit = merge(&repo.work("worker-1"), "task 4: b").unwrap();
        let log = git_out(&repo.at("integration"), &["log", "-1", "--format=%h %s"]).unwrap();
        assert_eq!(log, format!("{commit} task 4: b"));
        assert!(repo.at("integration").join("b.txt").exists());
        let again = merge(&repo.work("worker-1"), "again").unwrap_err();
        assert!(again.contains("already merged"), "{again}");
    }

    #[test]
    fn uncommitted_work_is_named_and_nothing_merges() {
        let repo = Repo::new("uncommitted");
        repo.commit(&repo.at("worker-1"), "b.txt", "b\n");
        std::fs::write(repo.at("worker-1").join("c.txt"), "c").unwrap();
        let why = merge(&repo.work("worker-1"), "m").unwrap_err();
        assert!(why.contains("commit your work first") && why.contains("c.txt"), "{why}");
        assert!(!repo.at("integration").join("b.txt").exists());
    }

    #[test]
    fn a_conflict_names_its_files_and_leaves_the_branch_as_it_was() {
        let repo = Repo::new("conflict");
        repo.commit(&repo.at("worker-1"), "a.txt", "from 1\n");
        repo.commit(&repo.at("worker-2"), "a.txt", "from 2\n");
        merge(&repo.work("worker-1"), "1").unwrap();
        let before = git_out(&repo.at("integration"), &["rev-parse", "HEAD"]);
        let why = merge(&repo.work("worker-2"), "2").unwrap_err();
        assert!(why.contains("conflicts") && why.contains("a.txt"), "{why}");
        assert!(why.contains("git merge fleet/x/integration"), "{why}");
        assert_eq!(git_out(&repo.at("integration"), &["rev-parse", "HEAD"]), before);
        assert_eq!(git_out(&repo.at("integration"), &["status", "--porcelain"]).unwrap(), "");

        let two = repo.at("worker-2");
        assert!(!git(&two, &["merge", "-q", "fleet/x/integration"]));
        repo.commit(&two, "a.txt", "from 1 and 2\n");
        merge(&repo.work("worker-2"), "2").expect("resolved in its own worktree");
    }

    /// Two merges at once left the worktree dirty in 17 of 20 runs (D-326).
    #[test]
    fn merges_asked_for_at_once_all_land() {
        for round in 0..5 {
            let repo = Repo::new(&format!("race-{round}"));
            let names = ["worker-1", "worker-2", "worker-3"];
            for name in names {
                repo.commit(&repo.at(name), &format!("{name}.txt"), "x\n");
            }
            let jobs = names.map(|name| {
                let work = repo.work(name);
                std::thread::spawn(move || merge(&work, name))
            });
            for job in jobs {
                job.join().unwrap().unwrap();
            }
            let at = repo.at("integration");
            assert_eq!(git_out(&at, &["status", "--porcelain"]).unwrap(), "");
            assert!(names.iter().all(|n| at.join(format!("{n}.txt")).exists()));
        }
    }
}
