//! Land to trunk (WP-45, D-266, D-401, D-402): the operator merges a fleet's
//! integration branch, held in its clone (D-362), into their folder's branch.
//! Only `land` writes, and only the operator's press calls it (D-400).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::runs;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitLine {
    pub sha: String,
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum LandState {
    /// Land isn't offered for this run.
    Unavailable {
        why: String,
    },
    Nothing {
        into: String,
    },
    Refused {
        why: String,
        paths: Vec<String>,
    },
    Ready {
        from: String,
        from_tip: String,
        into: String,
        into_tip: String,
        commits: Vec<CommitLine>,
        files: u32,
    },
    Landed {
        into: String,
        before: String,
        after: String,
        commits: u32,
    },
}

struct Fleet {
    folder: PathBuf,
    clone: PathBuf,
    branch: String,
}

fn git_env(repo: &Path, args: &[&str], envs: &[(&str, &str)]) -> Option<(i32, String, String)> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args(args).env("GIT_OPTIONAL_LOCKS", "0");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().ok()?;
    Some((
        out.status.code()?,
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
        String::from_utf8_lossy(&out.stderr).trim().to_string(),
    ))
}

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    git_env(repo, args, &[]).filter(|(c, _, _)| *c == 0).map(|(_, o, _)| o)
}

fn objects(repo: &Path) -> Option<String> {
    let common = git(repo, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    Some(PathBuf::from(common).join("objects").display().to_string())
}

fn str_of<'a>(m: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    m.get("run")?.get(key)?.as_str()
}

/// The fleet a run landed from, or why Land isn't offered for it.
fn fleet_of(runs_dir: &Path, id: &str) -> Result<Fleet, String> {
    let dir = runs::run_dir(runs_dir, id)?;
    let m = runs::manifest_of(&dir).ok_or("This run's archive has no manifest.")?;
    let (Some(clone), Some(branch), Some(folder)) =
        (str_of(&m, "clone"), str_of(&m, "integration_branch"), str_of(&m, "target"))
    else {
        return Err(
            "This run predates per-fleet clones, so there's nothing to land from here.".into()
        );
    };
    if let Some(sessions) = str_of(&m, "sessions") {
        let newer = runs::list(runs_dir)
            .into_iter()
            .any(|r| r.id.as_str() > id && r.sessions.as_deref() == Some(sessions));
        if newer {
            return Err("This fleet has a newer run. Land from that run's review, since it includes this work.".into());
        }
    }
    Ok(Fleet {
        folder: PathBuf::from(folder),
        clone: PathBuf::from(clone),
        branch: branch.to_string(),
    })
}

fn refused(why: impl Into<String>) -> LandState {
    LandState::Refused { why: why.into(), paths: Vec::new() }
}

/// D-183's prediction, with objects from the folder and the clone and writes
/// quarantined in a scratch directory.
fn predict(f: &Fleet, scratch: &Path, base: &str, tip: &str) -> Result<(), LandState> {
    let unmeasured =
        || refused("The conflict prediction couldn't run, and Land needs one it could measure.");
    let (Some(a), Some(b)) = (objects(&f.folder), objects(&f.clone)) else {
        return Err(unmeasured());
    };
    let dir =
        scratch.join(format!("land-{}-{}", std::process::id(), fleetor_core::ids::new_id("p")));
    std::fs::create_dir_all(&dir).map_err(|_| unmeasured())?;
    let alternates = format!("{a}:{b}");
    let quarantine = dir.display().to_string();
    let out = git_env(
        &f.folder,
        &["merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", base, tip],
        &[("GIT_OBJECT_DIRECTORY", &quarantine), ("GIT_ALTERNATE_OBJECT_DIRECTORIES", &alternates)],
    );
    let _ = std::fs::remove_dir_all(&dir);
    match out {
        Some((0, _, _)) => Ok(()),
        Some((1, stdout, _)) => {
            let paths = stdout
                .split('\0')
                .skip(1)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>();
            let n = paths.len();
            Err(LandState::Refused {
                why: format!(
                    "Landing would conflict in {n} file{}. Resolve it in your folder, or ask orch to resolve it in the fleet, then reopen this review.",
                    if n == 1 { "" } else { "s" }
                ),
                paths,
            })
        }
        _ => Err(unmeasured()),
    }
}

fn assess(f: &Fleet, scratch: &Path) -> LandState {
    if !f.clone.is_dir() {
        return refused("The fleet's clone is gone, so there's nothing to land from.");
    }
    if git(&f.folder, &["rev-parse", "--git-dir"]).is_none() {
        return refused(format!("{} is not a git repository.", f.folder.display()));
    }
    let Some(into) = git(&f.folder, &["symbolic-ref", "--short", "HEAD"]) else {
        return refused("Your folder is on a detached HEAD. Check out the branch to land into, then reopen this review.");
    };
    let Some(into_tip) = git(&f.folder, &["rev-parse", "HEAD"]) else {
        return refused(format!("{into} has no commits yet."));
    };
    let Some(from_tip) = git(
        &f.clone,
        &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{}^{{commit}}", f.branch)],
    ) else {
        return LandState::Unavailable {
            why: format!("{} doesn't exist in the fleet's clone.", f.branch),
        };
    };
    let Some(folder_objects) = objects(&f.folder) else {
        return refused("Your folder's git objects couldn't be read.");
    };
    let alt = [("GIT_ALTERNATE_OBJECT_DIRECTORIES", folder_objects.as_str())];
    let range = format!("{into_tip}..{from_tip}");
    let Some((0, log, _)) = git_env(&f.clone, &["log", "--format=%h%x09%s", &range], &alt) else {
        return refused("The commits to land couldn't be listed.");
    };
    let commits: Vec<CommitLine> = log
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(sha, subject)| CommitLine { sha: sha.into(), subject: subject.into() })
        .collect();
    if commits.is_empty() {
        return LandState::Nothing { into };
    }
    let dirty =
        git(&f.folder, &["status", "--porcelain", "--untracked-files=no"]).unwrap_or_default();
    if !dirty.is_empty() {
        let n = dirty.lines().count();
        return refused(format!(
            "{into} has uncommitted changes in {n} file{}. Commit or stash them first; Land never touches uncommitted work.",
            if n == 1 { "" } else { "s" }
        ));
    }
    if let Err(state) = predict(f, scratch, &into_tip, &from_tip) {
        return state;
    }
    let files =
        git_env(&f.clone, &["diff", "--name-only", &format!("{into_tip}...{from_tip}")], &alt)
            .filter(|(c, _, _)| *c == 0)
            .map_or(0, |(_, o, _)| o.lines().count() as u32);
    LandState::Ready { from: f.branch.clone(), from_tip, into, into_tip, commits, files }
}

pub fn preview(runs_dir: &Path, scratch: &Path, id: &str) -> LandState {
    match fleet_of(runs_dir, id) {
        Ok(f) => assess(&f, scratch),
        Err(why) => LandState::Unavailable { why },
    }
}

/// The operator's press: assess again, fetch the integration tip by name and
/// check it is the one assessed, then merge it. Any surprise aborts.
pub fn land(runs_dir: &Path, scratch: &Path, id: &str) -> LandState {
    let f = match fleet_of(runs_dir, id) {
        Ok(f) => f,
        Err(why) => return LandState::Unavailable { why },
    };
    let LandState::Ready { from, from_tip, into, into_tip, commits, .. } = assess(&f, scratch)
    else {
        return assess(&f, scratch);
    };
    let clone = f.clone.display().to_string();
    let Some(fetched) =
        git(&f.folder, &["fetch", "--no-tags", "--quiet", &clone, &format!("refs/heads/{from}")])
            .and_then(|_| git(&f.folder, &["rev-parse", "FETCH_HEAD"]))
    else {
        return refused("The integration branch couldn't be fetched from the fleet's clone.");
    };
    if fetched != from_tip {
        return refused("The integration branch moved while you were reading. Reopen this review and check again.");
    }
    let message = format!("Land {from} from run {id}");
    match git_env(&f.folder, &["merge", "--no-ff", "--no-edit", "-m", &message, &from_tip], &[]) {
        Some((0, _, _)) => {}
        _ => {
            let _ = git(&f.folder, &["merge", "--abort"]);
            return refused(format!(
                "Git stopped on a conflict the prediction missed. The merge was aborted and {into} is still at {}.",
                &into_tip[..7.min(into_tip.len())]
            ));
        }
    }
    let after = git(&f.folder, &["rev-parse", "HEAD"]).unwrap_or_default();
    LandState::Landed { into, before: into_tip, after, commits: commits.len() as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-land-{}-{name}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sh(repo: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit(repo: &Path, file: &str, text: &str) {
        std::fs::write(repo.join(file), text).unwrap();
        sh(repo, &["add", "-A"]);
        sh(repo, &["commit", "-qm", &format!("{file}: {text}")]);
    }

    const BRANCH: &str = "fleet/repo-1234/s1/integration";

    /// A folder, a `--local` clone with an integration branch one commit ahead,
    /// and run `id`'s archive pointing at both.
    fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = scratch(name);
        let folder = root.join("folder");
        std::fs::create_dir_all(&folder).unwrap();
        sh(&folder, &["init", "-q", "-b", "main"]);
        commit(&folder, "a.txt", "base\n");
        let clone = root.join("clone");
        sh(&root, &["clone", "-q", "--local", folder.to_str().unwrap(), clone.to_str().unwrap()]);
        sh(&clone, &["checkout", "-qb", BRANCH]);
        commit(&clone, "b.txt", "fleet\n");
        let runs = root.join("runs");
        archive(&runs, "2026-12-23T10-00-00Z", &folder, &clone, "s1");
        (runs, folder, root.join("scratch"))
    }

    fn archive(runs: &Path, id: &str, folder: &Path, clone: &Path, sessions: &str) {
        let dir = empty_run(runs, id);
        let m = serde_json::json!({ "run": { "target": folder, "clone": clone, "integration_branch": BRANCH, "sessions": sessions } });
        std::fs::write(dir.join("manifest.json"), m.to_string()).unwrap();
    }

    fn empty_run(runs: &Path, id: &str) -> PathBuf {
        let dir = runs.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        drop(fleetor_db::SqliteStore::open(&dir.join("state.db")).unwrap());
        fleetor_db::archive::freeze(&dir.join("state.db")).unwrap();
        dir
    }

    const ID: &str = "2026-12-23T10-00-00Z";

    #[test]
    fn a_clean_land_makes_one_merge_commit_in_the_folder() {
        let (runs, folder, scratch) = setup("clean");
        let before = sh(&folder, &["rev-parse", "HEAD"]);
        match preview(&runs, &scratch, ID) {
            LandState::Ready { commits, files, into, .. } => {
                assert_eq!((commits.len(), files, into.as_str()), (1, 1, "main"))
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(sh(&folder, &["rev-parse", "HEAD"]), before, "a preview writes nothing");
        match land(&runs, &scratch, ID) {
            LandState::Landed { before: b, after, commits, .. } => {
                assert_eq!((b.as_str(), commits), (before.as_str(), 1));
                assert_eq!(
                    sh(&folder, &["rev-list", "--parents", "-n1", &after]).split(' ').count(),
                    3,
                    "a --no-ff merge"
                );
            }
            other => panic!("{other:?}"),
        }
        assert!(folder.join("b.txt").exists());
        assert!(matches!(preview(&runs, &scratch, ID), LandState::Nothing { .. }));
    }

    #[test]
    fn a_predicted_conflict_is_refused_and_writes_nothing() {
        let (runs, folder, scratch) = setup("conflict");
        commit(&folder, "b.txt", "operator\n");
        let head = sh(&folder, &["rev-parse", "HEAD"]);
        let objects = std::fs::read_dir(folder.join(".git/objects")).unwrap().count();
        match land(&runs, &scratch, ID) {
            LandState::Refused { paths, .. } => assert_eq!(paths, ["b.txt"]),
            other => panic!("{other:?}"),
        }
        assert_eq!(sh(&folder, &["rev-parse", "HEAD"]), head);
        assert_eq!(
            std::fs::read_dir(folder.join(".git/objects")).unwrap().count(),
            objects,
            "the prediction's objects stayed in quarantine"
        );
        assert_eq!(sh(&folder, &["status", "--porcelain"]), "");
    }

    #[test]
    fn uncommitted_changes_and_a_detached_head_are_refused() {
        let (runs, folder, scratch) = setup("dirty");
        std::fs::write(folder.join("a.txt"), "edited\n").unwrap();
        assert!(
            matches!(land(&runs, &scratch, ID), LandState::Refused { why, .. } if why.contains("uncommitted"))
        );
        sh(&folder, &["checkout", "-q", "--", "a.txt"]);
        sh(&folder, &["checkout", "-q", "--detach"]);
        assert!(
            matches!(land(&runs, &scratch, ID), LandState::Refused { why, .. } if why.contains("detached"))
        );
    }

    #[test]
    fn an_older_run_or_a_run_without_a_clone_offers_no_land() {
        let (runs, folder, scratch) = setup("older");
        let clone = folder.parent().unwrap().join("clone");
        archive(&runs, "2026-12-23T11-00-00Z", &folder, &clone, "s1");
        assert!(
            matches!(preview(&runs, &scratch, ID), LandState::Unavailable { why } if why.contains("newer run"))
        );
        let old = empty_run(&runs, "2026-12-01T09-00-00Z");
        std::fs::write(
            old.join("manifest.json"),
            serde_json::json!({ "run": { "target": folder } }).to_string(),
        )
        .unwrap();
        assert!(
            matches!(preview(&runs, &scratch, "2026-12-01T09-00-00Z"), LandState::Unavailable { why } if why.contains("predates"))
        );
    }

    #[test]
    fn a_missing_clone_is_refused() {
        let (runs, folder, scratch) = setup("gone");
        std::fs::remove_dir_all(folder.parent().unwrap().join("clone")).unwrap();
        assert!(
            matches!(preview(&runs, &scratch, ID), LandState::Refused { why, .. } if why.contains("clone is gone"))
        );
    }
}
