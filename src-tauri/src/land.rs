//! Land to trunk (WP-45, D-266, D-401, D-402): the operator merges a fleet's
//! integration branch, held in its clone (D-362), into their folder's branch.
//! Only `land` writes, and only the operator's press calls it (D-400).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::placement::SessionsId;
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
        /// The merge prediction found conflicts in `paths`.
        conflict: bool,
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

/// What the operator's Land bar showed; the press lands exactly this or refuses.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Seen {
    pub into: String,
    pub into_tip: String,
    pub from_tip: String,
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
    let (Some(clone), Some(sessions), Some(folder)) =
        (str_of(&m, "clone"), str_of(&m, "sessions"), str_of(&m, "target"))
    else {
        return Err(
            "This run predates per-fleet clones, so there's nothing to land from here.".into()
        );
    };
    let newer = runs::list(runs_dir)
        .into_iter()
        .any(|r| r.id.as_str() > id && r.sessions.as_deref() == Some(sessions));
    if newer {
        return Err(
            "This fleet has a newer run. Land from that run's review, since it includes this work."
                .into(),
        );
    }
    // Recorded when the launch wrote it; otherwise the same function of the target
    // and the sessions placement used (D-362), so older archives still land.
    let branch = str_of(&m, "integration_branch").map(str::to_string).unwrap_or_else(|| {
        crate::placement::integration_branch(Path::new(folder), &SessionsId::new(sessions))
    });
    Ok(Fleet { folder: PathBuf::from(folder), clone: PathBuf::from(clone), branch })
}

fn refused(why: impl Into<String>) -> LandState {
    LandState::Refused { why: why.into(), paths: Vec::new(), conflict: false }
}

fn short(sha: &str) -> &str {
    &sha[..7.min(sha.len())]
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// Git's reason for stopping a merge, in the operator's words.
fn why_stopped(stderr: &str) -> String {
    let detail = |skip: &str| {
        let text = stderr
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.contains(skip))
            .collect::<Vec<_>>()
            .join(" ");
        let text: String = text.chars().take(300).collect();
        if text.is_empty() {
            "no output".to_string()
        } else {
            text
        }
    };
    if stderr.contains("Not committing merge") {
        format!(
            "A hook in your folder stopped the merge commit: {}.",
            detail("Not committing merge")
        )
    } else if stderr.contains("failed to sign") {
        format!("Git couldn't sign the merge commit: {}.", detail("failed to write commit object"))
    } else if stderr.contains("does not have a GPG signature")
        || stderr.contains("bad GPG signature")
    {
        "Your folder only merges signed commits (merge.verifySignatures), and this fleet's commits aren't signed.".into()
    } else if stderr.contains("would be overwritten by merge") {
        format!("Files in your folder are in the way: {}.", detail("Aborting"))
    } else if stderr.contains("CONFLICT") {
        "Git stopped on a conflict the prediction missed.".into()
    } else {
        format!("Git stopped the merge: {}.", detail("\u{0}"))
    }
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
                    "Landing would conflict in {n} file{}. Resolve it in your folder, or ask orch to resolve it in the fleet, then check again.",
                    if n == 1 { "" } else { "s" }
                ),
                paths,
                conflict: true,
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
        return refused("Your folder is on a detached HEAD. Check out the branch to land into, then check again.");
    };
    let Some(into_tip) = git(&f.folder, &["rev-parse", "HEAD"]) else {
        return refused(format!("{into} has no commits yet."));
    };
    if let Some(git_dir) = git(&f.folder, &["rev-parse", "--absolute-git-dir"]) {
        let busy =
            ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply"]
                .iter()
                .any(|m| Path::new(&git_dir).join(m).exists());
        if busy {
            return refused("Your folder is in the middle of a merge, rebase or cherry-pick. Finish or abort it, then check again.");
        }
    }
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
            plural(n)
        ));
    }
    let Some((0, added, _)) = git_env(
        &f.clone,
        &["diff", "--name-only", "--no-renames", "--diff-filter=A", "-z", &into_tip, &from_tip],
        &alt,
    ) else {
        return refused("The files to land couldn't be listed.");
    };
    let in_the_way: Vec<String> = added
        .split('\0')
        .filter(|p| !p.is_empty() && f.folder.join(p).symlink_metadata().is_ok())
        .map(str::to_string)
        .collect();
    if !in_the_way.is_empty() {
        let n = in_the_way.len();
        return LandState::Refused {
            why: format!(
                "{n} file{} that git doesn't track in your folder sit{} where this land adds files. Move or remove {}, then check again.",
                plural(n),
                if n == 1 { "s" } else { "" },
                if n == 1 { "it" } else { "them" }
            ),
            paths: in_the_way,
            conflict: false,
        };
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

/// One worker's branch in the fleet's clone, for the Landing trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkerTrace {
    pub pane: String,
    /// Commits on its branch that the folder's branch doesn't have; `None` when unreadable.
    pub commits: Option<u32>,
    pub receipts: u32,
}

/// The path from worker branches to the operator's branch (D-307's Landing tab).
/// Read only; whether it would land is `preview`'s answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trace {
    pub workers: Vec<WorkerTrace>,
    pub integration: Option<String>,
    /// Integration commits the folder's branch doesn't have.
    pub commits: Option<u32>,
    pub receipts_passed: u32,
    pub receipts: u32,
    pub into: Option<String>,
    pub into_tip: Option<String>,
    pub into_at_ms: Option<i64>,
}

fn ahead(f: &Fleet, base: &str, branch: &str, alt: &[(&str, &str)]) -> Option<u32> {
    git_env(&f.clone, &["rev-list", "--count", &format!("{base}..refs/heads/{branch}")], alt)
        .filter(|(c, _, _)| *c == 0)
        .and_then(|(_, o, _)| o.parse().ok())
}

pub fn trace(runs_dir: &Path, id: &str) -> Result<Trace, String> {
    let (covered, tasks) = crate::review::covered_tasks(runs_dir, id)?;
    let mut by_pane: std::collections::BTreeMap<String, u32> = Default::default();
    let (mut receipts, mut receipts_passed) = (0, 0);
    for line in tasks.iter().flat_map(|t| &t.chain).filter(|l| covered.contains(&l.run)) {
        if let fleetor_core::task::ChainEntry::Receipt { status, .. } = &line.entry {
            receipts += 1;
            receipts_passed += u32::from(status == "exit 0");
            *by_pane.entry(line.from.to_string()).or_default() += 1;
        }
    }
    let mut out = Trace {
        workers: Vec::new(),
        integration: None,
        commits: None,
        receipts_passed,
        receipts,
        into: None,
        into_tip: None,
        into_at_ms: None,
    };
    let fleet = fleet_of(runs_dir, id).ok().filter(|f| f.clone.is_dir());
    let mut branches: Vec<(String, String)> = Vec::new();
    if let Some(f) = &fleet {
        let prefix = f.branch.trim_end_matches("/integration");
        let refs = git(
            &f.clone,
            &[
                "for-each-ref",
                "--format=%(refname:short)",
                &format!("refs/heads/{prefix}/worker-*"),
            ],
        )
        .unwrap_or_default();
        for b in refs.lines() {
            if let Some(pane) = b.rsplit('/').next() {
                by_pane.entry(pane.to_string()).or_default();
                branches.push((pane.to_string(), b.to_string()));
            }
        }
        out.integration = Some(f.branch.clone());
        out.into = git(&f.folder, &["symbolic-ref", "--short", "HEAD"]);
        out.into_tip = git(&f.folder, &["rev-parse", "HEAD"]);
        out.into_at_ms = git(&f.folder, &["log", "-1", "--format=%ct", "HEAD"])
            .and_then(|t| t.parse::<i64>().ok())
            .map(|s| s * 1000);
    }
    let alt_objects = fleet.as_ref().and_then(|f| objects(&f.folder));
    let base = out.into_tip.clone();
    let count = |branch: &str| -> Option<u32> {
        let (f, objs, base) = (fleet.as_ref()?, alt_objects.as_deref()?, base.as_deref()?);
        ahead(f, base, branch, &[("GIT_ALTERNATE_OBJECT_DIRECTORIES", objs)])
    };
    out.commits = out.integration.as_deref().and_then(count);
    out.workers = by_pane
        .into_iter()
        .filter(|(pane, _)| pane.starts_with("worker-"))
        .map(|(pane, receipts)| {
            let commits = branches.iter().find(|(p, _)| *p == pane).and_then(|(_, b)| count(b));
            WorkerTrace { pane, commits, receipts }
        })
        .collect();
    out.workers
        .sort_by_key(|w| w.pane.trim_start_matches("worker-").parse::<u32>().unwrap_or(u32::MAX));
    Ok(out)
}

/// The operator's press: assess again, refuse unless it is what the bar showed,
/// fetch the integration tip and check it, then merge. A failed merge is undone.
pub fn land(runs_dir: &Path, scratch: &Path, id: &str, seen: &Seen) -> LandState {
    let f = match fleet_of(runs_dir, id) {
        Ok(f) => f,
        Err(why) => return LandState::Unavailable { why },
    };
    let state = assess(&f, scratch);
    let LandState::Ready { from, from_tip, into, into_tip, commits, .. } = state else {
        return state;
    };
    if into != seen.into {
        return refused(format!(
            "Your folder is on {into} now, not {}. Check again to land into {into}.",
            seen.into
        ));
    }
    if into_tip != seen.into_tip {
        return refused(format!(
            "{into} moved from {} to {} since you read this. Check again to see what would land now.",
            short(&seen.into_tip),
            short(&into_tip)
        ));
    }
    if from_tip != seen.from_tip {
        return refused("The integration branch moved since you read this. Check again to see what would land now.");
    }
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
    let stderr = match git_env(
        &f.folder,
        &["merge", "--no-ff", "--no-edit", "-m", &message, &from_tip],
        &[],
    ) {
        Some((0, _, _)) => None,
        Some((_, _, err)) => Some(err),
        None => Some("git didn't run".to_string()),
    };
    if let Some(stderr) = stderr {
        let merging = || git(&f.folder, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_some();
        if merging() {
            let _ = git(&f.folder, &["merge", "--abort"]);
        }
        let restored = !merging()
            && git(&f.folder, &["rev-parse", "HEAD"]).as_deref() == Some(into_tip.as_str())
            && git(&f.folder, &["status", "--porcelain", "--untracked-files=no"]).as_deref()
                == Some("");
        let why = why_stopped(&stderr);
        return refused(if restored {
            format!("{why} Nothing changed: {into} is still at {}.", short(&into_tip))
        } else {
            format!(
                "{why} The merge couldn't be undone cleanly: run git merge --abort in {} and check {into} is at {}.",
                f.folder.display(),
                short(&into_tip)
            )
        });
    }
    let after = git(&f.folder, &["rev-parse", "HEAD"]).unwrap_or_default();
    let landed = runs::Landed {
        into,
        before: into_tip,
        after,
        commits: commits.len() as u32,
        at_ms: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64),
    };
    // The merge has committed; a record that fails to write loses only Home's line.
    if let Ok(dir) = runs::run_dir(runs_dir, id) {
        let _ = runs::write_landed(&dir, &landed);
    }
    LandState::Landed {
        into: landed.into,
        before: landed.before,
        after: landed.after,
        commits: landed.commits,
    }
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

    fn branch(folder: &Path, sessions: &str) -> String {
        crate::placement::integration_branch(folder, &SessionsId::new(sessions))
    }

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
        sh(&clone, &["checkout", "-qb", &branch(&folder, "s1")]);
        commit(&clone, "b.txt", "fleet\n");
        let runs = root.join("runs");
        archive(&runs, "2026-12-23T10-00-00Z", &folder, &clone, "s1");
        (runs, folder, root.join("scratch"))
    }

    fn archive(runs: &Path, id: &str, folder: &Path, clone: &Path, sessions: &str) {
        let dir = empty_run(runs, id);
        // The shape runs.rs archives: target, clone and sessions, no branch.
        let m = serde_json::json!({ "run": { "target": folder, "clone": clone, "sessions": sessions } });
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

    fn seen(runs: &Path, scratch: &Path) -> Seen {
        match preview(runs, scratch, ID) {
            LandState::Ready { into, into_tip, from_tip, .. } => Seen { into, into_tip, from_tip },
            other => panic!("not ready: {other:?}"),
        }
    }

    /// Read the bar, then press it.
    fn press(runs: &Path, scratch: &Path) -> LandState {
        let seen = seen(runs, scratch);
        land(runs, scratch, ID, &seen)
    }

    fn unchanged(folder: &Path, head: &str) {
        assert_eq!(sh(folder, &["rev-parse", "HEAD"]), head, "HEAD moved");
        assert!(!folder.join(".git/MERGE_HEAD").exists(), "left mid-merge");
        assert_eq!(
            sh(folder, &["status", "--porcelain", "--untracked-files=no"]),
            "",
            "left changes"
        );
    }

    fn hook(folder: &Path, name: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = folder.join(".git/hooks").join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn refusal(state: LandState) -> String {
        match state {
            LandState::Refused { why, .. } => why,
            other => panic!("not refused: {other:?}"),
        }
    }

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
        match press(&runs, &scratch) {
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
        match preview(&runs, &scratch, ID) {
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
            matches!(preview(&runs, &scratch, ID), LandState::Refused { why, .. } if why.contains("uncommitted"))
        );
        sh(&folder, &["checkout", "-q", "--", "a.txt"]);
        sh(&folder, &["checkout", "-q", "--detach"]);
        assert!(
            matches!(preview(&runs, &scratch, ID), LandState::Refused { why, .. } if why.contains("detached"))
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

    #[test]
    fn a_rejecting_hook_is_reported_and_the_merge_undone() {
        let (runs, folder, scratch) = setup("hook");
        let head = sh(&folder, &["rev-parse", "HEAD"]);
        hook(&folder, "pre-merge-commit", "echo 'lint failed in b.txt' >&2; exit 1");
        let why = refusal(press(&runs, &scratch));
        assert!(
            why.contains("hook")
                && why.contains("lint failed in b.txt")
                && why.contains("Nothing changed"),
            "{why}"
        );
        unchanged(&folder, &head);
        std::fs::remove_file(folder.join(".git/hooks/pre-merge-commit")).unwrap();
        hook(&folder, "commit-msg", "echo 'needs a ticket id' >&2; exit 1");
        let why = refusal(press(&runs, &scratch));
        assert!(why.contains("needs a ticket id"), "{why}");
        unchanged(&folder, &head);
    }

    #[test]
    fn a_passing_hook_runs_and_the_land_goes_through() {
        let (runs, folder, scratch) = setup("hook-ok");
        hook(&folder, "pre-merge-commit", "touch .git/hook-ran");
        let state = press(&runs, &scratch);
        assert!(matches!(state, LandState::Landed { .. }), "{state:?}");
        assert!(folder.join(".git/hook-ran").exists());
    }

    #[test]
    fn signing_that_fails_is_reported_and_signing_that_works_signs_the_merge() {
        let (runs, folder, scratch) = setup("sign");
        let head = sh(&folder, &["rev-parse", "HEAD"]);
        sh(&folder, &["config", "commit.gpgsign", "true"]);
        sh(&folder, &["config", "gpg.program", "false"]);
        let why = refusal(press(&runs, &scratch));
        assert!(why.contains("couldn't sign") && why.contains("Nothing changed"), "{why}");
        unchanged(&folder, &head);

        let key = folder.parent().unwrap().join("key");
        let ok = Command::new("ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-f"])
            .arg(&key)
            .status()
            .unwrap();
        assert!(ok.success());
        sh(&folder, &["config", "--unset", "gpg.program"]);
        sh(&folder, &["config", "gpg.format", "ssh"]);
        sh(&folder, &["config", "user.signingkey", key.with_extension("pub").to_str().unwrap()]);
        let LandState::Landed { after, .. } = press(&runs, &scratch) else { panic!("not landed") };
        assert!(sh(&folder, &["cat-file", "-p", &after]).contains("gpgsig"), "the merge is signed");
    }

    #[test]
    fn a_folder_that_merges_only_signed_commits_refuses_unsigned_fleet_work() {
        let (runs, folder, scratch) = setup("verify");
        let head = sh(&folder, &["rev-parse", "HEAD"]);
        sh(&folder, &["config", "merge.verifySignatures", "true"]);
        let why = refusal(press(&runs, &scratch));
        assert!(why.contains("verifySignatures") && why.contains("Nothing changed"), "{why}");
        unchanged(&folder, &head);
    }

    #[test]
    fn trunk_moving_after_the_read_is_refused_then_lands_on_a_fresh_read() {
        let (runs, folder, scratch) = setup("moved");
        let seen = seen(&runs, &scratch);
        commit(&folder, "c.txt", "operator\n");
        let head = sh(&folder, &["rev-parse", "HEAD"]);
        let why = refusal(land(&runs, &scratch, ID, &seen));
        assert!(why.contains("main moved from") && why.contains("Check again"), "{why}");
        unchanged(&folder, &head);
        let LandState::Landed { before, .. } = press(&runs, &scratch) else { panic!("not landed") };
        assert_eq!(before, head);
        assert!(folder.join("b.txt").exists() && folder.join("c.txt").exists());
    }

    #[test]
    fn a_branch_switch_or_a_moved_integration_tip_after_the_read_is_refused() {
        let (runs, folder, scratch) = setup("switched");
        let seen = seen(&runs, &scratch);
        sh(&folder, &["checkout", "-qb", "feature"]);
        let why = refusal(land(&runs, &scratch, ID, &seen));
        assert!(why.contains("on feature now, not main"), "{why}");
        sh(&folder, &["checkout", "-q", "main"]);
        commit(&folder.parent().unwrap().join("clone"), "d.txt", "more\n");
        let why = refusal(land(&runs, &scratch, ID, &seen));
        assert!(why.contains("integration branch moved"), "{why}");
        assert_eq!(sh(&folder, &["rev-parse", "HEAD"]), seen.into_tip);
    }

    #[test]
    fn a_file_in_the_folder_where_the_land_adds_one_is_refused_before_the_press() {
        let (runs, folder, scratch) = setup("untracked");
        std::fs::write(folder.join("b.txt"), "mine\n").unwrap();
        match preview(&runs, &scratch, ID) {
            LandState::Refused { why, paths, .. } => {
                assert!(why.contains("doesn't track"), "{why}");
                assert_eq!(paths, ["b.txt"]);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(std::fs::read_to_string(folder.join("b.txt")).unwrap(), "mine\n");
    }

    #[test]
    fn a_folder_already_mid_merge_is_refused_and_left_alone() {
        let (runs, folder, scratch) = setup("busy");
        sh(&folder, &["checkout", "-qb", "side"]);
        commit(&folder, "a.txt", "side\n");
        sh(&folder, &["checkout", "-q", "main"]);
        commit(&folder, "a.txt", "main\n");
        let _ = Command::new("git").arg("-C").arg(&folder).args(["merge", "side"]).output();
        assert!(folder.join(".git/MERGE_HEAD").exists());
        let why = refusal(preview(&runs, &scratch, ID));
        assert!(why.contains("middle of a merge"), "{why}");
        assert!(folder.join(".git/MERGE_HEAD").exists(), "the operator's merge is untouched");
    }

    /// The launch's own steps, not a hand-built manifest: placement makes the clone
    /// and the integration branch, the run is begun and rotated into an archive,
    /// and Land puts the fleet's commit on the operator's trunk.
    #[test]
    fn a_launched_run_lands_its_integration_commit_on_trunk() {
        use crate::placement::{ensure_fleet, ensure_project, Layout};
        use fleetor_core::Store as _;
        use fleetor_core::{event::FleetEvent, pane::PaneId};

        let root = scratch("launched");
        let target = root.join("project");
        std::fs::create_dir_all(&target).unwrap();
        sh(&target, &["init", "-q", "-b", "main"]);
        commit(&target, "a.txt", "base\n");
        let layout = Layout::under(root.join("state"));
        let shell = layout.shell();
        std::fs::create_dir_all(&shell).unwrap();
        let runs_dir = runs::runs_dir(layout.root());
        let id = runs::new_run_id(&shell, &runs_dir, 1_800_000_000_000);
        let sessions = SessionsId::new(id.clone());
        ensure_project(&layout, &target, None, true).unwrap();
        ensure_fleet(&layout, &target, &sessions).unwrap();
        let clone = layout.clone_root(&target);
        let integration = crate::placement::integration_branch(&target, &sessions);
        runs::begin_as(
            &shell,
            &id,
            1_800_000_000_000,
            &target,
            &sessions,
            None,
            Some((&clone, &integration)),
        );

        let work = layout.integration_worktree(&target, &sessions);
        commit(&work, "fleet.txt", "from the fleet\n");
        sh(&work, &["branch", &crate::placement::worker_branch(&target, &sessions, 1)]);
        let store = fleetor_db::SqliteStore::open(&shell.join("state.db")).unwrap();
        store
            .append_event(&FleetEvent::Message {
                id: fleetor_core::ids::new_id("msg"),
                from: PaneId::Orch,
                to: PaneId::Worker(1),
                body: "merged".into(),
                group: None,
                accepted: true,
                detail: None,
            })
            .unwrap();
        drop(store);
        runs::rotate(&shell, &runs_dir, 1_800_000_100_000);

        let id = runs::list(&runs_dir).first().expect("an archived run").id.clone();
        let receipt = |status: &str| fleetor_core::task::ChainLine {
            from: PaneId::Worker(1),
            at: 1_800_000_050_000,
            run: id.clone(),
            lineage: id.clone(),
            entry: fleetor_core::task::ChainEntry::Receipt {
                check: "cargo test".into(),
                status: status.into(),
                branch: None,
                commit: None,
                uncommitted: false,
                accepted: true,
                tail: None,
            },
        };
        let task = serde_json::json!({ "number": 1, "creator": "orch", "status": "done",
            "block": { "kind": "task", "outcome": "o", "technical": [], "vision": [] },
            "chain": [receipt("exit 1"), receipt("exit 0")] });
        std::fs::write(
            runs::run_dir(&runs_dir, &id).unwrap().join("tasks.json"),
            serde_json::json!({ "tasks": [task] }).to_string(),
        )
        .unwrap();
        let t = trace(&runs_dir, &id).unwrap();
        assert_eq!(
            t.workers,
            vec![WorkerTrace { pane: "worker-1".into(), commits: Some(1), receipts: 2 }]
        );
        assert_eq!((t.commits, t.receipts, t.receipts_passed), (Some(1), 2, 1));
        assert_eq!(t.into.as_deref(), Some("main"));
        assert_eq!(t.into_tip, Some(sh(&target, &["rev-parse", "HEAD"])));

        let scratch = root.join("scratch");
        let seen = match preview(&runs_dir, &scratch, &id) {
            LandState::Ready { into, into_tip, from_tip, commits, .. } => {
                assert_eq!(commits.len(), 1);
                Seen { into, into_tip, from_tip }
            }
            other => panic!("{other:?}"),
        };
        let LandState::Landed { after, .. } = land(&runs_dir, &scratch, &id, &seen) else {
            panic!("not landed")
        };
        let record = runs::list(&runs_dir).into_iter().find(|r| r.id == id).unwrap();
        let landed = record.landed.expect("a landed record");
        assert_eq!(
            (landed.after.as_str(), landed.commits, landed.into.as_str()),
            (after.as_str(), 1, "main")
        );
        assert_eq!(std::fs::read_to_string(target.join("fleet.txt")).unwrap(), "from the fleet\n");
        assert_eq!(
            sh(&target, &["log", "-1", "--format=%s"]),
            format!("Land {integration} from run {id}")
        );
    }
}
