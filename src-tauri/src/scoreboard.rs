//! The Scoreboard's reads (WP-34, D-160): archives, the task store and the live
//! stores in, [`fleetor_core::scoreboard`]'s counts out.
//!
//! Read-only and on demand. Nothing here is on the message path (Tier 1.4;
//! `tests/scoreboard_reads_nothing.rs`), nothing is persisted, and a read never
//! starts or wakes an agent (D-110).

use std::collections::HashMap;
use std::path::Path;

use fleetor_core::event::FleetEvent;
use fleetor_core::scoreboard::{tally, RunBound, Scoreboard};
use fleetor_core::task::TaskRecord;
use serde::Serialize;

use crate::runs;

#[derive(Debug, Clone, Serialize)]
pub struct RunMeta {
    pub id: String,
    pub started_ms: Option<i64>,
}

/// A file that could not be read. The view names it and keeps what did load.
#[derive(Debug, Clone, Serialize)]
pub struct ReadNote {
    pub run: String,
    pub what: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ScoreboardView {
    /// The newest run of the lineage (the History row's id).
    pub id: String,
    pub lineage: String,
    /// The fleet that is up, and this is its view.
    pub live: bool,
    pub runs: Vec<RunMeta>,
    pub board: Scoreboard,
    pub errors: Vec<ReadNote>,
}

fn last_seq(log: &[(i64, FleetEvent)]) -> i64 {
    log.last().map(|(seq, _)| *seq).unwrap_or(0)
}

/// Tasks an archive recorded, as the chain entries they were folded from. A task
/// touched by several runs of a lineage appears in each run's `tasks.json` with
/// its whole chain, so the longest copy is the complete one.
fn archived_chain(
    runs_dir: &Path,
    chain: &[String],
    errors: &mut Vec<ReadNote>,
) -> Vec<FleetEvent> {
    let mut best: HashMap<u64, TaskRecord> = HashMap::new();
    for run in chain {
        let Ok(dir) = runs::run_dir(runs_dir, run) else { continue };
        let file = dir.join("tasks.json");
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let parsed: Result<Vec<TaskRecord>, String> =
            serde_json::from_str::<serde_json::Value>(&text).map_err(|e| e.to_string()).and_then(
                |v| {
                    serde_json::from_value(v.get("tasks").cloned().unwrap_or_default())
                        .map_err(|e| e.to_string())
                },
            );
        match parsed {
            Ok(records) => {
                for record in records {
                    let longer =
                        best.get(&record.number).is_none_or(|b| record.chain.len() > b.chain.len());
                    if longer {
                        best.insert(record.number, record);
                    }
                }
            }
            Err(e) => errors.push(ReadNote {
                run: run.clone(),
                what: format!("tasks.json is unreadable ({e})"),
            }),
        }
    }
    into_events(best.into_values().collect())
}

fn into_events(records: Vec<TaskRecord>) -> Vec<FleetEvent> {
    let mut out = Vec::new();
    for record in records {
        for line in record.chain {
            out.push(FleetEvent::Chain {
                task: record.number,
                from: line.from,
                at: line.at,
                run: line.run,
                lineage: line.lineage,
                entry: line.entry,
            });
        }
    }
    out
}

/// Seats the log never named a harness for take it from the lineage's manifest.
fn fill_labels(runs_dir: &Path, id: &str, board: &mut Scoreboard) {
    let Some(panes) = runs::lineage_panes(runs_dir, id) else { return };
    for seat in &mut board.seats {
        if seat.harness.is_some() {
            continue;
        }
        let Some(rec) = panes.get(&seat.pane.to_string()) else { continue };
        seat.harness = rec.get("harness").and_then(|v| v.as_str()).map(str::to_string);
        seat.model = rec.get("model").and_then(|v| v.as_str()).map(str::to_string);
    }
}

/// The scoreboard of the lineage whose newest run is `id`, counted once however
/// many times it was reopened (D-160).
pub fn archived(runs_dir: &Path, id: &str) -> Result<ScoreboardView, String> {
    let chain = runs::lineage_runs(runs_dir, id);
    let lineage = runs::run_dir(runs_dir, id)
        .ok()
        .and_then(|dir| runs::manifest_of(&dir))
        .and_then(|m| m.get("run")?.get("sessions")?.as_str().map(str::to_string))
        .unwrap_or_else(|| chain.first().cloned().unwrap_or_default());

    let mut errors = Vec::new();
    let mut bounds = Vec::new();
    let mut metas = Vec::new();
    let mut newest: Option<Vec<(i64, FleetEvent)>> = None;
    for run in &chain {
        match runs::events(runs_dir, run, 0) {
            Ok(log) => {
                bounds.push(RunBound { run: run.clone(), last_seq: last_seq(&log) });
                metas.push(RunMeta { id: run.clone(), started_ms: None });
                newest = Some(log);
            }
            Err(e) => errors.push(ReadNote {
                run: run.clone(),
                what: format!("its log could not be read ({e})"),
            }),
        }
    }
    let log = newest.ok_or_else(|| format!("no run {id}"))?;
    let events = archived_chain(runs_dir, &chain, &mut errors);
    let mut board = tally(&log, &events, &lineage, &bounds);
    fill_labels(runs_dir, id, &mut board);
    Ok(ScoreboardView { id: id.to_string(), lineage, live: false, runs: metas, board, errors })
}

/// The live fleet's scoreboard from its two stores. A fleet reopened from an
/// archive carries its parent's log, so the parents' bounds keep the live run's
/// own count apart.
pub fn live(
    runs_dir: &Path,
    shell: &Path,
    run_id: &str,
    lineage: &str,
    log: &[(i64, FleetEvent)],
    chain: &[FleetEvent],
) -> ScoreboardView {
    let parents = runs::live_parent(shell)
        .map(|parent| runs::lineage_runs(runs_dir, &parent))
        .unwrap_or_default();
    let mut bounds = Vec::new();
    let mut metas = Vec::new();
    for run in parents {
        if let Ok(old) = runs::events(runs_dir, &run, 0) {
            bounds.push(RunBound { run: run.clone(), last_seq: last_seq(&old) });
            metas.push(RunMeta { id: run, started_ms: None });
        }
    }
    bounds.push(RunBound { run: run_id.to_string(), last_seq: i64::MAX });
    metas.push(RunMeta { id: run_id.to_string(), started_ms: None });
    let mut board = tally(log, chain, lineage, &bounds);
    fill_labels(runs_dir, run_id, &mut board);
    ScoreboardView {
        id: run_id.to_string(),
        lineage: lineage.to_string(),
        live: true,
        runs: metas,
        board,
        errors: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fleetor_core::pane::PaneId;
    use fleetor_core::task::{ChainEntry, ChainLine, Kind, TaskBlock, TaskStatus};
    use fleetor_core::Store;
    use fleetor_db::SqliteStore;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-scoreboard-{}-{name}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn command(to: PaneId) -> FleetEvent {
        FleetEvent::Command {
            id: fleetor_core::ids::new_id("cmd"),
            from: PaneId::Orch,
            to,
            command: "/clear".into(),
            why: "w".into(),
            accepted: true,
            detail: None,
        }
    }

    fn archive_run(runs: &Path, id: &str, parent: Option<&str>, sessions: &str, cmds: usize) {
        let dir = runs.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        if let Some(parent) = parent {
            std::fs::copy(runs.join(parent).join("state.db"), dir.join("state.db")).unwrap();
        }
        let store = SqliteStore::open(&dir.join("state.db")).unwrap();
        for _ in 0..cmds {
            store.append_event(&command(PaneId::Worker(1))).unwrap();
        }
        drop(store);
        fleetor_db::archive::freeze(&dir.join("state.db")).unwrap();
        let manifest = serde_json::json!({
            "run": { "sessions": sessions, "parent": parent },
            "panes": { "worker-1": { "harness": "claude-code", "model": "sonnet",
                                      "transcript_format": "claude-code-jsonl" } },
        });
        std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
    }

    fn task(
        number: u64,
        run: &str,
        lineage: &str,
        entries: Vec<(PaneId, ChainEntry)>,
    ) -> TaskRecord {
        let block = TaskBlock {
            kind: Kind::Task,
            outcome: "x".into(),
            technical: vec![],
            vision: vec!["v".into()],
            owner: None,
            instructions: None,
            parent: None,
            converges_on: None,
            reviewer: None,
        };
        TaskRecord {
            number,
            block,
            creator: PaneId::Orch,
            status: TaskStatus::Planned,
            owner: None,
            chain: entries
                .into_iter()
                .enumerate()
                .map(|(i, (from, entry))| ChainLine {
                    from,
                    at: i as i64,
                    run: run.into(),
                    lineage: lineage.into(),
                    entry,
                })
                .collect(),
        }
    }

    fn write_tasks(runs: &Path, id: &str, records: &[TaskRecord]) {
        let json = serde_json::json!({ "run": id, "tasks": records });
        std::fs::write(runs.join(id).join("tasks.json"), json.to_string()).unwrap();
    }

    /// A reopened run repeats its parent's log, so the lineage counts each
    /// command once and each run shows only what it added.
    #[test]
    fn a_lineage_counts_a_copied_log_once_and_splits_it_by_run() {
        let runs = scratch("lineage");
        archive_run(&runs, "a", None, "a", 3);
        archive_run(&runs, "b", Some("a"), "a", 2);
        let view = archived(&runs, "b").unwrap();
        let seat = view.board.seats.iter().find(|s| s.pane == PaneId::Worker(1)).unwrap();
        assert_eq!(seat.total.sent_clear, 5, "3 inherited by b, not counted twice, plus 2 new");
        assert_eq!(seat.runs.iter().map(|r| r.counts.sent_clear).collect::<Vec<_>>(), vec![3, 2]);
        assert_eq!(seat.harness.as_deref(), Some("claude-code"), "label from the manifest");
        assert_eq!(view.runs.len(), 2);
    }

    /// Tasks come from every run's `tasks.json`, the longest chain winning, and a
    /// bad file is named without blanking the view.
    #[test]
    fn tasks_merge_across_the_lineage_and_a_bad_file_is_named() {
        let runs = scratch("tasks");
        archive_run(&runs, "a", None, "a", 1);
        archive_run(&runs, "b", Some("a"), "a", 0);
        let w1 = PaneId::Worker(1);
        let first = task(1, "a", "a", vec![(w1, ChainEntry::TakenUp { note: None })]);
        let mut full = first.clone();
        full.chain.push(ChainLine {
            from: w1,
            at: 9,
            run: "b".into(),
            lineage: "a".into(),
            entry: ChainEntry::Receipt {
                check: "c".into(),
                status: "exit 0".into(),
                branch: None,
                commit: None,
                uncommitted: false,
                accepted: true,
                tail: None,
            },
        });
        write_tasks(&runs, "a", &[first]);
        write_tasks(&runs, "b", &[full]);
        let view = archived(&runs, "b").unwrap();
        let seat = view.board.seats.iter().find(|s| s.pane == w1).unwrap();
        assert_eq!(
            (seat.total.claimed, seat.total.receipts_ok, seat.total.receipt_only),
            (1, 1, 1)
        );
        assert_eq!(seat.runs[0].counts.claimed, 1);
        assert_eq!(seat.runs[1].counts.receipts_ok, 1);

        std::fs::write(runs.join("a").join("tasks.json"), "{ not json").unwrap();
        let view = archived(&runs, "b").unwrap();
        assert_eq!(view.errors.len(), 1);
        assert_eq!(view.errors[0].run, "a");
        assert_eq!(view.board.seats.iter().find(|s| s.pane == w1).unwrap().total.claimed, 1);
    }

    #[test]
    fn an_unknown_run_is_an_error_not_an_empty_board() {
        let runs = scratch("none");
        assert!(archived(&runs, "nope").is_err());
    }
}
