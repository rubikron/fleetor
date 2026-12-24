//! Reads an archived run for the after-run review (WP-45, D-403). Reads the archive
//! and git only; nothing here starts or messages an agent (D-110).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use fleetor_core::event::FleetEvent;
use fleetor_core::pane::PaneId;
use fleetor_core::review::{self, review, Input, Review};
use fleetor_core::scoreboard::{parse_attention_line, AttentionLine};
use fleetor_core::task::{ChainEntry, TaskRecord};

use crate::runs;

const NEEDS_YOU: &str = "needs-you.jsonl";

fn tasks_of(dir: &Path) -> Result<Vec<TaskRecord>, String> {
    let Ok(text) = std::fs::read_to_string(dir.join("tasks.json")) else { return Ok(Vec::new()) };
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("tasks.json: {e}"))?;
    serde_json::from_value(v.get("tasks").cloned().unwrap_or_default())
        .map_err(|e| format!("tasks.json: {e}"))
}

fn lines_of(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .map(|t| t.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

fn resolved(lines: &[String]) -> u32 {
    lines
        .iter()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter(|v| v.get("event").and_then(|e| e.as_str()) == Some("resolved"))
        .count() as u32
}

/// The log's events that belong to `id` rather than to a run it was reopened from.
fn own_events(runs_dir: &Path, id: &str) -> Result<Vec<(i64, FleetEvent)>, String> {
    let chain = runs::lineage_runs(runs_dir, id);
    let before =
        chain.iter().position(|r| r == id).and_then(|i| i.checked_sub(1)).map(|i| &chain[i]);
    let after = match before {
        Some(prev) => runs::events(runs_dir, prev, 0)?.last().map_or(0, |(seq, _)| *seq),
        None => 0,
    };
    runs::events(runs_dir, id, after)
}

fn git(repo: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Files each seat's last receipt commit changed since it left HEAD. `None` when
/// git can't answer for every seat with a commit.
fn files_by_seat(
    repo: &Path,
    tasks: &[TaskRecord],
    runs: &[String],
) -> Option<Vec<(PaneId, Vec<String>)>> {
    let mut last: BTreeMap<PaneId, String> = BTreeMap::new();
    for t in tasks {
        for l in t.chain.iter().filter(|l| runs.contains(&l.run)) {
            if let ChainEntry::Receipt { commit: Some(c), .. } = &l.entry {
                last.insert(l.from, c.clone());
            }
        }
    }
    let mut out = Vec::new();
    for (pane, commit) in last {
        let base = git(repo, &["merge-base", "HEAD", &commit])?;
        let names = git(repo, &["diff", "--name-only", &base, &commit])?;
        out.push((pane, names.lines().map(str::to_string).collect()));
    }
    Some(out)
}

/// The repo a run's commits live in: its clone (D-362), else its target.
fn repo_of(manifest: &serde_json::Value) -> Option<PathBuf> {
    let run = manifest.get("run")?;
    run.get("clone").or_else(|| run.get("target"))?.as_str().map(PathBuf::from)
}

/// The sittings a review covers: a reopened goal's newest sitting covers its
/// whole lineage, oldest first; any other run covers itself (D-407).
fn sittings(runs_dir: &Path, id: &str) -> Vec<String> {
    let chain = runs::lineage_runs(runs_dir, id);
    if chain.len() > 1 && runs::reopened_as(runs_dir, id).is_none() {
        chain
    } else {
        vec![id.to_string()]
    }
}

/// Each task once, as the newest sitting that archived it has it.
fn merged_tasks(dirs: &[PathBuf]) -> Result<Vec<TaskRecord>, String> {
    let mut by_number: BTreeMap<u64, TaskRecord> = BTreeMap::new();
    for dir in dirs {
        for t in tasks_of(dir)? {
            by_number.insert(t.number, t);
        }
    }
    Ok(by_number.into_values().collect())
}

/// The sittings a review covers and each task once across them.
pub(crate) fn covered_tasks(
    runs_dir: &Path,
    id: &str,
) -> Result<(Vec<String>, Vec<TaskRecord>), String> {
    let covered = sittings(runs_dir, id);
    let dirs = covered.iter().map(|r| runs::run_dir(runs_dir, r)).collect::<Result<Vec<_>, _>>()?;
    Ok((covered, merged_tasks(&dirs)?))
}

pub fn archived_review(runs_dir: &Path, id: &str) -> Result<Review, String> {
    let dir = runs::run_dir(runs_dir, id)?;
    let covered = sittings(runs_dir, id);
    let dirs = covered.iter().map(|r| runs::run_dir(runs_dir, r)).collect::<Result<Vec<_>, _>>()?;
    let tasks = merged_tasks(&dirs)?;
    // A reopened run's log opens as a copy of its parent's (R1), so its whole log
    // is the lineage's.
    let log =
        if covered.len() > 1 { runs::events(runs_dir, id, 0)? } else { own_events(runs_dir, id)? };
    let operator_messages = log
        .iter()
        .filter(|(_, e)| {
            matches!(e, FleetEvent::Message { from, to, accepted: true, .. } if from.is_operator() && !to.is_operator())
        })
        .count() as u32;
    let attention: Vec<AttentionLine> = dirs
        .iter()
        .flat_map(|d| lines_of(&d.join(crate::attention_record::FILE)))
        .filter_map(|l| parse_attention_line(&l))
        .collect();
    let chain_end = tasks
        .iter()
        .flat_map(|t| t.chain.iter().filter(|l| covered.contains(&l.run)).map(|l| l.at))
        .max();
    let ended_ms = attention.iter().map(|a| a.ts).chain(chain_end).max().unwrap_or(0);
    let files = runs::manifest_of(&dir)
        .and_then(|m| repo_of(&m))
        .and_then(|repo| files_by_seat(&repo, &tasks, &covered));
    let order = runs::events(runs_dir, id, 0)
        .ok()
        .and_then(|all| review::order_of(&fleetor_core::order::fold(all.iter().map(|(_, e)| e))));
    let resolved_needs_you = dirs.iter().map(|d| resolved(&lines_of(&d.join(NEEDS_YOU)))).sum();
    Ok(review(&Input {
        run: id,
        sittings: &covered,
        ended_ms,
        tasks: &tasks,
        order: order.as_ref(),
        attention: &attention,
        operator_messages,
        resolved_needs_you,
        files: files.as_deref(),
    }))
}

/// The review with the archive's own facts for the sheet's head line (D-405).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReviewView {
    #[serde(flatten)]
    pub review: fleetor_core::review::Review,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
    /// Panes the run placed, orch included.
    pub seats: u32,
    pub sittings: u32,
}

pub fn archived_view(runs_dir: &Path, id: &str) -> Result<ReviewView, String> {
    let review = archived_review(runs_dir, id)?;
    let covered = sittings(runs_dir, id);
    let manifest_of = |r: &str| runs::run_dir(runs_dir, r).ok().and_then(|d| runs::manifest_of(&d));
    let ms = |m: &Option<serde_json::Value>, key: &str| {
        m.as_ref().and_then(|m| m.get("run")?.get(key)?.as_i64())
    };
    let own = manifest_of(id);
    let seats =
        own.as_ref().and_then(|m| m.get("panes")?.as_object().map(|p| p.len() as u32)).unwrap_or(0);
    Ok(ReviewView {
        review,
        started_ms: ms(&own, "started_ms"),
        ended_ms: ms(&own, "ended_ms"),
        seats,
        sittings: covered.len() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fleetor_core::review::Outcome;
    use fleetor_core::task::{ChainLine, Kind, TaskBlock, TaskStatus};
    use fleetor_core::Store;
    use fleetor_db::SqliteStore;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-review-{}-{name}-{}",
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

    /// A target with two worker branches that both change `shared.rs`.
    fn target(dir: &Path) -> (String, String) {
        sh(dir, &["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("shared.rs"), "a\n").unwrap();
        sh(dir, &["add", "-A"]);
        sh(dir, &["commit", "-qm", "base"]);
        let mut tips = Vec::new();
        for (branch, own) in [("w1", "one.rs"), ("w2", "two.rs")] {
            sh(dir, &["checkout", "-qb", branch, "main"]);
            std::fs::write(dir.join("shared.rs"), format!("{branch}\n")).unwrap();
            std::fs::write(dir.join(own), "x\n").unwrap();
            sh(dir, &["add", "-A"]);
            sh(dir, &["commit", "-qm", branch]);
            tips.push(sh(dir, &["rev-parse", "HEAD"]));
        }
        sh(dir, &["checkout", "-q", "main"]);
        (tips[0].clone(), tips[1].clone())
    }

    fn message(from: PaneId, to: PaneId) -> FleetEvent {
        FleetEvent::Message {
            id: fleetor_core::ids::new_id("m"),
            from,
            to,
            body: "b".into(),
            group: None,
            accepted: true,
            detail: None,
        }
    }

    fn archive(
        runs: &Path,
        id: &str,
        parent: Option<&str>,
        target: &Path,
        operator_messages: usize,
    ) {
        let dir = runs.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        if let Some(p) = parent {
            std::fs::copy(runs.join(p).join("state.db"), dir.join("state.db")).unwrap();
        }
        let store = SqliteStore::open(&dir.join("state.db")).unwrap();
        for _ in 0..operator_messages {
            store.append_event(&message(PaneId::Operator, PaneId::Orch)).unwrap();
        }
        store.append_event(&message(PaneId::Orch, PaneId::Operator)).unwrap();
        drop(store);
        fleetor_db::archive::freeze(&dir.join("state.db")).unwrap();
        let manifest =
            serde_json::json!({ "run": { "sessions": "s1", "parent": parent, "target": target } });
        std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
    }

    fn record(
        number: u64,
        kind: Kind,
        parent: Option<u64>,
        status: TaskStatus,
        run: &str,
        entries: Vec<(PaneId, i64, ChainEntry)>,
    ) -> TaskRecord {
        let block = TaskBlock {
            kind,
            outcome: format!("outcome {number}"),
            technical: vec![],
            vision: vec![],
            owner: None,
            instructions: None,
            parent,
            converges_on: None,
            kill: None,
        };
        TaskRecord {
            number,
            block,
            creator: PaneId::Orch,
            status,
            owner: None,
            chain: entries
                .into_iter()
                .map(|(from, at, entry)| ChainLine {
                    from,
                    at,
                    run: run.into(),
                    lineage: "s1".into(),
                    entry,
                })
                .collect(),
        }
    }

    fn receipt(status: &str, commit: &str) -> ChainEntry {
        ChainEntry::Receipt {
            check: "cargo test".into(),
            status: status.into(),
            branch: None,
            commit: Some(commit.into()),
            uncommitted: false,
            accepted: true,
            tail: None,
        }
    }

    #[test]
    fn a_newest_sitting_reviews_its_lineage_and_an_older_one_itself() {
        let root = scratch("fixture");
        let repo = root.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let (c1, c2) = target(&repo);
        let runs = root.join("runs");
        archive(&runs, "a", None, &repo, 4);
        archive(&runs, "b", Some("a"), &repo, 2);
        let take = || ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None };
        let tasks = vec![
            record(
                1,
                Kind::Goal,
                None,
                TaskStatus::Done,
                "b",
                vec![(
                    PaneId::Orch,
                    0,
                    ChainEntry::Opened {
                        block: TaskBlock {
                            kind: Kind::Goal,
                            outcome: "outcome 1".into(),
                            technical: vec![],
                            vision: vec![],
                            owner: None,
                            instructions: None,
                            parent: None,
                            converges_on: None,
                            kill: None,
                        },
                    },
                )],
            ),
            record(
                2,
                Kind::Task,
                Some(1),
                TaskStatus::Done,
                "b",
                vec![
                    (PaneId::Worker(1), 1, take()),
                    (PaneId::Worker(1), 2, receipt("exit 0", &c1)),
                ],
            ),
            record(
                3,
                Kind::Task,
                Some(1),
                TaskStatus::Done,
                "b",
                vec![
                    (PaneId::Worker(2), 1, take()),
                    (PaneId::Worker(2), 3, receipt("exit 0", &c2)),
                ],
            ),
        ];
        std::fs::write(
            runs.join("b/tasks.json"),
            serde_json::json!({ "run": "b", "tasks": tasks }).to_string(),
        )
        .unwrap();
        std::fs::write(runs.join("b/needs-you.jsonl"), "{\"event\":\"resolved\",\"at\":5,\"key\":\"k\"}\n{\"event\":\"withdrawn\",\"at\":6,\"key\":\"j\"}\n").unwrap();

        let r = archived_review(&runs, "b").unwrap();
        assert_eq!(
            r.counts.interventions, 7,
            "the lineage: a's four messages, b's two, one resolved item"
        );
        assert_eq!(
            archived_review(&runs, "a").unwrap().counts.interventions,
            4,
            "a reviews itself"
        );
        assert_eq!(r.counts.duplicated_files, Some(1));
        assert!(r
            .findings
            .iter()
            .any(|f| f.text == "worker-1 and worker-2 both changed shared.rs."));
        assert_eq!(r.rows.len(), 1);
        assert_eq!(r.rows[0].outcome, Outcome::Passed);
        assert!(r.rows[0].lucky, "passed, but two seats changed the same file");
    }

    #[test]
    fn an_archived_order_is_read_from_the_log_and_its_blocks_matched_to_tasks() {
        use fleetor_core::order::{Block, OrderBody};
        let root = scratch("order");
        let runs = root.join("runs");
        archive(&runs, "a", None, &root.join("missing"), 1);
        let store = SqliteStore::open(&runs.join("a/state.db")).unwrap();
        let block = |o: &str| Block { outcome: o.into(), check: None, kill: None };
        let body = OrderBody {
            check: Some("cargo test".into()),
            blocks: vec![block("outcome 2"), block("outcome 9")],
            ..OrderBody::default()
        };
        store
            .append_event(&FleetEvent::OrderIntent {
                from: PaneId::Operator,
                at: 1,
                purpose: Some("p".into()),
                end_state: Some("e".into()),
            })
            .unwrap();
        store
            .append_event(&FleetEvent::OrderDrafted { draft: 1, from: PaneId::Orch, at: 2, body })
            .unwrap();
        store
            .append_event(&FleetEvent::OrderApproved { draft: 1, from: PaneId::Operator, at: 3 })
            .unwrap();
        drop(store);
        let tasks = vec![record(
            2,
            Kind::Task,
            None,
            TaskStatus::Done,
            "a",
            vec![(PaneId::Worker(1), 4, receipt("exit 0", "abc"))],
        )];
        std::fs::write(
            runs.join("a/tasks.json"),
            serde_json::json!({ "run": "a", "tasks": tasks }).to_string(),
        )
        .unwrap();

        let r = archived_review(&runs, "a").unwrap();
        let order = r.order.expect("the log holds an order");
        assert_eq!((order.purpose.as_str(), order.check.as_deref()), ("p", Some("cargo test")));
        let rows: Vec<(&str, Outcome)> =
            r.rows.iter().map(|r| (r.id.as_str(), r.outcome)).collect();
        assert_eq!(
            rows,
            [("check", Outcome::Passed), ("B1", Outcome::Passed), ("B2", Outcome::Gap)]
        );
        assert_eq!(r.counts.outside_the_order, Some(0));
    }

    #[test]
    fn a_run_whose_commits_git_cannot_find_says_not_measured() {
        let root = scratch("nogit");
        let runs = root.join("runs");
        archive(&runs, "a", None, &root.join("missing"), 0);
        let tasks = vec![record(
            2,
            Kind::Task,
            None,
            TaskStatus::Done,
            "a",
            vec![(PaneId::Worker(1), 2, receipt("exit 0", "deadbeef"))],
        )];
        std::fs::write(
            runs.join("a/tasks.json"),
            serde_json::json!({ "run": "a", "tasks": tasks }).to_string(),
        )
        .unwrap();
        assert_eq!(archived_review(&runs, "a").unwrap().counts.duplicated_files, None);
    }

    #[test]
    fn work_done_in_an_earlier_sitting_and_work_carried_open_both_count() {
        let root = scratch("carried");
        let repo = root.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let (c1, _) = target(&repo);
        let runs = root.join("runs");
        archive(&runs, "a", None, &repo, 0);
        archive(&runs, "b", Some("a"), &repo, 0);
        let take = || ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None };
        let done = record(
            1,
            Kind::Task,
            None,
            TaskStatus::Done,
            "a",
            vec![(PaneId::Worker(1), 1, take()), (PaneId::Worker(1), 2, receipt("exit 0", &c1))],
        );
        let open = record(
            2,
            Kind::Task,
            None,
            TaskStatus::InProgress,
            "a",
            vec![(PaneId::Worker(1), 3, take())],
        );
        let write = |run: &str, tasks: Vec<&TaskRecord>| {
            std::fs::write(
                runs.join(run).join("tasks.json"),
                serde_json::json!({ "run": run, "tasks": tasks }).to_string(),
            )
            .unwrap()
        };
        write("a", vec![&done, &open]);
        write("b", vec![&open]);

        let b = archived_review(&runs, "b").unwrap();
        assert_eq!(b.rows.len(), 2, "both tasks are rows: {:?}", b.rows);
        assert!(
            b.rows.iter().any(|r| r.tasks == [1] && r.outcome == Outcome::Passed),
            "{:?}",
            b.rows
        );
        assert_eq!(b.counts.never_closed, 1, "#2 is still open at the end of the lineage");
        let view = archived_view(&runs, "b").unwrap();
        assert_eq!(view.sittings, 2);
    }
}
