//! What Home's last-run card shows and what Continue seeds orch's draft with
//! (D-440, D-445). Read from the lineage's newest archived sitting; nothing here
//! reaches a pane.

use std::path::Path;

use fleetor_core::event::FleetEvent;
use fleetor_core::pane::PaneId;
use fleetor_core::task::{ChainEntry, Kind, TaskRecord, TaskStatus};
use serde::Serialize;

use crate::runs;

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct Counts {
    pub done: u32,
    pub open: u32,
    pub dropped: u32,
    pub receipts_passed: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OpenTask {
    pub number: u64,
    pub outcome: String,
    pub status: String,
    pub owner: Option<String>,
    /// The latest receipt's status, e.g. `exit 1`.
    pub last_receipt: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Seat {
    pub pane: String,
    pub harness: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunCard {
    pub id: String,
    pub label: String,
    /// The newest goal this lineage worked on; the order's intent once S3 lands.
    pub goal: Option<String>,
    pub target: Option<String>,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
    pub reopened: u32,
    /// orch's last message to the operator (D-445). No agent writes it for the card.
    pub handoff: Option<String>,
    pub counts: Counts,
    pub open_tasks: Vec<OpenTask>,
    pub seats: Vec<Seat>,
    /// The project's active standing orders: findings accepted in a review (D-404).
    /// Filled by [`findings`].
    pub findings: Vec<String>,
    pub cannot_reopen: Option<String>,
    /// The lineage's sittings, oldest first.
    pub sittings: Vec<Sitting>,
}

/// One sitting of a lineage, as Home's goal line draws it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Sitting {
    pub id: String,
    pub started_ms: Option<i64>,
    pub ended_ms: Option<i64>,
    /// The seats this sitting recorded.
    pub seats: Vec<String>,
    /// Tasks marked done during this sitting.
    pub accepted: Vec<String>,
    /// Tasks still open when it ended.
    pub left_open: Vec<String>,
    /// Commits its Land merged into the operator's branch (D-456).
    pub landed: Option<u32>,
}

/// The card for the lineage whose newest sitting is `id`.
pub fn card(runs_dir: &Path, id: &str) -> Result<RunCard, String> {
    let row = runs::list(runs_dir)
        .into_iter()
        .find(|r| r.id == id)
        .ok_or_else(|| format!("no row {id} in History"))?;
    let sittings = sittings(runs_dir, id);
    let tasks = lineage_tasks(runs_dir, &sittings);
    Ok(RunCard {
        id: row.id.clone(),
        label: row.label.clone(),
        goal: newest_goal(&tasks),
        target: row.target.clone(),
        started_ms: row.started_ms,
        ended_ms: row.ended_ms,
        reopened: row.reopened,
        handoff: handoff(runs_dir, id),
        counts: counts(&tasks, &sittings),
        open_tasks: open_tasks(&tasks),
        seats: runs::recorded_panes(runs_dir, id)
            .into_iter()
            .map(|(pane, rec)| Seat { pane, harness: rec.harness, model: rec.model })
            .collect(),
        findings: Vec::new(),
        cannot_reopen: row.cannot_reopen,
        sittings: sitting_lines(runs_dir, &sittings, &tasks),
    })
}

fn sitting_lines(runs_dir: &Path, ids: &[String], tasks: &[TaskRecord]) -> Vec<Sitting> {
    let records = runs::indexed(runs_dir);
    (0..ids.len())
        .rev()
        .map(|i| {
            let id = &ids[i];
            let record = records.get(id);
            let accepted = tasks
                .iter()
                .filter(|t| t.block.kind == Kind::Task)
                .filter(|t| {
                    t.chain.iter().any(|l| {
                        &l.run == id
                            && matches!(
                                l.entry,
                                ChainEntry::Status { status: TaskStatus::Done, .. }
                            )
                    })
                })
                .map(|t| t.block.outcome.clone())
                .collect();
            let left_open = lineage_tasks(runs_dir, &ids[i..])
                .into_iter()
                .filter(|t| t.block.kind == Kind::Task && is_open(t.status))
                .map(|t| t.block.outcome)
                .collect();
            let dir = runs::run_dir(runs_dir, id).ok();
            let seats = dir
                .as_deref()
                .and_then(runs::manifest_of)
                .and_then(|m| m.get("panes")?.as_object().map(|p| p.keys().cloned().collect()))
                .unwrap_or_default();
            let landed = dir.as_deref().and_then(runs::landed_of).map(|l| l.commits);
            Sitting {
                id: id.clone(),
                started_ms: record.and_then(|r| r.started_ms),
                ended_ms: record.and_then(|r| r.ended_ms),
                seats,
                accepted,
                left_open,
                landed,
            }
        })
        .collect()
}

/// The active standing orders of `target`, as Continue's draft lists them.
pub fn findings(layout: &crate::placement::Layout, target: Option<&Path>) -> Vec<String> {
    let Some(target) = target else { return Vec::new() };
    crate::standing_orders::active(layout, target)
        .into_iter()
        .map(|o| match o.check {
            Some(check) => format!("{} (check: {check})", o.text),
            None => o.text,
        })
        .collect()
}

/// Task counts for History's rows, one per listed id; an unreadable board counts nothing.
pub fn row_counts(runs_dir: &Path, ids: &[String]) -> std::collections::HashMap<String, Counts> {
    ids.iter()
        .map(|id| {
            let sittings = sittings(runs_dir, id);
            (id.clone(), counts(&lineage_tasks(runs_dir, &sittings), &sittings))
        })
        .collect()
}

/// `id` and every sitting it was reopened from, newest first (R1).
fn sittings(runs_dir: &Path, id: &str) -> Vec<String> {
    let mut out = vec![id.to_string()];
    while out.len() < 256 {
        let parent = runs::run_dir(runs_dir, out.last().expect("never empty"))
            .ok()
            .and_then(|dir| runs::manifest_of(&dir))
            .and_then(|m| m.get("run")?.get("parent")?.as_str().map(str::to_string));
        match parent {
            Some(p) if !out.contains(&p) => out.push(p),
            _ => break,
        }
    }
    out
}

/// The lineage's tasks. Each sitting archives only the tasks it touched, so the
/// newest sitting's copy of a task wins and older sittings fill in the rest.
fn lineage_tasks(runs_dir: &Path, sittings: &[String]) -> Vec<TaskRecord> {
    let mut by_number = std::collections::BTreeMap::new();
    for id in sittings.iter().rev() {
        for task in archived_tasks(runs_dir, id) {
            by_number.insert(task.number, task);
        }
    }
    by_number.into_values().collect()
}

fn archived_tasks(runs_dir: &Path, id: &str) -> Vec<TaskRecord> {
    let text = std::fs::read_to_string(runs_dir.join(id).join("tasks.json")).unwrap_or_default();
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|json| serde_json::from_value(json.get("tasks")?.clone()).ok())
        .unwrap_or_default()
}

fn handoff(runs_dir: &Path, id: &str) -> Option<String> {
    runs::events(runs_dir, id, 0).ok()?.into_iter().rev().find_map(|(_, event)| match event {
        FleetEvent::Message { from: PaneId::Orch, to: PaneId::Operator, body, .. } => Some(body),
        _ => None,
    })
}

fn newest_goal(tasks: &[TaskRecord]) -> Option<String> {
    tasks
        .iter()
        .filter(|t| t.block.kind == Kind::Goal && t.status != TaskStatus::Removed)
        .max_by_key(|t| t.chain.first().map(|l| l.at).unwrap_or(0))
        .map(|t| t.block.outcome.clone())
}

fn is_open(status: TaskStatus) -> bool {
    matches!(status, TaskStatus::Planned | TaskStatus::InProgress)
}

fn counts(tasks: &[TaskRecord], sittings: &[String]) -> Counts {
    let mut c = Counts::default();
    for t in tasks.iter().filter(|t| t.block.kind == Kind::Task) {
        match t.status {
            TaskStatus::Done => c.done += 1,
            TaskStatus::Dropped => c.dropped += 1,
            s if is_open(s) => c.open += 1,
            _ => {}
        }
        c.receipts_passed += t
            .chain
            .iter()
            .filter(|l| sittings.contains(&l.run))
            .filter(
                |l| matches!(&l.entry, ChainEntry::Receipt { status, .. } if status == "exit 0"),
            )
            .count() as u32;
    }
    c
}

fn open_tasks(tasks: &[TaskRecord]) -> Vec<OpenTask> {
    tasks
        .iter()
        .filter(|t| t.block.kind == Kind::Task && is_open(t.status))
        .map(|t| OpenTask {
            number: t.number,
            outcome: t.block.outcome.clone(),
            status: match t.status {
                TaskStatus::InProgress => "in progress",
                _ => "planned",
            }
            .into(),
            owner: t.owner.as_ref().map(|o| o.pane.to_string()),
            last_receipt: t.chain.iter().rev().find_map(|l| match &l.entry {
                ChainEntry::Receipt { status, .. } => Some(status.clone()),
                _ => None,
            }),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::SessionsId;
    use fleetor_core::task::{ChainLine, Owner, TaskBlock};
    use fleetor_core::Store;

    fn task(
        number: u64,
        kind: Kind,
        outcome: &str,
        status: TaskStatus,
        receipts: &[(&str, &str)],
    ) -> TaskRecord {
        let block = TaskBlock {
            kind,
            outcome: outcome.into(),
            technical: vec![],
            vision: vec![],
            owner: None,
            instructions: None,
            parent: None,
            converges_on: None,
            kill: None,
        };
        let line = |at, run: &str, entry| ChainLine {
            from: PaneId::Orch,
            at,
            run: run.into(),
            lineage: "l".into(),
            entry,
        };
        let mut chain =
            vec![line(number as i64, "run-1", ChainEntry::Opened { block: block.clone() })];
        for (run, status) in receipts {
            chain.push(line(
                100,
                run,
                ChainEntry::Receipt {
                    check: "cargo test".into(),
                    status: (*status).into(),
                    branch: None,
                    commit: None,
                    uncommitted: false,
                    accepted: true,
                    tail: None,
                },
            ));
        }
        TaskRecord {
            number,
            block,
            creator: PaneId::Orch,
            status,
            owner: (status == TaskStatus::InProgress).then(|| Owner {
                pane: PaneId::Worker(3),
                run: "run-1".into(),
                lineage: "l".into(),
            }),
            chain,
        }
    }

    /// D-445: the card's handoff is orch's last message to the operator, its
    /// goal the newest goal, and its counts and open tasks come from the
    /// sitting's `tasks.json`.
    #[test]
    fn the_card_reads_the_newest_sitting() {
        let root =
            std::env::temp_dir().join(format!("fleetor-card-{}", fleetor_core::ids::new_id("t")));
        let shell = root.join("_shell");
        std::fs::create_dir_all(&shell).unwrap();
        let runs_dir = runs::runs_dir(&root);
        let clone = Path::new("/tmp/clone");
        runs::begin_as(
            &shell,
            "run-1",
            1_800_000_000_000,
            Path::new("/tmp/parser"),
            &SessionsId::new("run-1"),
            None,
            Some((clone, "i")),
        );
        let store = fleetor_db::SqliteStore::open(&shell.join("state.db")).unwrap();
        for (from, to, body) in [
            (PaneId::Orch, PaneId::Operator, "an earlier note"),
            (PaneId::Orch, PaneId::Worker(1), "not to you"),
            (PaneId::Orch, PaneId::Operator, "#14 still fails; start there"),
            (PaneId::Worker(1), PaneId::Orch, "done"),
        ] {
            store
                .append_event(&FleetEvent::Message {
                    id: fleetor_core::ids::new_id("m"),
                    from,
                    to,
                    body: body.into(),
                    group: None,
                    accepted: true,
                    detail: None,
                })
                .unwrap();
        }
        drop(store);
        runs::rotate(&shell, &runs_dir, 0);
        let tasks = vec![
            task(10, Kind::Goal, "older goal", TaskStatus::Done, &[]),
            task(11, Kind::Goal, "config files load", TaskStatus::Planned, &[]),
            task(14, Kind::Task, "trailing commas", TaskStatus::InProgress, &[("run-1", "exit 1")]),
            task(
                15,
                Kind::Task,
                "error lines",
                TaskStatus::Done,
                &[("run-1", "exit 0"), ("run-0", "exit 0")],
            ),
            task(16, Kind::Task, "comments", TaskStatus::Planned, &[]),
            task(17, Kind::Task, "yaml", TaskStatus::Dropped, &[]),
        ];
        std::fs::write(
            runs_dir.join("run-1/tasks.json"),
            serde_json::json!({ "tasks": tasks }).to_string(),
        )
        .unwrap();

        let card = card(&runs_dir, "run-1").unwrap();

        assert_eq!(card.handoff.as_deref(), Some("#14 still fails; start there"));
        assert_eq!(card.goal.as_deref(), Some("config files load"));
        assert_eq!(card.counts, Counts { done: 1, open: 2, dropped: 1, receipts_passed: 1 });
        let rows = row_counts(&runs_dir, &[card.id.clone(), "gone".into()]);
        assert_eq!(rows[&card.id], card.counts, "History's row reads the same board");
        assert_eq!(rows["gone"], Counts::default());
        assert_eq!(card.open_tasks.len(), 2);
        let t14 = &card.open_tasks[0];
        assert_eq!(
            (t14.number, t14.owner.as_deref(), t14.last_receipt.as_deref()),
            (14, Some("worker-3"), Some("exit 1"))
        );
        assert_eq!(card.open_tasks[1].owner, None);
    }

    /// Continue's draft lists the project's active standing orders, with their checks.
    #[test]
    fn findings_are_the_projects_active_standing_orders() {
        let root = std::env::temp_dir()
            .join(format!("fleetor-findings-{}", fleetor_core::ids::new_id("t")));
        let target = root.join("repo");
        std::fs::create_dir_all(&target).unwrap();
        let layout = crate::placement::Layout::under(root.join("fleetor"));
        assert!(findings(&layout, None).is_empty());
        crate::standing_orders::add(&layout, &target, "Run the suite.", Some("cargo test"), "r1")
            .unwrap();
        let old = crate::standing_orders::add(&layout, &target, "Old rule.", None, "r1").unwrap();
        crate::standing_orders::add(&layout, &target, "Post a note.", None, "r2").unwrap();
        crate::standing_orders::retire(&layout, &target, &old.id).unwrap();
        assert_eq!(
            findings(&layout, Some(&target)),
            vec!["Run the suite. (check: cargo test)".to_string(), "Post a note.".to_string()]
        );
    }

    /// A reopened sitting archives only the tasks it touched, so the card reads the
    /// whole lineage: the newest copy of a task wins and older sittings fill in.
    #[test]
    fn a_reopened_sitting_counts_the_lineages_tasks() {
        let runs_dir = std::env::temp_dir()
            .join(format!("fleetor-lineage-{}", fleetor_core::ids::new_id("t")));
        let write = |id: &str, parent: Option<&str>, tasks: Vec<TaskRecord>| {
            let dir = runs_dir.join(id);
            std::fs::create_dir_all(&dir).unwrap();
            let run = match parent {
                Some(p) => serde_json::json!({ "run": { "parent": p } }),
                None => serde_json::json!({ "run": {} }),
            };
            std::fs::write(dir.join("manifest.json"), run.to_string()).unwrap();
            std::fs::write(dir.join("state.db"), "").unwrap();
            std::fs::write(
                dir.join("tasks.json"),
                serde_json::json!({ "tasks": tasks }).to_string(),
            )
            .unwrap();
        };
        write(
            "run-1",
            None,
            vec![
                task(1, Kind::Goal, "config files load", TaskStatus::Planned, &[]),
                task(2, Kind::Task, "trailing commas", TaskStatus::Planned, &[]),
                task(3, Kind::Task, "error lines", TaskStatus::Planned, &[]),
            ],
        );
        write("run-2", Some("run-1"), vec![]);
        let mut done =
            task(2, Kind::Task, "trailing commas", TaskStatus::Done, &[("run-3", "exit 0")]);
        done.chain.push(ChainLine {
            from: PaneId::Orch,
            at: 200,
            run: "run-3".into(),
            lineage: "l".into(),
            entry: ChainEntry::Status { status: TaskStatus::Done, note: None },
        });
        write("run-3", Some("run-2"), vec![done]);

        let sittings = sittings(&runs_dir, "run-3");
        assert_eq!(sittings, ["run-3", "run-2", "run-1"]);
        let tasks = lineage_tasks(&runs_dir, &sittings);
        assert_eq!(newest_goal(&tasks).as_deref(), Some("config files load"));
        assert_eq!(
            counts(&tasks, &sittings),
            Counts { done: 1, open: 1, dropped: 0, receipts_passed: 1 }
        );
        assert_eq!(
            row_counts(&runs_dir, &["run-2".into()])["run-2"].open,
            2,
            "an idle reopen still counts"
        );
        let landed = runs::Landed {
            into: "main".into(),
            before: "a".into(),
            after: "b".into(),
            commits: 4,
            at_ms: 0,
        };
        runs::write_landed(&runs_dir.join("run-1"), &landed).unwrap();
        let lines = sitting_lines(&runs_dir, &sittings, &tasks);
        assert_eq!((lines[0].landed, lines[2].landed), (Some(4), None));
        assert_eq!(
            lines.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(),
            ["run-1", "run-2", "run-3"]
        );
        assert!(lines[0].accepted.is_empty());
        assert_eq!(lines[0].left_open, ["trailing commas", "error lines"]);
        assert_eq!(lines[2].accepted, ["trailing commas"]);
        assert_eq!(lines[2].left_open, ["error lines"]);
    }
}
