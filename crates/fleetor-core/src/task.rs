//! Goals and tasks, kept per target repository (D-100).
//!
//! **A record, not a dispatcher.** Nothing reads a task to route, assign, wake
//! or block an agent, and taking a task up is not a lock. The permission rules
//! below check who is asking against the record's creator and owner; none of
//! them consults task state.
//!
//! Every [`FleetEvent::Chain`] is one entry in a task's chain. The record
//! itself is [`board`], a fold over those entries.

use crate::event::FleetEvent;
use crate::pane::PaneId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const TASK_STATUSES: [&str; 4] = ["planned", "in-progress", "done", "dropped"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskStatus {
    Planned,
    InProgress,
    Done,
    Dropped,
    /// Off the working board, chain kept. Set by `fleet task remove` only.
    Removed,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TaskStatus::Planned => "planned",
            TaskStatus::InProgress => "in-progress",
            TaskStatus::Done => "done",
            TaskStatus::Dropped => "dropped",
            TaskStatus::Removed => "removed",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "planned" => Ok(TaskStatus::Planned),
            "in-progress" => Ok(TaskStatus::InProgress),
            "done" => Ok(TaskStatus::Done),
            "dropped" => Ok(TaskStatus::Dropped),
            "removed" => Err("a task is removed with `fleet task remove <number> \"<reason>\"`, \
                              not with --status"
                .into()),
            other => Err(format!(
                "{other:?} is not a task status — use one of {}",
                TASK_STATUSES.join(", ")
            )),
        }
    }
}

impl std::fmt::Display for TaskStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Goal,
    Task,
}

/// What a goal or task says: the text its creator wrote and its links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskBlock {
    pub kind: Kind,
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub technical: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vision: Vec<String>,
    /// Set at open by runs before D-320; an owner now comes only from a claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<PaneId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    /// The goal this task belongs to, by number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub converges_on: Option<u64>,
    /// When to stop and report instead of pushing on (D-259).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kill: Option<String>,
}

impl TaskBlock {
    /// Only the outcome is required (D-320). Whether the parent exists is the
    /// hub's to answer.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: Kind,
        outcome: &str,
        technical: &[String],
        vision: &[String],
        instructions: Option<&str>,
        parent: Option<u64>,
        converges_on: Option<u64>,
        kill: Option<&str>,
    ) -> Result<Self, String> {
        let outcome = plain(outcome);
        if outcome.is_empty() {
            return Err("--outcome cannot be empty — say what this enables when it is done".into());
        }
        if kind == Kind::Goal && parent.is_some() {
            return Err("a goal has no parent — drop --parent, or drop --goal to open a task \
                        under that goal"
                .into());
        }
        Ok(Self {
            kind,
            outcome,
            technical: kept(technical),
            vision: kept(vision),
            owner: None,
            instructions: instructions.map(plain).filter(|text| !text.is_empty()),
            parent,
            converges_on,
            kill: kill.map(plain).filter(|text| !text.is_empty()),
        })
    }
}

/// One thing that happened to a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "entry", rename_all = "kebab-case")]
pub enum ChainEntry {
    Opened {
        block: TaskBlock,
    },
    /// A claim: the author becomes the owner. `fleet task take` adds the files
    /// it expects to touch and its backbrief (D-322); the latest claim wins.
    TakenUp {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        approach: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        out: Option<String>,
    },
    Status {
        status: TaskStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
    /// Leaves status and owner as they were. Tags are labels anyone may coin;
    /// nothing reads them to act (D-324).
    Commented {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
    },
    /// One field replaced whole. `old` and `new` are the field's full value
    /// before and after; the outcome is a one-item list.
    Edited {
        field: Field,
        old: Vec<String>,
        new: Vec<String>,
    },
    /// The owner's work handed on: the task returns to planned with no owner.
    Released {
        why: String,
        done: String,
        left: String,
        /// Branch and commit the work sits at.
        #[serde(rename = "where")]
        place: String,
        /// The owner, when someone else released for them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on_behalf_of: Option<PaneId>,
        /// The task's kill criterion tripped (D-259).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        killed: bool,
    },
    /// History: runs before D-253 named a reviewer. No longer written.
    ReviewerSet {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old: Option<PaneId>,
        new: PaneId,
    },
    /// History: a peer's verdict, before D-253. No longer written.
    Reviewed {
        met: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        /// Whether the author was the task's named reviewer.
        requested: bool,
    },
    /// Someone says this is not worth doing. It changes nothing else.
    Flagged {
        reason: String,
    },
    /// Taken off the working board; the status becomes `removed`.
    Removed {
        reason: String,
    },
    /// A removal undone: the status it had before comes back.
    Restored {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// The task was put under a goal.
    Attached {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        old: Option<u64>,
        new: u64,
    },
    /// orch's handoff, on the goal it closes.
    Handoff {
        built: String,
        evidence: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        open: Vec<String>,
        /// The goal's tasks still planned or in progress when it closed.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        open_tasks: Vec<u64>,
    },
    /// What `fleet done` ran and where. Facts only: it claims nothing about
    /// the criteria and changes neither status nor owner.
    Receipt {
        check: String,
        /// `exit 0`, `exit 101`, `killed by a signal`.
        status: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commit: Option<String>,
        #[serde(default)]
        uncommitted: bool,
        /// Whether orch's pane took the receipt message.
        accepted: bool,
        /// The check's last lines of output, ANSI stripped (D-122).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tail: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Field {
    Outcome,
    Technical,
    Vision,
}

impl Field {
    pub fn flag(self) -> &'static str {
        match self {
            Field::Outcome => "--outcome",
            Field::Technical => "--crit-t",
            Field::Vision => "--crit-s",
        }
    }
}

impl ChainEntry {
    pub fn status(status: TaskStatus, note: Option<&str>) -> Self {
        let note = note.map(plain).filter(|text| !text.is_empty());
        match status {
            TaskStatus::InProgress => {
                ChainEntry::TakenUp { note, files: vec![], approach: None, out: None }
            }
            status => ChainEntry::Status { status, note },
        }
    }

    /// `fleet task take`: a claim with the files it expects to touch.
    pub fn take(files: &[String], approach: Option<&str>, out: Option<&str>) -> Self {
        let text = |t: Option<&str>| t.map(plain).filter(|t| !t.is_empty());
        let mut files: Vec<String> =
            files.iter().map(|f| path_key(f)).filter(|f| !f.is_empty()).collect();
        files.dedup();
        ChainEntry::TakenUp { note: None, files, approach: text(approach), out: text(out) }
    }

    pub fn comment(text: &str, tags: &[String]) -> Result<Self, String> {
        let text = plain(text);
        if text.is_empty() {
            return Err("a comment needs text — `fleet task comment 14 \"what you found\"`".into());
        }
        let mut kept = Vec::new();
        for raw in tags {
            let tag = tag_key(raw);
            if tag.is_empty() {
                return Err(format!(
                    "{raw:?} is not a tag — use letters, digits and dashes, like `integrate`"
                ));
            }
            if !kept.contains(&tag) {
                kept.push(tag);
            }
        }
        Ok(ChainEntry::Commented { text, tags: kept })
    }

    pub fn flag(reason: &str) -> Result<Self, String> {
        let reason = plain(reason);
        if reason.is_empty() {
            return Err(
                "a flag needs the reason — `fleet task flag 14 \"why this is not worth doing\"`"
                    .into(),
            );
        }
        Ok(ChainEntry::Flagged { reason })
    }

    /// All four fields must say something.
    pub fn release(
        why: &str,
        done: &str,
        left: &str,
        place: &str,
        on_behalf_of: Option<PaneId>,
        killed: bool,
    ) -> Result<Self, String> {
        let fields = [
            ("--why", plain(why)),
            ("--done", plain(done)),
            ("--left", plain(left)),
            ("--where", plain(place)),
        ];
        let missing: Vec<&str> =
            fields.iter().filter(|(_, text)| text.is_empty()).map(|(flag, _)| *flag).collect();
        if !missing.is_empty() {
            return Err(format!(
                "a release needs {} — the next agent starts from what you write. --why: why \
                 you are stopping; --done: what is finished; --left: what remains; --where: \
                 the branch and commit the work sits at",
                missing.join(", ")
            ));
        }
        let [why, done, left, place] = fields.map(|(_, text)| text);
        Ok(ChainEntry::Released { why, done, left, place, on_behalf_of, killed })
    }

    pub fn into_event(self, task: u64, from: PaneId, run: &str, lineage: &str) -> FleetEvent {
        FleetEvent::Chain {
            task,
            from,
            at: crate::time::now_ms(),
            run: run.to_string(),
            lineage: lineage.to_string(),
            entry: self,
        }
    }
}

/// A chain entry with who wrote it, when, and in which run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainLine {
    pub from: PaneId,
    pub at: i64,
    pub run: String,
    pub lineage: String,
    #[serde(flatten)]
    pub entry: ChainEntry,
}

/// A pane name means a different conversation in every lineage, so an owner
/// is the pane plus the run and lineage it became owner in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owner {
    pub pane: PaneId,
    pub run: String,
    pub lineage: String,
}

/// A goal or task as it currently reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRecord {
    pub number: u64,
    pub block: TaskBlock,
    pub creator: PaneId,
    pub status: TaskStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Owner>,
    pub chain: Vec<ChainLine>,
}

impl TaskRecord {
    /// Anyone, except on what the operator opened (D-323).
    pub fn may_edit(&self, from: PaneId) -> bool {
        from == PaneId::Operator || self.creator != PaneId::Operator
    }

    fn operators(&self, verb: &str) -> String {
        format!(
            "#{} was opened by the operator, and only the operator may {verb} it — say what \
             should change with `fleet task comment {} \"…\"`",
            self.number, self.number
        )
    }

    /// The block's criteria and its whole chain, one line each.
    pub fn details(&self) -> Vec<String> {
        let record = self;
        let mut lines: Vec<String> =
            record.block.technical.iter().map(|c| format!("technical: {c}")).collect();
        lines.extend(record.block.vision.iter().map(|c| format!("vision: {c}")));
        if let Some(kill) = &record.block.kill {
            lines.push(format!("kill: {kill}"));
        }
        if !record.declared_files().is_empty() {
            lines.push(format!("files: {}", record.declared_files().join(", ")));
        }
        if let Some(instructions) = &record.block.instructions {
            lines.push(format!("instructions: {instructions}"));
        }
        lines.extend(record.chain.iter().map(|line| {
            let with = |what: String, note: &Option<String>| match note {
                Some(note) => format!("{what} — {note}"),
                None => what,
            };
            let what = match &line.entry {
                ChainEntry::Opened { .. } => "opened this".to_string(),
                ChainEntry::TakenUp { note, files, approach, out } => {
                    let mut what = "took this up".to_string();
                    if !files.is_empty() {
                        what.push_str(&format!(" — files: {}", files.join(", ")));
                    }
                    if let Some(approach) = approach {
                        what.push_str(&format!(" — approach: {approach}"));
                    }
                    if let Some(out) = out {
                        what.push_str(&format!(" — not touching: {out}"));
                    }
                    with(what, note)
                }
                ChainEntry::Status { status, note } => with(format!("marked it {status}"), note),
                ChainEntry::Commented { text, tags } if tags.is_empty() => {
                    format!("commented — {text}")
                }
                ChainEntry::Commented { text, tags } => format!("[{}] {text}", tags.join(", ")),
                ChainEntry::Edited { field, old, new } => format!(
                    "edited {} — was: {} — now: {}",
                    field.flag(),
                    old.join(" | "),
                    new.join(" | ")
                ),
                ChainEntry::ReviewerSet { old, new } => match old {
                    Some(old) => format!("named {new} reviewer — was {old}"),
                    None => format!("named {new} reviewer"),
                },
                ChainEntry::Reviewed { met, reason, requested } => with(
                    format!(
                        "reviewed it{}: {}",
                        if *requested { "" } else { " (unrequested)" },
                        if *met { "met" } else { "not met" }
                    ),
                    reason,
                ),
                ChainEntry::Flagged { reason } => {
                    format!("flagged it as not worth doing — {reason}")
                }
                ChainEntry::Removed { reason } => format!("removed it — {reason}"),
                ChainEntry::Restored { reason } => with("restored it".to_string(), reason),
                ChainEntry::Attached { old, new } => match old {
                    Some(old) => format!("moved it under #{new} — was under #{old}"),
                    None => format!("put it under #{new}"),
                },
                ChainEntry::Handoff { built, evidence, open, open_tasks } => format!(
                    "handed off — built: {built} — evidence: {}{}{}",
                    evidence.join(" | "),
                    if open.is_empty() {
                        String::new()
                    } else {
                        format!(" — open: {}", open.join(" | "))
                    },
                    if open_tasks.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " — tasks still open: {}",
                            open_tasks
                                .iter()
                                .map(|n| format!("#{n}"))
                                .collect::<Vec<_>>()
                                .join(" ")
                        )
                    }
                ),
                ChainEntry::Receipt {
                    check,
                    status,
                    branch,
                    commit,
                    uncommitted,
                    accepted,
                    ..
                } => format!(
                    "ran `{check}` — {status} — {} @ {}{}{}",
                    branch.as_deref().unwrap_or("no branch"),
                    commit.as_deref().unwrap_or("no commit"),
                    if *uncommitted { " + uncommitted changes" } else { "" },
                    if *accepted { "" } else { " — the receipt message was not delivered" }
                ),
                ChainEntry::Released { why, done, left, place, on_behalf_of, killed } => format!(
                    "released this{}{} — why: {why} — done: {done} — left: {left} — where: {place}",
                    on_behalf_of.map(|owner| format!(" on behalf of {owner}")).unwrap_or_default(),
                    if *killed { " (kill criterion tripped)" } else { "" }
                ),
            };
            format!("{}: {what}", line.from)
        }));
        lines
    }

    /// The files the current owner's latest claim declared.
    pub fn declared_files(&self) -> &[String] {
        let Some(owner) = &self.owner else { return &[] };
        self.chain
            .iter()
            .rev()
            .find_map(|line| match &line.entry {
                ChainEntry::TakenUp { files, .. }
                    if line.from == owner.pane && line.lineage == owner.lineage =>
                {
                    Some(files.as_slice())
                }
                _ => None,
            })
            .unwrap_or(&[])
    }

    /// The entries a whole-field edit by `from` produces: one per field whose
    /// value actually changes. An empty list means that field was not given.
    pub fn edits(
        &self,
        from: PaneId,
        outcome: Option<&str>,
        technical: &[String],
        vision: &[String],
    ) -> Result<Vec<ChainEntry>, String> {
        let n = self.number;
        if !self.may_edit(from) {
            return Err(self.operators("edit"));
        }
        let given = [
            (
                Field::Outcome,
                outcome.map(|text| vec![text.to_string()]),
                vec![self.block.outcome.clone()],
            ),
            (
                Field::Technical,
                (!technical.is_empty()).then(|| technical.to_vec()),
                self.block.technical.clone(),
            ),
            (
                Field::Vision,
                (!vision.is_empty()).then(|| vision.to_vec()),
                self.block.vision.clone(),
            ),
        ];
        let mut entries = Vec::new();
        for (field, new, old) in given {
            let Some(new) = new else { continue };
            let new = kept(&new);
            if new.is_empty() {
                return Err(format!(
                    "{} cannot be replaced with nothing — give its new text",
                    field.flag()
                ));
            }
            if new != old {
                entries.push(ChainEntry::Edited { field, old, new });
            }
        }
        if entries.is_empty() {
            return Err(format!(
                "that edit changes nothing — #{n} already reads that way. Pass the whole new \
                 value of --outcome, --crit-t or --crit-s (`fleet task show {n}` prints the \
                 current ones)"
            ));
        }
        Ok(entries)
    }

    /// Anyone may release a task. Returns the owner being released for, when
    /// that is not `from` in this lineage.
    pub fn release_for(&self, from: PaneId, lineage: &str) -> Result<Option<PaneId>, String> {
        if self.block.kind == Kind::Goal {
            return Err(format!(
                "#{} is a goal, and a goal is not released — release the task you are on \
                 (`fleet task list --mine`)",
                self.number
            ));
        }
        Ok(self.owner.as_ref().filter(|_| !self.owned_by(from, lineage)).map(|owner| owner.pane))
    }

    fn may_curate(&self, from: PaneId, verb: &str) -> Result<(), String> {
        if self.may_edit(from) {
            Ok(())
        } else {
            Err(self.operators(verb))
        }
    }

    pub fn remove(&self, from: PaneId, reason: &str) -> Result<ChainEntry, String> {
        let n = self.number;
        self.may_curate(from, "remove")?;
        if self.status == TaskStatus::Removed {
            return Err(format!("#{n} is already removed — nothing changed"));
        }
        let reason = plain(reason);
        if reason.is_empty() {
            return Err(format!(
                "a removal needs the reason — `fleet task remove {n} \"why it is destructive or \
                 counterproductive\"`"
            ));
        }
        Ok(ChainEntry::Removed { reason })
    }

    pub fn restore(&self, from: PaneId, reason: Option<&str>) -> Result<ChainEntry, String> {
        let n = self.number;
        self.may_curate(from, "restore")?;
        if self.status != TaskStatus::Removed {
            return Err(format!("#{n} is not removed (it is {}) — nothing changed", self.status));
        }
        Ok(ChainEntry::Restored { reason: reason.map(plain).filter(|text| !text.is_empty()) })
    }

    /// Whether `goal` is a goal is the hub's to answer.
    pub fn attach(&self, from: PaneId, goal: u64) -> Result<ChainEntry, String> {
        let n = self.number;
        if !self.may_edit(from) {
            return Err(self.operators("move"));
        }
        if self.block.kind == Kind::Goal {
            return Err(format!("#{n} is a goal, and a goal has no parent — attach its tasks"));
        }
        if self.block.parent == Some(goal) {
            return Err(format!("#{n} is already under #{goal} — nothing changed"));
        }
        Ok(ChainEntry::Attached { old: self.block.parent, new: goal })
    }

    /// How many different panes have flagged it.
    pub fn flaggers(&self) -> usize {
        let mut seen: Vec<PaneId> = Vec::new();
        for line in &self.chain {
            if matches!(line.entry, ChainEntry::Flagged { .. }) && !seen.contains(&line.from) {
                seen.push(line.from);
            }
        }
        seen.len()
    }

    /// Where the latest receipt says the work sits.
    pub fn receipt_place(&self) -> Option<String> {
        self.chain.iter().rev().find_map(|line| match &line.entry {
            ChainEntry::Receipt { branch: Some(branch), commit: Some(commit), .. } => {
                Some(format!("{branch} @ {commit}"))
            }
            _ => None,
        })
    }

    /// Whether `from`, speaking in `lineage`, is the owner.
    pub fn owned_by(&self, from: PaneId, lineage: &str) -> bool {
        self.owner.as_ref().is_some_and(|owner| owner.pane == from && owner.lineage == lineage)
    }

    /// Whether `from` may set `status`.
    pub fn may_set(&self, from: PaneId, status: TaskStatus) -> Result<(), String> {
        let n = self.number;
        match status {
            TaskStatus::InProgress | TaskStatus::Done if self.block.kind == Kind::Goal => {
                Err(format!(
                "#{n} is a goal, and a goal is not taken up or marked done — take up one of its \
                 tasks (`fleet task list`)"
            ))
            }
            TaskStatus::Removed => Err(format!(
                "a task is removed with `fleet task remove {n} \"<reason>\"`, not with --status"
            )),
            TaskStatus::InProgress | TaskStatus::Done => Ok(()),
            TaskStatus::Planned | TaskStatus::Dropped if self.may_edit(from) => Ok(()),
            TaskStatus::Planned | TaskStatus::Dropped => Err(self.operators("drop or reopen")),
        }
    }
}

/// Fold chain entries into records, in the order they were opened. An entry
/// for a number that was never opened is skipped.
pub fn board<'a>(events: impl IntoIterator<Item = &'a FleetEvent>) -> Vec<TaskRecord> {
    let mut order: Vec<u64> = Vec::new();
    let mut records: HashMap<u64, TaskRecord> = HashMap::new();
    // The status each removed task had, for a restore to bring back.
    let mut before: HashMap<u64, TaskStatus> = HashMap::new();

    for event in events {
        let FleetEvent::Chain { task, from, at, run, lineage, entry } = event else { continue };
        let line = ChainLine {
            from: *from,
            at: *at,
            run: run.clone(),
            lineage: lineage.clone(),
            entry: entry.clone(),
        };
        let owner = |pane| Owner { pane, run: run.clone(), lineage: lineage.clone() };
        match entry {
            ChainEntry::Opened { block } => {
                if records.contains_key(task) {
                    continue;
                }
                order.push(*task);
                records.insert(
                    *task,
                    TaskRecord {
                        number: *task,
                        block: block.clone(),
                        creator: *from,
                        status: TaskStatus::Planned,
                        owner: block.owner.map(owner),
                        chain: vec![line],
                    },
                );
            }
            ChainEntry::TakenUp { .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                record.status = TaskStatus::InProgress;
                record.owner = Some(owner(*from));
                record.chain.push(line);
            }
            ChainEntry::Status { status, .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                record.status = *status;
                record.chain.push(line);
            }
            ChainEntry::Commented { .. }
            | ChainEntry::Receipt { .. }
            | ChainEntry::Reviewed { .. }
            | ChainEntry::Flagged { .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                record.chain.push(line);
            }
            ChainEntry::Removed { .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                if record.status != TaskStatus::Removed {
                    before.insert(*task, record.status);
                }
                record.status = TaskStatus::Removed;
                record.chain.push(line);
            }
            ChainEntry::Restored { .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                if record.status == TaskStatus::Removed {
                    record.status = before.remove(task).unwrap_or(TaskStatus::Planned);
                }
                record.chain.push(line);
            }
            ChainEntry::Attached { new, .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                record.block.parent = Some(*new);
                record.chain.push(line);
            }
            ChainEntry::ReviewerSet { .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                record.chain.push(line);
            }
            ChainEntry::Handoff { .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                record.status = TaskStatus::Done;
                record.chain.push(line);
            }
            ChainEntry::Released { .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                record.status = TaskStatus::Planned;
                record.owner = None;
                record.chain.push(line);
            }
            ChainEntry::Edited { field, new, .. } => {
                let Some(record) = records.get_mut(task) else { continue };
                match field {
                    Field::Outcome => record.block.outcome = new.join("\n"),
                    Field::Technical => record.block.technical = new.clone(),
                    Field::Vision => record.block.vision = new.clone(),
                }
                record.chain.push(line);
            }
        }
    }

    order.into_iter().filter_map(|number| records.remove(&number)).collect()
}

/// Another seat's open claim whose declared files meet the ones asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overlap {
    pub task: u64,
    pub owner: PaneId,
    /// (theirs, yours) for each pair that meets.
    pub pairs: Vec<(String, String)>,
}

/// In-progress tasks of this lineage owned by someone other than `me` whose
/// declared files meet `files`. A directory meets everything under it.
pub fn overlaps(board: &[TaskRecord], me: PaneId, lineage: &str, files: &[String]) -> Vec<Overlap> {
    let mine: Vec<String> = files.iter().map(|f| path_key(f)).filter(|f| !f.is_empty()).collect();
    board
        .iter()
        .filter(|r| r.status == TaskStatus::InProgress)
        .filter_map(|r| {
            let owner = r.owner.as_ref().filter(|o| o.lineage == lineage && o.pane != me)?;
            let pairs: Vec<(String, String)> = r
                .declared_files()
                .iter()
                .flat_map(|theirs| {
                    mine.iter().filter(|m| meets(theirs, m)).map(|m| (theirs.clone(), m.clone()))
                })
                .collect();
            (!pairs.is_empty()).then_some(Overlap { task: r.number, owner: owner.pane, pairs })
        })
        .collect()
}

fn meets(a: &str, b: &str) -> bool {
    let under = |parent: &str, child: &str| {
        child.len() > parent.len()
            && child.starts_with(parent)
            && child.as_bytes()[parent.len()] == b'/'
    };
    a == b || under(a, b) || under(b, a)
}

/// Every tag used on the board, most used first: (tag, count, latest note).
pub fn tags(board: &[TaskRecord]) -> Vec<(String, usize, String)> {
    let mut seen: Vec<(String, usize, String)> = Vec::new();
    for line in board.iter().flat_map(|r| &r.chain) {
        let ChainEntry::Commented { text, tags } = &line.entry else { continue };
        for tag in tags {
            match seen.iter_mut().find(|(t, ..)| t == tag) {
                Some(entry) => {
                    entry.1 += 1;
                    entry.2 = text.clone();
                }
                None => seen.push((tag.clone(), 1, text.clone())),
            }
        }
    }
    seen.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    seen
}

/// A path as typed, compared without `./` or a trailing `/`.
fn path_key(raw: &str) -> String {
    let t = plain(raw);
    let t = t.trim().trim_start_matches("./").trim_end_matches('/');
    t.to_string()
}

/// `Needs Review` → `needs-review`; anything else but letters, digits and
/// dashes is dropped.
fn tag_key(raw: &str) -> String {
    let lowered = raw.trim().to_lowercase().replace([' ', '_'], "-");
    let kept: String = lowered.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    kept.trim_matches('-').to_string()
}

fn kept(raw: &[String]) -> Vec<String> {
    raw.iter().map(|c| plain(c)).filter(|c| !c.is_empty()).collect()
}

/// Task text is printed into terminals, so control characters are dropped.
fn plain(raw: &str) -> String {
    raw.replace("\r\n", "\n")
        .chars()
        .filter_map(|c| match c {
            '\n' | '\t' => Some(c),
            '\r' => Some('\n'),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = "run-1";
    const LINEAGE: &str = "lin-1";

    fn crits(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn goal() -> TaskBlock {
        TaskBlock::new(
            Kind::Goal,
            "one grammar",
            &[],
            &crits(&["the parser is the product"]),
            None,
            None,
            None,
            None,
        )
        .unwrap()
    }

    /// `owner` stands in for a run before D-320, when a task could be opened owned.
    fn task(owner: Option<PaneId>, parent: Option<u64>) -> TaskBlock {
        let mut block = TaskBlock::new(
            Kind::Task,
            "the parser accepts nested groups",
            &crits(&["cargo test -p parser"]),
            &crits(&["one grammar"]),
            None,
            parent,
            None,
            None,
        )
        .unwrap();
        block.owner = owner;
        block
    }

    fn files(items: &[&str]) -> Vec<String> {
        crits(items)
    }

    fn opened(number: u64, from: PaneId, block: TaskBlock) -> FleetEvent {
        ChainEntry::Opened { block }.into_event(number, from, RUN, LINEAGE)
    }

    fn set(number: u64, from: PaneId, status: TaskStatus) -> FleetEvent {
        ChainEntry::status(status, None).into_event(number, from, RUN, LINEAGE)
    }

    #[test]
    fn only_the_outcome_is_required() {
        let block =
            TaskBlock::new(Kind::Task, "x", &[], &[], None, None, None, Some(" two tries "))
                .unwrap();
        assert!(block.technical.is_empty() && block.vision.is_empty());
        assert_eq!(block.kill.as_deref(), Some("two tries"));
        assert!(TaskBlock::new(Kind::Goal, "x", &[], &[], None, None, None, None).is_ok());
        let why = TaskBlock::new(Kind::Task, " ", &[], &[], None, None, None, None).unwrap_err();
        assert!(why.contains("--outcome"), "{why}");
        let why = TaskBlock::new(Kind::Goal, "x", &[], &[], None, Some(3), None, None).unwrap_err();
        assert!(why.contains("--parent"), "{why}");
    }

    #[test]
    fn control_characters_are_dropped_from_task_text() {
        let block = TaskBlock::new(
            Kind::Task,
            "keep \x1b[2Jthe parser",
            &crits(&["cargo\ttest"]),
            &crits(&["one\r\ngrammar"]),
            None,
            Some(1),
            None,
            None,
        )
        .unwrap();
        assert_eq!(block.outcome, "keep [2Jthe parser");
        assert_eq!(block.technical[0], "cargo\ttest");
        assert_eq!(block.vision[0], "one\ngrammar");
    }

    #[test]
    fn the_four_statuses_parse_and_claimed_is_gone() {
        assert_eq!(TaskStatus::parse(" In-Progress ").unwrap(), TaskStatus::InProgress);
        let why = TaskStatus::parse("claimed").unwrap_err();
        for status in TASK_STATUSES {
            assert!(why.contains(status), "the refusal names {status}: {why}");
        }
    }

    #[test]
    fn taking_up_sets_the_owner_and_the_chain_keeps_every_entry() {
        let log = vec![
            opened(1, PaneId::Orch, goal()),
            opened(2, PaneId::Orch, task(Some(PaneId::Worker(2)), Some(1))),
            set(2, PaneId::Worker(3), TaskStatus::InProgress),
            set(2, PaneId::Worker(3), TaskStatus::Done),
            set(9, PaneId::Worker(3), TaskStatus::Done),
        ];
        let board = board(&log);
        assert_eq!(board.iter().map(|r| r.number).collect::<Vec<_>>(), vec![1, 2]);
        let record = &board[1];
        assert_eq!(record.creator, PaneId::Orch);
        assert_eq!(record.status, TaskStatus::Done);
        assert_eq!(record.owner.as_ref().unwrap().pane, PaneId::Worker(3));
        assert_eq!(record.chain.len(), 3);
        assert!(matches!(record.chain[1].entry, ChainEntry::TakenUp { .. }));
        assert_eq!(record.chain[1].run, RUN);
    }

    #[test]
    fn anyone_takes_up_or_finishes_a_task_but_a_goal_is_neither() {
        let log = vec![
            opened(1, PaneId::Orch, goal()),
            opened(2, PaneId::Operator, task(None, Some(1))),
            set(2, PaneId::Worker(2), TaskStatus::InProgress),
        ];
        let board = board(&log);
        for from in [PaneId::Worker(2), PaneId::Worker(3), PaneId::Orch] {
            assert!(board[1].may_set(from, TaskStatus::Done).is_ok());
            assert!(board[1].may_set(from, TaskStatus::InProgress).is_ok());
        }
        let why = board[0].may_set(PaneId::Orch, TaskStatus::Done).unwrap_err();
        assert!(why.contains("is a goal"), "{why}");
    }

    #[test]
    fn dropping_and_reopening_are_anyones_except_on_the_operators_tasks() {
        let log = vec![
            opened(1, PaneId::Orch, goal()),
            opened(2, PaneId::Worker(2), task(None, None)),
            opened(3, PaneId::Operator, task(None, None)),
        ];
        let board = board(&log);
        for status in [TaskStatus::Dropped, TaskStatus::Planned] {
            assert!(board[0].may_set(PaneId::Worker(3), status).is_ok());
            assert!(board[1].may_set(PaneId::Orch, status).is_ok());
            let why = board[2].may_set(PaneId::Orch, status).unwrap_err();
            assert!(why.contains("opened by the operator"), "{why}");
            assert!(board[2].may_set(PaneId::Operator, status).is_ok());
        }
    }

    #[test]
    fn a_comment_changes_neither_status_nor_owner() {
        let log = vec![
            opened(1, PaneId::Orch, goal()),
            opened(2, PaneId::Orch, task(Some(PaneId::Worker(2)), Some(1))),
            ChainEntry::comment(" the tokenizer leaks ", &[]).unwrap().into_event(
                2,
                PaneId::Worker(3),
                RUN,
                LINEAGE,
            ),
        ];
        let record = board(&log).remove(1);
        assert_eq!(record.status, TaskStatus::Planned);
        assert_eq!(record.owner.unwrap().pane, PaneId::Worker(2));
        assert_eq!(
            record.chain[1].entry,
            ChainEntry::Commented { text: "the tokenizer leaks".into(), tags: vec![] }
        );
        assert!(ChainEntry::comment("  ", &[]).unwrap_err().contains("needs text"));
    }

    #[test]
    fn an_edit_keeps_the_whole_old_and_new_value_and_refuses_a_no_op() {
        let log =
            vec![opened(1, PaneId::Orch, goal()), opened(2, PaneId::Orch, task(None, Some(1)))];
        let record = board(&log).remove(1);

        let entries = record
            .edits(
                PaneId::Orch,
                Some(&record.block.outcome),
                &crits(&["cargo test -p parser", "clippy is clean"]),
                &[],
            )
            .unwrap();
        assert_eq!(
            entries,
            vec![ChainEntry::Edited {
                field: Field::Technical,
                old: crits(&["cargo test -p parser"]),
                new: crits(&["cargo test -p parser", "clippy is clean"]),
            }],
            "the unchanged outcome produced no entry",
        );
        let edited =
            [log, vec![entries[0].clone().into_event(2, PaneId::Orch, RUN, LINEAGE)]].concat();
        let after = board(&edited).remove(1);
        assert_eq!(after.block.technical.len(), 2);
        assert_eq!(after.chain.len(), 2);

        let why = record
            .edits(PaneId::Orch, Some("the parser accepts nested groups"), &[], &[])
            .unwrap_err();
        assert!(why.contains("changes nothing"), "{why}");
        let why = record.edits(PaneId::Orch, None, &[], &[]).unwrap_err();
        assert!(why.contains("changes nothing"), "{why}");
        let why = record.edits(PaneId::Orch, None, &crits(&[" "]), &[]).unwrap_err();
        assert!(why.contains("--crit-t cannot be replaced with nothing"), "{why}");
        assert!(record.edits(PaneId::Worker(2), Some("easier"), &[], &[]).is_ok());
        let theirs = board(&[opened(3, PaneId::Operator, task(None, None))]).remove(0);
        let why = theirs.edits(PaneId::Orch, Some("easier"), &[], &[]).unwrap_err();
        assert!(
            why.contains("opened by the operator") && why.contains("fleet task comment 3"),
            "{why}"
        );
    }

    #[test]
    fn a_chain_event_round_trips_through_json() {
        for event in [
            opened(1, PaneId::Orch, goal()),
            opened(2, PaneId::Orch, task(Some(PaneId::Worker(2)), Some(1))),
            set(2, PaneId::Worker(2), TaskStatus::InProgress),
            ChainEntry::comment("found a leak", &crits(&["integrate"])).unwrap().into_event(
                2,
                PaneId::Worker(3),
                RUN,
                LINEAGE,
            ),
            ChainEntry::take(&files(&["src/lex.rs"]), Some("one rule"), None).into_event(
                2,
                PaneId::Worker(2),
                RUN,
                LINEAGE,
            ),
            ChainEntry::release("stuck", "half", "rest", "fleet/w2 @ abc", None, true)
                .unwrap()
                .into_event(2, PaneId::Worker(2), RUN, LINEAGE),
            ChainEntry::Edited { field: Field::Outcome, old: crits(&["a"]), new: crits(&["b"]) }
                .into_event(2, PaneId::Orch, RUN, LINEAGE),
            ChainEntry::status(TaskStatus::Done, Some("cargo test passes")).into_event(
                2,
                PaneId::Worker(2),
                RUN,
                LINEAGE,
            ),
        ] {
            let line = serde_json::to_string(&event).unwrap();
            assert!(line.contains(r#""type":"chain""#), "{line}");
            assert_eq!(serde_json::from_str::<FleetEvent>(&line).unwrap(), event, "{line}");
        }
        let record = board(&[opened(1, PaneId::Orch, goal())]).remove(0);
        let line = serde_json::to_string(&record).unwrap();
        assert_eq!(serde_json::from_str::<TaskRecord>(&line).unwrap(), record, "{line}");
    }

    fn receipt(tail: Option<&str>) -> ChainEntry {
        ChainEntry::Receipt {
            check: "cargo test -p parser".into(),
            status: "exit 1".into(),
            branch: Some("fleet/worker-2".into()),
            commit: Some("a1b2c3d".into()),
            uncommitted: false,
            accepted: true,
            tail: tail.map(String::from),
        }
    }

    #[test]
    fn a_receipt_round_trips_with_its_tail_and_omits_it_when_absent() {
        let with = receipt(Some("test result: 6 passed; 1 failed")).into_event(
            2,
            PaneId::Worker(2),
            RUN,
            LINEAGE,
        );
        let line = serde_json::to_string(&with).unwrap();
        assert!(line.contains(r#""tail":"test result: 6 passed; 1 failed""#), "{line}");
        assert_eq!(serde_json::from_str::<FleetEvent>(&line).unwrap(), with, "{line}");

        let line = serde_json::to_string(&receipt(None)).unwrap();
        assert!(!line.contains("tail"), "{line}");
    }

    #[test]
    fn a_stored_receipt_from_before_tail_still_parses() {
        let old = r#"{"entry":"receipt","check":"cargo test -p parser","status":"exit 1","branch":"fleet/worker-2","commit":"a1b2c3d","accepted":true}"#;
        assert_eq!(serde_json::from_str::<ChainEntry>(old).unwrap(), receipt(None));
    }

    #[test]
    fn tags_are_kebab_case_and_listed_by_use() {
        let entry =
            ChainEntry::comment("ready", &crits(&["Needs Review", "integrate", "integrate"]))
                .unwrap();
        assert_eq!(
            entry,
            ChainEntry::Commented {
                text: "ready".into(),
                tags: crits(&["needs-review", "integrate"])
            }
        );
        assert!(ChainEntry::comment("x", &crits(&["!!"])).unwrap_err().contains("not a tag"));
        let log = vec![
            opened(1, PaneId::Orch, goal()),
            entry.into_event(1, PaneId::Worker(2), RUN, LINEAGE),
            ChainEntry::comment("merged", &crits(&["integrate"])).unwrap().into_event(
                1,
                PaneId::Orch,
                RUN,
                LINEAGE,
            ),
        ];
        let tags = tags(&board(&log));
        assert_eq!(tags[0], ("integrate".into(), 2, "merged".into()));
        assert_eq!(tags[1].0, "needs-review");
    }

    #[test]
    fn the_latest_claim_declares_the_files_and_overlap_reads_them() {
        let take = |task, from, lineage, f: &[&str]| {
            ChainEntry::take(&files(f), None, None).into_event(task, from, RUN, lineage)
        };
        let log = vec![
            opened(1, PaneId::Orch, goal()),
            opened(2, PaneId::Orch, task(None, Some(1))),
            take(2, PaneId::Worker(3), LINEAGE, &["./src/parser/", "README.md"]),
            take(2, PaneId::Worker(3), LINEAGE, &["src/parser/"]),
            opened(3, PaneId::Orch, task(None, Some(1))),
            take(3, PaneId::Worker(4), "lin-0", &["src/cli.rs"]),
        ];
        let board = board(&log);
        assert_eq!(board[1].declared_files(), &files(&["src/parser"])[..]);
        let asked = files(&["src/parser/lex.rs", "src/cli.rs", "src/parse.rs"]);
        assert_eq!(
            overlaps(&board, PaneId::Worker(2), LINEAGE, &asked),
            vec![Overlap {
                task: 2,
                owner: PaneId::Worker(3),
                pairs: vec![("src/parser".into(), "src/parser/lex.rs".into())]
            }],
            "a directory meets what is under it; a sibling prefix and an earlier lineage do not",
        );
        assert!(overlaps(&board, PaneId::Worker(3), LINEAGE, &files(&["src/parser"])).is_empty());
    }

    #[test]
    fn old_review_entries_still_fold_and_change_nothing() {
        let log = vec![
            opened(1, PaneId::Orch, goal()),
            ChainEntry::ReviewerSet { old: None, new: PaneId::Worker(3) }.into_event(
                1,
                PaneId::Orch,
                RUN,
                LINEAGE,
            ),
            ChainEntry::Reviewed { met: true, reason: None, requested: true }.into_event(
                1,
                PaneId::Worker(3),
                RUN,
                LINEAGE,
            ),
        ];
        let line = r#"{"type":"chain","task":1,"from":"orch","at":0,"run":"r","lineage":"l","entry":{"entry":"opened","block":{"kind":"task","outcome":"o","vision":["v"],"reviewer":"worker-3"}}}"#;
        assert!(serde_json::from_str::<FleetEvent>(line).is_ok(), "an old reviewer still parses");
        let record = board(&log).remove(0);
        assert_eq!(record.chain.len(), 3);
        assert_eq!(record.status, TaskStatus::Planned);
    }
}
