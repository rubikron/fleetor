//! The after-run review (WP-45, D-256, D-403): an archived run's order laid beside
//! what happened. Counts and facts only; nothing here grades (D-092, D-160).
//!
//! Pure: the shell reads the archive and git and hands this the pieces.

use crate::pane::PaneId;
use crate::scoreboard::AttentionLine;
use crate::task::{ChainEntry, Kind, TaskRecord, TaskStatus};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub const SILENT_MS: i64 = 20 * 60 * 1000;

/// The order's comparable fields, as S3's schema names them (D-340).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Order {
    pub purpose: String,
    pub end_state: String,
    pub check: Option<String>,
    pub shelved: bool,
    pub predicted: Option<String>,
    pub blocks: Vec<String>,
    pub amendments: Vec<String>,
}

/// The order the run's log folds to (S3's `order::fold`), or `None` when it had none.
pub fn order_of(view: &crate::order::OrderView) -> Option<Order> {
    use crate::order::{AmendmentStatus, OrderStatus};
    if view.status == OrderStatus::None {
        return None;
    }
    Some(Order {
        purpose: view.intent.purpose.clone().unwrap_or_default(),
        end_state: view.intent.end_state.clone().unwrap_or_default(),
        check: view.body.check.clone().filter(|c| !c.trim().is_empty()),
        shelved: view.status == OrderStatus::Shelved,
        predicted: view.body.predicted.clone(),
        blocks: view.body.blocks.iter().map(|b| b.outcome.clone()).collect(),
        amendments: view
            .amendments
            .iter()
            .filter(|a| a.status == AmendmentStatus::Accepted)
            .map(|a| format!("#{} {}", a.n, a.note))
            .collect(),
    })
}

pub struct Input<'a> {
    pub run: &'a str,
    /// Every sitting this review covers, oldest first; empty means `run` alone.
    /// The newest sitting of a reopened goal covers its whole lineage (D-407).
    pub sittings: &'a [String],
    pub ended_ms: i64,
    pub tasks: &'a [TaskRecord],
    pub order: Option<&'a Order>,
    pub attention: &'a [AttentionLine],
    /// Operator messages a seat accepted during the run.
    pub operator_messages: u32,
    /// `needs-you.jsonl` items the operator resolved.
    pub resolved_needs_you: u32,
    /// Files each seat's branch changed, when git could tell.
    pub files: Option<&'a [(PaneId, Vec<String>)]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReceiptFact {
    pub task: u64,
    pub check: String,
    pub status: String,
    pub commit: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Passed,
    Gap,
    NotRun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// `check`, `B1`, `G3` or `#12`.
    pub id: String,
    pub label: String,
    pub tasks: Vec<u64>,
    pub receipts: Vec<ReceiptFact>,
    /// Why there is no passing receipt, when there isn't.
    pub missing: Option<String>,
    pub outcome: Outcome,
    pub process: Vec<String>,
    pub lucky: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingKind {
    Rework,
    Interventions,
    NeverClosed,
    DuplicatedFiles,
    SilentSeat,
    NoReceipt,
    Moved,
    OutsideTheOrder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub kind: FindingKind,
    pub text: String,
    /// The standing order's starting prose; the operator edits it (D-404).
    pub template: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub rework: u32,
    pub interventions: u32,
    pub never_closed: u32,
    /// `None` when git could not say which files each seat changed.
    pub duplicated_files: Option<u32>,
    pub silent_seats: u32,
    pub no_receipt: u32,
    pub moved: u32,
    /// `None` without an order.
    pub outside_the_order: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Review {
    pub run: String,
    pub order: Option<Order>,
    pub rows: Vec<Row>,
    pub findings: Vec<Finding>,
    pub counts: Counts,
}

fn passed(status: &str) -> bool {
    status == "exit 0"
}

/// What one task's chain says, for this run.
#[derive(Default)]
struct Facts {
    receipts: Vec<ReceiptFact>,
    rework: u32,
    moved: u32,
    owners: Vec<(PaneId, i64, Option<i64>)>,
    /// orch tagged the task `integrated` (S2's merge mark).
    integrated: bool,
}

fn facts(task: &TaskRecord, runs: &[&str]) -> Facts {
    let mut f = Facts::default();
    let mut failed_before = false;
    let mut done = false;
    let mut owner: Option<(PaneId, i64)> = None;
    let close = |f: &mut Facts, owner: &mut Option<(PaneId, i64)>, at: i64| {
        if let Some((pane, from)) = owner.take() {
            f.owners.push((pane, from, Some(at)));
        }
    };
    for line in task.chain.iter().filter(|l| runs.contains(&l.run.as_str())) {
        match &line.entry {
            ChainEntry::Receipt { check, status, commit, .. } => {
                if passed(status) && failed_before {
                    f.rework += 1;
                }
                failed_before = !passed(status);
                f.receipts.push(ReceiptFact {
                    task: task.number,
                    check: check.clone(),
                    status: status.clone(),
                    commit: commit.clone(),
                });
            }
            ChainEntry::TakenUp { .. } => {
                if done {
                    f.rework += 1;
                    done = false;
                }
                if owner.as_ref().is_some_and(|(p, _)| *p != line.from) {
                    f.moved += 1;
                }
                close(&mut f, &mut owner, line.at);
                owner = Some((line.from, line.at));
            }
            ChainEntry::Commented { tags, .. } if tags.iter().any(|t| t == "integrated") => {
                f.integrated = true;
            }
            ChainEntry::Released { .. } => {
                f.moved += 1;
                close(&mut f, &mut owner, line.at);
            }
            ChainEntry::Status { status, .. } => {
                if done && matches!(status, TaskStatus::Planned | TaskStatus::InProgress) {
                    f.rework += 1;
                }
                done = *status == TaskStatus::Done;
                if *status != TaskStatus::InProgress {
                    close(&mut f, &mut owner, line.at);
                }
            }
            _ => {}
        }
    }
    if let Some((pane, from)) = owner {
        f.owners.push((pane, from, None));
    }
    f
}

fn opened_in(task: &TaskRecord, runs: &[&str]) -> bool {
    task.chain.iter().any(|l| runs.contains(&l.run.as_str()))
}

/// Spans each pane spent quiet, from its attention record.
fn quiet_spans(lines: &[AttentionLine], ended: i64) -> BTreeMap<String, Vec<(i64, i64)>> {
    let mut by_pane: BTreeMap<String, Vec<&AttentionLine>> = BTreeMap::new();
    for l in lines {
        by_pane.entry(l.pane.clone()).or_default().push(l);
    }
    let mut out = BTreeMap::new();
    for (pane, mut ls) in by_pane {
        ls.sort_by_key(|l| l.ts);
        let mut spans = Vec::new();
        for (i, l) in ls.iter().enumerate() {
            let end = ls.get(i + 1).map_or(ended, |n| n.ts);
            if matches!(l.word.as_deref(), Some("quiet") | None) && end > l.ts {
                spans.push((l.ts, end));
            }
        }
        out.insert(pane, spans);
    }
    out
}

fn overlap(a: (i64, i64), b: (i64, i64)) -> i64 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0)
}

fn minutes(ms: i64) -> i64 {
    (ms + 30_000) / 60_000
}

pub fn review(input: &Input) -> Review {
    let run = input.run;
    let runs: Vec<&str> = if input.sittings.is_empty() {
        vec![run]
    } else {
        input.sittings.iter().map(String::as_str).collect()
    };
    let tasks: Vec<&TaskRecord> = input.tasks.iter().filter(|t| opened_in(t, &runs)).collect();
    let work: Vec<&TaskRecord> =
        tasks.iter().copied().filter(|t| t.block.kind == Kind::Task).collect();
    let by_number: BTreeMap<u64, Facts> =
        work.iter().map(|t| (t.number, facts(t, &runs))).collect();
    let quiet = quiet_spans(input.attention, input.ended_ms);

    let mut findings = Vec::new();
    let mut counts = Counts::default();
    let mut flags: BTreeMap<u64, Vec<String>> = BTreeMap::new();

    for t in &work {
        let f = &by_number[&t.number];
        if f.rework > 0 {
            counts.rework += 1;
            let what = if f.rework == 1 {
                "1 rework round".to_string()
            } else {
                format!("{} rework rounds", f.rework)
            };
            flags.entry(t.number).or_default().push(what);
            findings.push(Finding {
                kind: FindingKind::Rework,
                text: format!(
                    "#{} needed {} after a failed check or a reopen.",
                    t.number,
                    plural(f.rework, "rework round")
                ),
                template: "Run the task's check before claiming it with fleet done.".into(),
            });
        }
        if f.moved > 0 {
            counts.moved += 1;
            flags.entry(t.number).or_default().push("moved between seats".into());
            findings.push(Finding {
                kind: FindingKind::Moved,
                text: format!("#{} moved between seats {}.", t.number, plural(f.moved, "time")),
                template: "A seat that hands a task on says where the work stands.".into(),
            });
        }
        let open = matches!(t.status, TaskStatus::Planned | TaskStatus::InProgress);
        if open {
            counts.never_closed += 1;
            flags.entry(t.number).or_default().push("never closed".into());
            findings.push(Finding {
                kind: FindingKind::NeverClosed,
                text: format!(
                    "#{} was still {} when the run ended.",
                    t.number,
                    t.status.as_str().replace('-', " ")
                ),
                template:
                    "Before the run ends, every open task is released or dropped with a note."
                        .into(),
            });
        }
        let last_passed = f.receipts.last().is_some_and(|r| passed(&r.status));
        if (t.status == TaskStatus::Done || f.integrated) && !last_passed {
            counts.no_receipt += 1;
            flags.entry(t.number).or_default().push("closed without a passing receipt".into());
            findings.push(Finding {
                kind: FindingKind::NoReceipt,
                text: format!(
                    "#{} was {} without a passing receipt.",
                    t.number,
                    if f.integrated { "integrated" } else { "closed" }
                ),
                template: "A task is done only when fleet done records its check passing.".into(),
            });
        }
        for (pane, from, to) in &f.owners {
            let held = (*from, to.unwrap_or(input.ended_ms));
            let longest = quiet
                .get(&pane.to_string())
                .into_iter()
                .flatten()
                .map(|s| overlap(*s, held))
                .max()
                .unwrap_or(0);
            if longest >= SILENT_MS {
                counts.silent_seats += 1;
                flags
                    .entry(t.number)
                    .or_default()
                    .push(format!("{pane} quiet {} m", minutes(longest)));
                findings.push(Finding {
                    kind: FindingKind::SilentSeat,
                    text: format!(
                        "{pane} was quiet for {} m while holding #{}.",
                        minutes(longest),
                        t.number
                    ),
                    template: "A seat holding a task that goes quiet for 20 m posts a status note."
                        .into(),
                });
            }
        }
    }

    if let Some(files) = input.files {
        let mut seen: BTreeMap<&str, BTreeSet<PaneId>> = BTreeMap::new();
        for (pane, list) in files {
            for file in list {
                seen.entry(file.as_str()).or_default().insert(*pane);
            }
        }
        let shared: Vec<(&str, Vec<PaneId>)> = seen
            .into_iter()
            .filter(|(_, panes)| panes.len() > 1)
            .map(|(f, p)| (f, p.into_iter().collect()))
            .collect();
        counts.duplicated_files = Some(shared.len() as u32);
        for (file, panes) in &shared {
            let names: Vec<String> = panes.iter().map(|p| p.to_string()).collect();
            findings.push(Finding {
                kind: FindingKind::DuplicatedFiles,
                text: format!("{} both changed {file}.", names.join(" and ")),
                template: format!(
                    "Only one seat at a time changes {file}; others ask its owner first."
                ),
            });
            for t in &work {
                let owner =
                    by_number[&t.number].owners.iter().map(|o| o.0).collect::<BTreeSet<_>>();
                if panes.iter().any(|p| owner.contains(p)) {
                    flags
                        .entry(t.number)
                        .or_default()
                        .push(format!("{file} also changed by another seat"));
                }
            }
        }
    }

    counts.interventions = input.operator_messages + input.resolved_needs_you;
    if counts.interventions > 0 {
        findings.push(Finding {
            kind: FindingKind::Interventions,
            text: format!("You stepped in {}.", plural(counts.interventions, "time")),
            template: "Say in the order what the fleet decides without asking you.".into(),
        });
    }

    let row_of = |id: String, label: String, members: Vec<u64>| -> Row {
        let receipts: Vec<ReceiptFact> = members
            .iter()
            .filter_map(|n| by_number.get(n))
            .flat_map(|f| f.receipts.last().cloned())
            .collect();
        let missing = members.iter().find_map(|n| {
            let t = work.iter().find(|t| t.number == *n)?;
            let last = by_number[n].receipts.last();
            match (t.status, last) {
                (TaskStatus::Dropped | TaskStatus::Removed, _) => None,
                (_, Some(r)) if passed(&r.status) => None,
                (_, Some(r)) => Some(format!("#{}'s last check ended {}.", n, r.status)),
                (TaskStatus::Done, None) => Some(format!("#{n} was closed with no receipt.")),
                (_, None) => Some(format!(
                    "#{} was still {} with no receipt.",
                    n,
                    t.status.as_str().replace('-', " ")
                )),
            }
        });
        let missing =
            if members.is_empty() { Some("No task carried this out.".into()) } else { missing };
        let outcome = if missing.is_none() { Outcome::Passed } else { Outcome::Gap };
        let mut process: Vec<String> =
            members.iter().flat_map(|n| flags.get(n).cloned().unwrap_or_default()).collect();
        process.dedup();
        let lucky = outcome == Outcome::Passed && !process.is_empty();
        Row { id, label, tasks: members, receipts, missing, outcome, process, lucky }
    };

    let mut rows = Vec::new();
    match input.order {
        Some(order) => {
            if let Some(check) = order.check.as_deref() {
                let ran: Vec<ReceiptFact> = by_number
                    .values()
                    .flat_map(|f| f.receipts.clone())
                    .filter(|r| r.check.trim() == check.trim())
                    .collect();
                let check_passed = ran.iter().any(|r| passed(&r.status));
                rows.push(Row {
                    id: "check".into(),
                    label: "The order's own check".into(),
                    tasks: ran.iter().map(|r| r.task).collect(),
                    missing: (!check_passed)
                        .then(|| "No receipt ran this exact command and passed.".to_string()),
                    receipts: ran,
                    outcome: if check_passed { Outcome::Passed } else { Outcome::NotRun },
                    process: Vec::new(),
                    lucky: false,
                });
            }
            let mut matched = BTreeSet::new();
            for (i, block) in order.blocks.iter().enumerate() {
                let members: Vec<u64> = work
                    .iter()
                    .filter(|t| t.block.outcome.trim() == block.trim())
                    .map(|t| t.number)
                    .collect();
                matched.extend(members.iter().copied());
                rows.push(row_of(format!("B{}", i + 1), block.clone(), members));
            }
            let outside: Vec<&&TaskRecord> =
                work.iter().filter(|t| !matched.contains(&t.number)).collect();
            counts.outside_the_order = Some(outside.len() as u32);
            for t in outside {
                findings.push(Finding {
                    kind: FindingKind::OutsideTheOrder,
                    text: format!(
                        "#{} \"{}\" matches no block in the order.",
                        t.number, t.block.outcome
                    ),
                    template: "Work outside the order is proposed as an amendment first.".into(),
                });
            }
        }
        None => {
            for g in tasks.iter().filter(|t| t.block.kind == Kind::Goal) {
                let members = work
                    .iter()
                    .filter(|t| t.block.parent == Some(g.number))
                    .map(|t| t.number)
                    .collect();
                rows.push(row_of(format!("G{}", g.number), g.block.outcome.clone(), members));
            }
            for t in work
                .iter()
                .filter(|t| t.block.parent.is_none_or(|p| !tasks.iter().any(|g| g.number == p)))
            {
                rows.push(row_of(
                    format!("#{}", t.number),
                    t.block.outcome.clone(),
                    vec![t.number],
                ));
            }
        }
    }

    findings.sort_by_key(|f| f.kind);
    Review { run: run.to_string(), order: input.order.cloned(), rows, findings, counts }
}

fn plural(n: u32, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::{ChainLine, TaskBlock};

    const RUN: &str = "r1";
    const MIN: i64 = 60_000;

    fn line(from: PaneId, at: i64, entry: ChainEntry) -> ChainLine {
        ChainLine { from, at, run: RUN.into(), lineage: RUN.into(), entry }
    }

    fn block(kind: Kind, outcome: &str, parent: Option<u64>) -> TaskBlock {
        TaskBlock {
            kind,
            outcome: outcome.into(),
            technical: vec![],
            vision: vec![],
            owner: None,
            instructions: None,
            parent,
            converges_on: None,
            kill: None,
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

    fn task(number: u64, b: TaskBlock, status: TaskStatus, chain: Vec<ChainLine>) -> TaskRecord {
        let mut chain = chain;
        chain.insert(0, line(PaneId::Orch, 0, ChainEntry::Opened { block: b.clone() }));
        TaskRecord { number, block: b, creator: PaneId::Orch, status, owner: None, chain }
    }

    fn fixture() -> Vec<TaskRecord> {
        let w1 = PaneId::Worker(1);
        let w2 = PaneId::Worker(2);
        vec![
            task(
                1,
                block(Kind::Goal, "parser accepts relaxed JSON", None),
                TaskStatus::Done,
                vec![],
            ),
            task(
                2,
                block(Kind::Task, "trailing commas parse", Some(1)),
                TaskStatus::Done,
                vec![
                    line(
                        w1,
                        MIN,
                        ChainEntry::TakenUp {
                            note: None,
                            files: vec![],
                            approach: None,
                            out: None,
                        },
                    ),
                    line(w1, 5 * MIN, receipt("exit 101", "aaa1")),
                    line(w1, 9 * MIN, receipt("exit 0", "aaa2")),
                    line(w1, 10 * MIN, ChainEntry::Status { status: TaskStatus::Done, note: None }),
                ],
            ),
            task(
                3,
                block(Kind::Task, "duplicate keys are reported", Some(1)),
                TaskStatus::InProgress,
                vec![line(
                    w2,
                    2 * MIN,
                    ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None },
                )],
            ),
            task(
                4,
                block(Kind::Task, "bump serde", None),
                TaskStatus::Done,
                vec![
                    line(
                        w2,
                        3 * MIN,
                        ChainEntry::TakenUp {
                            note: None,
                            files: vec![],
                            approach: None,
                            out: None,
                        },
                    ),
                    line(w2, 4 * MIN, ChainEntry::Status { status: TaskStatus::Done, note: None }),
                ],
            ),
        ]
    }

    fn attention() -> Vec<AttentionLine> {
        vec![
            AttentionLine { ts: 0, pane: "worker-2".into(), word: Some("working".into()) },
            AttentionLine { ts: 10 * MIN, pane: "worker-2".into(), word: Some("quiet".into()) },
            AttentionLine { ts: 0, pane: "worker-1".into(), word: Some("working".into()) },
        ]
    }

    fn input<'a>(
        tasks: &'a [TaskRecord],
        att: &'a [AttentionLine],
        order: Option<&'a Order>,
        files: Option<&'a [(PaneId, Vec<String>)]>,
    ) -> Input<'a> {
        Input {
            sittings: &[],
            run: RUN,
            ended_ms: 45 * MIN,
            tasks,
            order,
            attention: att,
            operator_messages: 1,
            resolved_needs_you: 1,
            files,
        }
    }

    #[test]
    fn without_an_order_goals_stand_in_and_orphan_tasks_get_rows() {
        let tasks = fixture();
        let att = attention();
        let r = review(&input(&tasks, &att, None, None));
        let ids: Vec<&str> = r.rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["G1", "#4"]);
        let goal = &r.rows[0];
        assert_eq!(goal.outcome, Outcome::Gap);
        assert_eq!(goal.missing.as_deref(), Some("#3 was still in progress with no receipt."));
        assert_eq!(r.rows[1].outcome, Outcome::Gap);
        assert_eq!(r.rows[1].missing.as_deref(), Some("#4 was closed with no receipt."));
        assert_eq!(r.counts.outside_the_order, None);
        assert_eq!(r.counts.duplicated_files, None);
    }

    #[test]
    fn counts_rework_silence_open_blocks_claims_and_interventions() {
        let tasks = fixture();
        let att = attention();
        let r = review(&input(&tasks, &att, None, None));
        assert_eq!(r.counts.rework, 1);
        assert_eq!(r.counts.silent_seats, 1);
        assert_eq!(r.counts.never_closed, 1);
        assert_eq!(r.counts.no_receipt, 1);
        assert_eq!(r.counts.interventions, 2);
        assert!(r
            .findings
            .iter()
            .any(|f| f.text == "worker-2 was quiet for 35 m while holding #3."));
    }

    #[test]
    fn an_order_matches_blocks_by_outcome_text_and_flags_a_lucky_pass() {
        let tasks = fixture();
        let att = attention();
        let order = Order {
            purpose: "p".into(),
            end_state: "e".into(),
            check: Some("cargo test --all".into()),
            shelved: false,
            predicted: None,
            blocks: vec!["trailing commas parse".into(), "duplicate keys are reported".into()],
            amendments: vec![],
        };
        let files: Vec<(PaneId, Vec<String>)> = vec![
            (PaneId::Worker(1), vec!["src/error.rs".into(), "src/lex.rs".into()]),
            (PaneId::Worker(2), vec!["src/error.rs".into()]),
        ];
        let r = review(&input(&tasks, &att, Some(&order), Some(&files)));
        let ids: Vec<&str> = r.rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["check", "B1", "B2"]);
        assert_eq!(r.rows[0].outcome, Outcome::NotRun);
        assert_eq!(r.rows[1].outcome, Outcome::Passed);
        assert!(r.rows[1].lucky, "{:?}", r.rows[1].process);
        assert_eq!(r.rows[2].outcome, Outcome::Gap);
        assert_eq!(r.counts.outside_the_order, Some(1));
        assert_eq!(r.counts.duplicated_files, Some(1));
        assert!(r
            .findings
            .iter()
            .any(|f| f.text == "worker-1 and worker-2 both changed src/error.rs."));
    }

    #[test]
    fn work_orch_integrated_without_a_passing_receipt_is_a_claim_without_one() {
        let w1 = PaneId::Worker(1);
        let tasks = vec![task(
            5,
            block(Kind::Task, "relative config paths", None),
            TaskStatus::InProgress,
            vec![
                line(
                    w1,
                    MIN,
                    ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None },
                ),
                line(w1, 2 * MIN, receipt("exit 1", "bbb1")),
                line(
                    PaneId::Orch,
                    3 * MIN,
                    ChainEntry::Commented {
                        text: "merged".into(),
                        tags: vec!["integrated".into()],
                    },
                ),
            ],
        )];
        let r = review(&input(&tasks, &[], None, None));
        assert_eq!(r.counts.no_receipt, 1);
        assert!(r
            .findings
            .iter()
            .any(|f| f.text == "#5 was integrated without a passing receipt."));
    }

    #[test]
    fn the_review_never_grades() {
        let tasks = fixture();
        let att = attention();
        let text = serde_json::to_string(&review(&input(&tasks, &att, None, None)))
            .unwrap()
            .to_lowercase();
        for word in ["score", "grade", "rank", "best", "winner"] {
            assert!(!text.contains(word), "{word}");
        }
    }
}
