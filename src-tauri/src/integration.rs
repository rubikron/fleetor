//! The Integration view's reads (WP-36, D-180): how each worker branch stands
//! against trunk and the integration branch. Reads git, writes nothing to the
//! target; the one scratch directory it creates is outside the repo.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

#[derive(Clone, Debug)]
pub struct ReceiptRef {
    pub branch: String,
    pub commit: String,
}

pub struct Query<'a> {
    pub target: &'a Path,
    pub scratch: &'a Path,
    pub integration_branch: &'a str,
    pub seats: Vec<(fleetor_core::pane::Slot, String)>,
    pub receipts: &'a [ReceiptRef],
    pub predict: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Prediction {
    Clean,
    Conflict { paths: Vec<String> },
    Unmeasured { why: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReceiptFact {
    pub commit: String,
    pub known: bool,
    pub at_tip: Option<bool>,
    pub in_integration: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BranchRow {
    pub slot: fleetor_core::pane::Slot,
    pub branch: String,
    pub exists: bool,
    pub tip: Option<String>,
    pub vs_trunk: Option<Counts>,
    pub vs_integration: Option<Counts>,
    pub in_integration: Option<bool>,
    pub receipt: Option<ReceiptFact>,
    pub prediction: Option<Prediction>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RefFact {
    pub name: String,
    pub tip: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct IntegrationSnapshot {
    pub git: bool,
    pub trunk: Option<RefFact>,
    pub detached: bool,
    pub trunk_fallback: bool,
    pub integration: Option<RefFact>,
    pub integration_vs_trunk: Option<Counts>,
    pub trunk_merge: Option<Prediction>,
    pub rows: Vec<BranchRow>,
}

fn run(repo: &Path, args: &[&str], envs: &[(&str, &Path)]) -> Option<(i32, String)> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args(args).env("GIT_OPTIONAL_LOCKS", "0");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().ok()?;
    Some((out.status.code()?, String::from_utf8_lossy(&out.stdout).into_owned()))
}

fn out(repo: &Path, args: &[&str]) -> Option<String> {
    run(repo, args, &[]).filter(|(code, _)| *code == 0).map(|(_, s)| s.trim().to_string())
}

fn commit_of(repo: &Path, name: &str) -> Option<String> {
    out(repo, &["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")])
}

fn branch_tip(repo: &Path, branch: &str) -> Option<String> {
    commit_of(repo, &format!("refs/heads/{branch}"))
}

fn is_ancestor(repo: &Path, a: &str, b: &str) -> Option<bool> {
    match run(repo, &["merge-base", "--is-ancestor", a, b], &[])?.0 {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

fn counts(repo: &Path, base: &str, tip: &str) -> Option<Counts> {
    let text = out(repo, &["rev-list", "--left-right", "--count", &format!("{base}...{tip}")])?;
    let mut it = text.split_whitespace().map(|n| n.parse::<u32>().ok());
    Some(Counts { behind: it.next()??, ahead: it.next()?? })
}

/// The trunk fact, whether HEAD is detached, and whether main/master stood in
/// for a HEAD that names no commit.
fn trunk(target: &Path) -> (Option<RefFact>, bool, bool) {
    let Some(name) = out(target, &["symbolic-ref", "--short", "HEAD"]) else {
        return (None, true, false);
    };
    if let Some(tip) = branch_tip(target, &name) {
        return (Some(RefFact { name, tip }), false, false);
    }
    let found = ["main", "master"]
        .iter()
        .find_map(|n| branch_tip(target, n).map(|tip| RefFact { name: n.to_string(), tip }));
    let fallback = found.is_some();
    (found, false, fallback)
}

fn hex(s: &str) -> bool {
    (4..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn predict(q: &Query, base_tip: &str, tip: &str) -> Prediction {
    let unmeasured = |why: &str| Prediction::Unmeasured { why: why.to_string() };
    let Some(common) = out(q.target, &["rev-parse", "--path-format=absolute", "--git-common-dir"])
    else {
        return unmeasured("git could not find the object store");
    };
    let objects = PathBuf::from(common).join("objects");
    let dir = q.scratch.join(format!("merge-tree-{}-{}", std::process::id(), nonce()));
    if std::fs::create_dir_all(&dir).is_err() {
        return unmeasured("no scratch directory");
    }
    let result = run(
        q.target,
        &["merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", base_tip, tip],
        &[("GIT_OBJECT_DIRECTORY", &dir), ("GIT_ALTERNATE_OBJECT_DIRECTORIES", &objects)],
    );
    let _ = std::fs::remove_dir_all(&dir);
    let Some((code, stdout)) = result else { return unmeasured("git merge-tree did not run") };
    let mut parts = stdout.split('\0');
    let tree = parts.next().unwrap_or("");
    if !matches!(code, 0 | 1) || !hex(tree) {
        return unmeasured("git merge-tree failed");
    }
    let paths: Vec<String> = parts.filter(|p| !p.is_empty()).map(str::to_string).collect();
    if code == 0 {
        Prediction::Clean
    } else {
        Prediction::Conflict { paths }
    }
}

fn nonce() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StageFact {
    pub commit: String,
    pub known: bool,
    pub in_integration: Option<bool>,
    pub in_trunk: Option<bool>,
    /// When the integration branch, and trunk, first held it, in epoch ms (D-499).
    pub integration_at: Option<i64>,
    pub trunk_at: Option<i64>,
}

/// Whether each receipt commit is an ancestor of the integration branch and of
/// trunk (D-201). A squash or rebase merge reads as not landed.
pub fn stage_facts(target: &Path, integration_branch: &str, commits: &[String]) -> Vec<StageFact> {
    if out(target, &["rev-parse", "--git-dir"]).is_none() {
        return Vec::new();
    }
    let int_tip = branch_tip(target, integration_branch);
    let trunk_ref = trunk(target).0;
    let trunk_name = trunk_ref.as_ref().map(|t| t.name.clone());
    let trunk_tip = trunk_ref.map(|t| t.tip);
    commits
        .iter()
        .filter(|c| hex(c))
        .map(|commit| {
            let full = commit_of(target, commit);
            let reach = |tip: &Option<String>| match (&full, tip) {
                (Some(f), Some(t)) => is_ancestor(target, f, t),
                _ => None,
            };
            let in_integration = reach(&int_tip);
            let in_trunk = reach(&trunk_tip);
            let arrived = |inside: Option<bool>, branch: Option<&str>| match (&full, branch) {
                (Some(f), Some(b)) if inside == Some(true) => arrived_at(target, f, b),
                _ => None,
            };
            StageFact {
                commit: commit.clone(),
                known: full.is_some(),
                in_integration,
                in_trunk,
                integration_at: arrived(in_integration, Some(integration_branch)),
                trunk_at: arrived(in_trunk, trunk_name.as_deref()),
            }
        })
        .collect()
}

/// The branch's first reflog entry that holds `commit`, else the commit's own date.
/// A branch only moves forward here, so the entries bisect.
fn arrived_at(target: &Path, commit: &str, branch: &str) -> Option<i64> {
    let log = out(
        target,
        &["log", "-g", "--date=unix", "--format=%H %gd", &format!("refs/heads/{branch}")],
    )
    .unwrap_or_default();
    let mut moves: Vec<(&str, i64)> = log
        .lines()
        .filter_map(|l| {
            let (tip, at) = l.split_once(' ')?;
            Some((tip, at.rsplit_once("@{")?.1.trim_end_matches('}').parse().ok()?))
        })
        .collect();
    moves.reverse();
    let first = moves.partition_point(|(tip, _)| is_ancestor(target, commit, tip) != Some(true));
    let seconds = match moves.get(first) {
        Some((_, at)) => *at,
        None => out(target, &["show", "-s", "--format=%ct", commit])?.trim().parse().ok()?,
    };
    Some(seconds * 1000)
}

pub fn snapshot(q: &Query) -> IntegrationSnapshot {
    if out(q.target, &["rev-parse", "--git-dir"]).is_none() {
        return IntegrationSnapshot {
            git: false,
            trunk: None,
            detached: false,
            trunk_fallback: false,
            integration: None,
            integration_vs_trunk: None,
            trunk_merge: None,
            rows: Vec::new(),
        };
    }
    let (trunk, detached, trunk_fallback) = trunk(q.target);
    let integration = branch_tip(q.target, q.integration_branch)
        .map(|tip| RefFact { name: q.integration_branch.to_string(), tip });

    let integration_vs_trunk = integration.as_ref().zip(trunk.as_ref()).and_then(|(i, t)| {
        counts(q.target, &format!("refs/heads/{}", t.name), &format!("refs/heads/{}", i.name))
    });
    let trunk_merge = match (q.predict, &integration, &trunk, &integration_vs_trunk) {
        (true, Some(i), Some(t), Some(c)) if c.ahead > 0 => Some(predict(q, &t.tip, &i.tip)),
        _ => None,
    };

    let mut rows = Vec::new();
    for (slot, branch) in &q.seats {
        let tip = branch_tip(q.target, branch);
        let receipt = q.receipts.iter().rev().find(|r| &r.branch == branch && hex(&r.commit));
        if tip.is_none() && receipt.is_none() {
            continue;
        }
        let ref_name = format!("refs/heads/{branch}");
        let int_tip = integration.as_ref().map(|i| i.tip.as_str());
        let in_integration =
            tip.as_deref().zip(int_tip).and_then(|(t, i)| is_ancestor(q.target, t, i));
        let receipt = receipt.map(|r| {
            let full = commit_of(q.target, &r.commit);
            ReceiptFact {
                commit: r.commit.clone(),
                known: full.is_some(),
                at_tip: full.as_ref().zip(tip.as_ref()).map(|(f, t)| f == t),
                in_integration: full
                    .as_deref()
                    .zip(int_tip)
                    .and_then(|(f, i)| is_ancestor(q.target, f, i)),
            }
        });
        let prediction = match (q.predict, tip.as_deref(), int_tip, in_integration) {
            (true, Some(t), Some(i), Some(false)) => Some(predict(q, i, t)),
            _ => None,
        };
        rows.push(BranchRow {
            slot: *slot,
            branch: branch.clone(),
            exists: tip.is_some(),
            vs_trunk: tip
                .as_ref()
                .and(trunk.as_ref())
                .and_then(|t| counts(q.target, &format!("refs/heads/{}", t.name), &ref_name)),
            vs_integration: tip
                .as_ref()
                .and(integration.as_ref())
                .and_then(|i| counts(q.target, &format!("refs/heads/{}", i.name), &ref_name)),
            tip,
            in_integration,
            receipt,
            prediction,
        });
    }
    IntegrationSnapshot {
        git: true,
        trunk,
        detached,
        trunk_fallback,
        integration,
        integration_vs_trunk,
        trunk_merge,
        rows,
    }
}
