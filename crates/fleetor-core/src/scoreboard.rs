//! The Scoreboard's count (WP-34, D-160): what each seat did, folded from the run
//! log and the task chain.
//!
//! **A count, never a grade (D-092).** Nothing here ranks, scores or judges a seat,
//! and nothing reads the result back to route, assign or wake anyone. Every number
//! is a count of something the log or the chain recorded (Tier 1.6); a seat that
//! recorded nothing has zeros, not a guess.
//!
//! Pure: no I/O, no clock. The shell reads archives and the live stores and hands
//! this the events.

use crate::event::FleetEvent;
use crate::pane::{PaneId, PaneState};
use crate::task::{ChainEntry, Kind, TaskStatus};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What one seat did. Every field is a count; sums of per-run `Counts` equal the
/// seat's total by construction.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    /// Tasks this seat took up (once per task, however often it retook it).
    pub claimed: u32,
    /// Tasks this seat owned when last taken up whose last review is met and
    /// came after the last receipt (D-160).
    pub accepted: u32,
    /// Tasks whose last receipt is `exit 0` with no review after it.
    pub receipt_only: u32,
    pub receipts_ok: u32,
    pub receipts_other: u32,
    /// Reviews of this seat's work, by verdict.
    pub reviews_met: u32,
    pub reviews_rework: u32,
    /// Reviews this seat wrote.
    pub reviews_given: u32,
    pub released: u32,
    pub handoffs: u32,
    /// `fleet cmd` `/clear` and `/compact` that reached this seat's pty. Sent,
    /// not run (Tier 1.5): a command typed in the pane is not logged.
    pub sent_clear: u32,
    pub sent_compact: u32,
    /// Messages the operator wrote to this seat that reached its pty.
    pub operator_messages: u32,
}

impl Counts {
    fn add(&mut self, what: Count) {
        let slot = match what {
            Count::Claimed => &mut self.claimed,
            Count::Accepted => &mut self.accepted,
            Count::ReceiptOnly => &mut self.receipt_only,
            Count::ReceiptOk => &mut self.receipts_ok,
            Count::ReceiptOther => &mut self.receipts_other,
            Count::ReviewMet => &mut self.reviews_met,
            Count::ReviewRework => &mut self.reviews_rework,
            Count::ReviewGiven => &mut self.reviews_given,
            Count::Released => &mut self.released,
            Count::Handoff => &mut self.handoffs,
            Count::SentClear => &mut self.sent_clear,
            Count::SentCompact => &mut self.sent_compact,
            Count::OperatorMessage => &mut self.operator_messages,
        };
        *slot += 1;
    }

    /// Whether anything was counted.
    pub fn is_zero(&self) -> bool {
        *self == Counts::default()
    }
}

#[derive(Debug, Clone, Copy)]
enum Count {
    Claimed,
    Accepted,
    ReceiptOnly,
    ReceiptOk,
    ReceiptOther,
    ReviewMet,
    ReviewRework,
    ReviewGiven,
    Released,
    Handoff,
    SentClear,
    SentCompact,
    OperatorMessage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunCounts {
    pub run: String,
    pub counts: Counts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SeatRow {
    pub pane: PaneId,
    /// What the log's last spawn of this seat says. `None` when the log carries
    /// none (a run archived before spawns carried them); the shell then reads the
    /// manifest.
    pub harness: Option<String>,
    pub model: Option<String>,
    pub total: Counts,
    /// One entry per run of the lineage, oldest first, zeros included.
    pub runs: Vec<RunCounts>,
}

/// How a task stands, by D-160's definitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
    Accepted,
    ReceiptOnly,
    /// The last review after the last receipt is not met.
    Rework,
    /// Taken up and nothing the definitions count yet.
    Open,
}

/// A span a seat held a task, for spreading spend over tasks (slice 5). It ends
/// at the release, the close or another seat taking the task up, so a review the
/// seat writes mid-task falls inside it: an approximation the view states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Window {
    pub seat: PaneId,
    pub from_ms: i64,
    pub to_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskFinding {
    pub task: u64,
    pub parent: Option<u64>,
    pub outcome: String,
    /// The seat credited: the one that owned the task when last taken up.
    pub seat: PaneId,
    pub claimed_by: Vec<PaneId>,
    pub standing: Standing,
    /// Not-met reviews of the task.
    pub rework_rounds: u32,
    pub windows: Vec<Window>,
    /// Met by a peer after a receipt that exited 0, and not dropped (D-205).
    pub confirmed: bool,
    /// Needed at least one not-met review or a release.
    pub rework: bool,
    /// A receipt that exited 0 was followed by a not-met review.
    pub check_gap: bool,
    pub dropped: bool,
    /// The run of the take-up that credits the seat.
    pub run: String,
    pub taken_ms: i64,
    /// When the last review met it, for a confirmed task.
    pub met_ms: Option<i64>,
    /// Operator comments and flags on the task.
    pub interventions: u32,
}

/// A goal an orch opened, and whether it ended done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GoalFinding {
    pub task: u64,
    pub seat: PaneId,
    pub met: bool,
    pub run: String,
    pub interventions: u32,
}

/// A goal's number and what it says, so a group can be named.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GoalName {
    pub task: u64,
    pub outcome: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Scoreboard {
    pub runs: Vec<String>,
    pub seats: Vec<SeatRow>,
    pub tasks: Vec<TaskFinding>,
    pub goals: Vec<GoalName>,
    pub goal_findings: Vec<GoalFinding>,
}

/// Where one run's slice of a lineage's log ends. A reopen copies its parent's
/// whole log and appends, so each run's log is a superset of the last and an
/// event belongs to the first run whose `last_seq` reaches its `seq`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunBound {
    pub run: String,
    pub last_seq: i64,
}

/// Fold a lineage into per-seat counts.
///
/// `log` is the newest run's log (the whole lineage, each event once). `chain`
/// is every chain entry the task stores hold for the lineage's tasks; only
/// entries stamped with `lineage` are counted, but the rest still name a task's
/// goal and outcome. `runs` is the lineage oldest first.
pub fn tally(
    log: &[(i64, FleetEvent)],
    chain: &[FleetEvent],
    lineage: &str,
    runs: &[RunBound],
) -> Scoreboard {
    let run_of_seq = |seq: i64| {
        runs.iter()
            .find(|b| seq <= b.last_seq)
            .or(runs.last())
            .map(|b| b.run.clone())
            .unwrap_or_default()
    };

    let mut credits: Vec<(PaneId, String, Count)> = Vec::new();
    let mut seen: BTreeSet<PaneId> = BTreeSet::new();
    let mut labels: BTreeMap<PaneId, (Option<String>, Option<String>)> = BTreeMap::new();

    for (seq, event) in log {
        match event {
            FleetEvent::PaneState {
                pane,
                to: PaneState::Spawning,
                harness: Some(h),
                model,
                ..
            } => {
                labels.insert(*pane, (Some(h.clone()), model.clone()));
            }
            FleetEvent::Message { from, to, accepted, .. } => {
                seen.extend([*from, *to]);
                if from.is_operator() && *accepted && !to.is_operator() {
                    credits.push((*to, run_of_seq(*seq), Count::OperatorMessage));
                }
            }
            FleetEvent::Command { from, to, command, accepted, .. } => {
                seen.extend([*from, *to]);
                if *accepted {
                    let kind = match command.split_whitespace().next() {
                        Some("/clear") => Some(Count::SentClear),
                        Some("/compact") => Some(Count::SentCompact),
                        _ => None,
                    };
                    if let Some(kind) = kind {
                        credits.push((*to, run_of_seq(*seq), kind));
                    }
                }
            }
            FleetEvent::Handoff { from, .. } => {
                seen.insert(*from);
                credits.push((*from, run_of_seq(*seq), Count::Handoff));
            }
            _ => {}
        }
    }

    let mut by_task: BTreeMap<u64, Vec<&FleetEvent>> = BTreeMap::new();
    let mut goals: Vec<GoalName> = Vec::new();
    for event in chain {
        if let FleetEvent::Chain { task, entry, .. } = event {
            by_task.entry(*task).or_default().push(event);
            if let ChainEntry::Opened { block } = entry {
                if block.kind == Kind::Goal && !goals.iter().any(|g| g.task == *task) {
                    goals.push(GoalName { task: *task, outcome: block.outcome.clone() });
                }
            }
        }
    }
    let mut tasks = Vec::new();
    let mut goal_findings = Vec::new();
    for (number, lines) in by_task {
        replay_task(
            number,
            &lines,
            lineage,
            &mut credits,
            &mut seen,
            &mut tasks,
            &mut goal_findings,
        );
    }

    let mut order: Vec<String> = runs.iter().map(|b| b.run.clone()).collect();
    for (_, run, _) in &credits {
        if !order.contains(run) {
            order.push(run.clone());
        }
    }

    let mut seats = Vec::new();
    for pane in seen.iter().filter(|p| !p.is_operator()) {
        let mut per_run: HashMap<&str, Counts> = HashMap::new();
        for (who, run, what) in &credits {
            if who == pane {
                per_run.entry(run.as_str()).or_default().add(*what);
            }
        }
        let runs: Vec<RunCounts> = order
            .iter()
            .map(|run| RunCounts {
                run: run.clone(),
                counts: per_run.get(run.as_str()).copied().unwrap_or_default(),
            })
            .collect();
        let mut total = Counts::default();
        for (who, _, what) in &credits {
            if who == pane {
                total.add(*what);
            }
        }
        let (harness, model) = labels.get(pane).cloned().unwrap_or((None, None));
        seats.push(SeatRow { pane: *pane, harness, model, total, runs });
    }

    Scoreboard { runs: order, seats, tasks, goals, goal_findings }
}

fn replay_task(
    number: u64,
    lines: &[&FleetEvent],
    lineage: &str,
    credits: &mut Vec<(PaneId, String, Count)>,
    seen: &mut BTreeSet<PaneId>,
    tasks: &mut Vec<TaskFinding>,
    goal_findings: &mut Vec<GoalFinding>,
) {
    let mut parent = None;
    let mut outcome = String::new();
    let mut owner: Option<PaneId> = None;
    let mut last_taker: Option<PaneId> = None;
    let mut claimed: Vec<PaneId> = Vec::new();
    let mut windows: Vec<Window> = Vec::new();
    let mut rework_rounds = 0;
    // (passed, run) of the last receipt, (met, run) of the last review, and
    // whether a review came after the last receipt.
    let mut last_receipt: Option<(bool, String)> = None;
    let mut last_review: Option<(bool, String)> = None;
    let mut review_after_receipt = false;
    let mut goal_opener: Option<PaneId> = None;
    let mut status = TaskStatus::Planned;
    let mut released = false;
    let mut check_gap = false;
    let mut take_run = String::new();
    let mut taken_ms = 0;
    let mut goal_run = String::new();
    let mut last_review_at = 0;
    let mut interventions = 0;

    for line in lines {
        let FleetEvent::Chain { from, at, run, lineage: line_lineage, entry, .. } = line else {
            continue;
        };
        match entry {
            ChainEntry::Opened { block } => {
                parent = block.parent;
                outcome = block.outcome.clone();
            }
            ChainEntry::Attached { new, .. } => parent = Some(*new),
            ChainEntry::Edited { field: crate::task::Field::Outcome, new, .. } => {
                outcome = new.join("\n");
            }
            _ => {}
        }
        if line_lineage != lineage {
            continue;
        }
        match entry {
            ChainEntry::Opened { block } => {
                owner = block.owner;
                if block.kind == Kind::Goal && from.is_orch() {
                    goal_opener = Some(*from);
                    goal_run = run.clone();
                    seen.insert(*from);
                }
            }
            ChainEntry::TakenUp { .. } => {
                status = TaskStatus::InProgress;
                seen.insert(*from);
                if let Some(open) = windows.last_mut().filter(|w| w.to_ms.is_none()) {
                    open.to_ms = Some(*at);
                }
                windows.push(Window { seat: *from, from_ms: *at, to_ms: None });
                owner = Some(*from);
                last_taker = Some(*from);
                take_run = run.clone();
                taken_ms = *at;
                if !claimed.contains(from) {
                    claimed.push(*from);
                    credits.push((*from, run.clone(), Count::Claimed));
                }
            }
            ChainEntry::Released { on_behalf_of, .. } => {
                let who = on_behalf_of.unwrap_or(*from);
                seen.insert(who);
                credits.push((who, run.clone(), Count::Released));
                close_window(&mut windows, *at);
                owner = None;
                released |= !who.is_orch();
                status = TaskStatus::Planned;
            }
            ChainEntry::Status { status: next, .. } => {
                status = *next;
                if matches!(next, TaskStatus::Done | TaskStatus::Dropped) {
                    close_window(&mut windows, *at);
                }
            }
            ChainEntry::Receipt { status, .. } => {
                seen.insert(*from);
                let ok = status == "exit 0";
                credits.push((
                    *from,
                    run.clone(),
                    if ok { Count::ReceiptOk } else { Count::ReceiptOther },
                ));
                last_receipt = Some((ok, run.clone()));
                review_after_receipt = false;
            }
            ChainEntry::Reviewed { met, .. } => {
                seen.insert(*from);
                credits.push((*from, run.clone(), Count::ReviewGiven));
                if let Some(owned) = owner.or(last_taker) {
                    credits.push((
                        owned,
                        run.clone(),
                        if *met { Count::ReviewMet } else { Count::ReviewRework },
                    ));
                }
                if !met {
                    rework_rounds += 1;
                    check_gap |= matches!(last_receipt, Some((true, _)));
                }
                last_review = Some((*met, run.clone()));
                last_review_at = *at;
                review_after_receipt = true;
            }
            ChainEntry::Commented { .. } | ChainEntry::Flagged { .. } if from.is_operator() => {
                interventions += 1;
            }
            _ => {}
        }
    }

    if let Some(seat) = goal_opener {
        goal_findings.push(GoalFinding {
            task: number,
            seat,
            met: status == TaskStatus::Done,
            run: goal_run,
            interventions,
        });
        return;
    }
    let Some(seat) = last_taker else { return };
    let standing = match (&last_receipt, &last_review) {
        (Some(_), Some((true, _))) if review_after_receipt => Standing::Accepted,
        (Some(_), Some((false, _))) if review_after_receipt => Standing::Rework,
        (Some((true, _)), _) if !review_after_receipt => Standing::ReceiptOnly,
        _ => Standing::Open,
    };
    match standing {
        Standing::Accepted => {
            if let Some((_, run)) = &last_review {
                credits.push((seat, run.clone(), Count::Accepted));
            }
        }
        Standing::ReceiptOnly => {
            if let Some((_, run)) = &last_receipt {
                credits.push((seat, run.clone(), Count::ReceiptOnly));
            }
        }
        _ => {}
    }
    let confirmed = standing == Standing::Accepted
        && matches!(last_receipt, Some((true, _)))
        && status != TaskStatus::Dropped;
    tasks.push(TaskFinding {
        task: number,
        parent,
        outcome,
        seat,
        claimed_by: claimed,
        standing,
        rework_rounds,
        windows,
        confirmed,
        rework: rework_rounds > 0 || released,
        check_gap,
        dropped: status == TaskStatus::Dropped,
        run: take_run,
        taken_ms,
        met_ms: confirmed.then_some(last_review_at),
        interventions,
    });
}

fn close_window(windows: &mut [Window], at: i64) {
    if let Some(open) = windows.last_mut().filter(|w| w.to_ms.is_none()) {
        open.to_ms = Some(at);
    }
}

// --- the comparison (slice 5, D-166) ----------------------------------------------

/// One seat of a fleet as the comparison names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FleetSeat {
    pub orch: bool,
    pub harness: Option<String>,
    pub model: Option<String>,
}

/// What the comparison needs of one lineage, already counted.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineageSummary {
    pub runs: usize,
    pub fleet: Vec<FleetSeat>,
    pub tasks: u32,
    pub accepted: u32,
    pub rework_rounds: u32,
    pub receipt_only: u32,
    /// The vendor's own prices summed; `None` when any seat has none.
    pub usd: Option<f64>,
}

impl LineageSummary {
    pub fn of(board: &Scoreboard, runs: usize, usd: Option<f64>) -> Self {
        let n = |s: Standing| board.tasks.iter().filter(|t| t.standing == s).count() as u32;
        LineageSummary {
            runs,
            fleet: board
                .seats
                .iter()
                .map(|s| FleetSeat {
                    orch: s.pane.is_orch(),
                    harness: s.harness.clone(),
                    model: s.model.clone(),
                })
                .collect(),
            tasks: board.tasks.len() as u32,
            accepted: n(Standing::Accepted),
            rework_rounds: board.tasks.iter().map(|t| t.rework_rounds).sum(),
            receipt_only: n(Standing::ReceiptOnly),
            usd,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompositionGroup {
    pub label: String,
    pub seats: usize,
    pub lineages: usize,
    pub runs: usize,
    pub tasks: u32,
    pub accepted: u32,
    pub rework_rounds: u32,
    pub receipt_only: u32,
    /// `None` when any lineage in the group has a seat without a price: a row
    /// never shows a partial sum.
    pub usd: Option<f64>,
    /// `usd` over accepted tasks; `None` when either is missing.
    pub per_accepted: Option<f64>,
}

fn fleet_label(fleet: &[FleetSeat]) -> String {
    let name = |s: &FleetSeat| {
        [s.harness.as_deref(), s.model.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut parts: Vec<String> =
        fleet.iter().filter(|s| s.orch).map(|s| format!("orch {}", name(s))).collect();
    let mut workers: BTreeMap<String, usize> = BTreeMap::new();
    for s in fleet.iter().filter(|s| !s.orch) {
        *workers.entry(name(s)).or_default() += 1;
    }
    for (name, n) in workers {
        parts.push(if n > 1 { format!("{n} {name}") } else { name });
    }
    parts.join(" + ")
}

/// Group lineages by the fleet they ran, each under its newest run's fleet.
/// Groups come most runs first, then by label, never by result (D-160).
pub fn by_composition(lineages: &[LineageSummary]) -> Vec<CompositionGroup> {
    let mut groups: BTreeMap<String, CompositionGroup> = BTreeMap::new();
    for l in lineages.iter().filter(|l| !l.fleet.is_empty()) {
        let label = fleet_label(&l.fleet);
        let g = groups.entry(label.clone()).or_insert_with(|| CompositionGroup {
            label,
            seats: l.fleet.len(),
            lineages: 0,
            runs: 0,
            tasks: 0,
            accepted: 0,
            rework_rounds: 0,
            receipt_only: 0,
            usd: Some(0.0),
            per_accepted: None,
        });
        g.lineages += 1;
        g.runs += l.runs;
        g.tasks += l.tasks;
        g.accepted += l.accepted;
        g.rework_rounds += l.rework_rounds;
        g.receipt_only += l.receipt_only;
        g.usd = g.usd.zip(l.usd).map(|(a, b)| a + b);
    }
    let mut out: Vec<CompositionGroup> = groups.into_values().collect();
    for g in &mut out {
        g.per_accepted = g.usd.filter(|_| g.accepted > 0).map(|usd| usd / f64::from(g.accepted));
    }
    out.sort_by(|a, b| b.runs.cmp(&a.runs).then_with(|| a.label.cmp(&b.label)));
    out
}

/// Input and output tokens as the vendor counted them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct TokenPair {
    pub input: u64,
    pub output: u64,
}

impl TokenPair {
    fn add(&mut self, o: TokenPair) {
        self.input += o.input;
        self.output += o.output;
    }
}

/// One model call: when it happened and what it counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call {
    pub at_ms: i64,
    pub tokens: TokenPair,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GoalGroup {
    pub goal: Option<u64>,
    pub title: Option<String>,
    pub tasks: u32,
    pub accepted: u32,
    pub rework_rounds: u32,
    pub receipt_only: u32,
    pub seats: Vec<PaneId>,
    /// Tokens in the windows of this goal's tasks; `None` when any seat that
    /// worked on it has no per-call timeline (codex, cursor): unavailable, not zero.
    pub tokens: Option<TokenPair>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct GoalComparison {
    pub groups: Vec<GoalGroup>,
    /// Per seat, tokens in no task's window (review work, planning, idle turns).
    pub unattributed: Vec<(PaneId, TokenPair)>,
}

/// Group a lineage's tasks by their goal and spread each seat's calls over the
/// windows it held tasks.
///
/// **The approximation:** a call belongs to the window of its seat that contains
/// it, and where windows overlap, to the one that started last. A seat that
/// reviews a peer mid-task charges that spend to the task it holds. A call in no
/// window is unattributed and is reported, never dropped. Groups come in goal
/// order, no-goal last.
pub fn by_goal(board: &Scoreboard, timelines: &BTreeMap<PaneId, Vec<Call>>) -> GoalComparison {
    let mut spent: BTreeMap<u64, TokenPair> = BTreeMap::new();
    let mut unattributed = Vec::new();
    for (seat, calls) in timelines {
        let mut windows: Vec<(u64, &Window)> = board
            .tasks
            .iter()
            .flat_map(|t| t.windows.iter().filter(|w| w.seat == *seat).map(move |w| (t.task, w)))
            .collect();
        windows.sort_by_key(|(_, w)| std::cmp::Reverse(w.from_ms));
        let mut loose = TokenPair::default();
        for call in calls {
            let hit = windows.iter().find(|(_, w)| {
                call.at_ms >= w.from_ms && w.to_ms.is_none_or(|end| call.at_ms < end)
            });
            match hit {
                Some((task, _)) => spent.entry(*task).or_default().add(call.tokens),
                None => loose.add(call.tokens),
            }
        }
        unattributed.push((*seat, loose));
    }

    let mut groups: BTreeMap<Option<u64>, GoalGroup> = BTreeMap::new();
    for t in &board.tasks {
        let g = groups.entry(t.parent).or_insert_with(|| GoalGroup {
            goal: t.parent,
            title: t
                .parent
                .and_then(|p| board.goals.iter().find(|g| g.task == p).map(|g| g.outcome.clone())),
            tasks: 0,
            accepted: 0,
            rework_rounds: 0,
            receipt_only: 0,
            seats: Vec::new(),
            tokens: Some(TokenPair::default()),
        });
        g.tasks += 1;
        g.rework_rounds += t.rework_rounds;
        match t.standing {
            Standing::Accepted => g.accepted += 1,
            Standing::ReceiptOnly => g.receipt_only += 1,
            _ => {}
        }
        for seat in &t.claimed_by {
            if !g.seats.contains(seat) {
                g.seats.push(*seat);
            }
        }
        let measured = t.claimed_by.iter().all(|s| timelines.contains_key(s));
        g.tokens = match (g.tokens, measured) {
            (Some(mut sum), true) => {
                sum.add(spent.get(&t.task).copied().unwrap_or_default());
                Some(sum)
            }
            _ => None,
        };
    }
    let mut groups: Vec<GoalGroup> = groups.into_values().collect();
    groups.sort_by_key(|g| (g.goal.is_none(), g.goal));
    for g in &mut groups {
        g.seats.sort();
    }
    GoalComparison { groups, unattributed }
}

// --- setups across runs (WP-38, D-204, D-205, D-206) ------------------------------

/// Tasks a setup needs before a rate is drawn; under it, counts only (D-205).
pub const MIN_N: u32 = 5;

const Z: f64 = 1.96;

/// A Wilson 95% score interval, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Interval {
    pub pct: f64,
    pub lo: f64,
    pub hi: f64,
}

pub fn wilson(k: u32, n: u32) -> Option<Interval> {
    if n == 0 {
        return None;
    }
    let (k, n) = (f64::from(k), f64::from(n));
    let p = k / n;
    let z2 = Z * Z;
    let denom = 1.0 + z2 / n;
    let centre = (p + z2 / (2.0 * n)) / denom;
    let half = Z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denom;
    Some(Interval {
        pct: p * 100.0,
        lo: ((centre - half) * 100.0).max(0.0),
        hi: ((centre + half) * 100.0).min(100.0),
    })
}

/// `k` of `n`, with its interval once `n` reaches [`MIN_N`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Measure {
    pub k: u32,
    pub n: u32,
    pub interval: Option<Interval>,
}

impl Measure {
    fn of(k: u32, n: u32) -> Self {
        Measure { k, n, interval: if n >= MIN_N { wilson(k, n) } else { None } }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Orch,
    Worker,
}

/// One setup: role, harness and model as the runs recorded them. An orch row's
/// `confirmed` is goals met over goals opened and it has no rework or check gap.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetupRow {
    pub role: Role,
    pub harness: Option<String>,
    pub model: Option<String>,
    pub n: u32,
    /// Runs this setup was credited at least one task or goal in.
    pub runs: u32,
    pub enough: bool,
    pub confirmed: Measure,
    pub rework: Option<Measure>,
    pub check_gap: Option<Measure>,
    pub interventions: Interventions,
    pub cost: Cost,
    /// Median milliseconds from taken up to met over confirmed tasks; `None` when
    /// there are none, and always for an orch row (a goal carries no verdict).
    pub median_ms: Option<i64>,
}

/// The operator's messages, comments and flags aimed at a setup's seats or tasks.
/// `k` of `n` tasks (goals for orch) were touched.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Interventions {
    pub total: u32,
    pub per_task: f64,
    pub k: u32,
    pub n: u32,
}

/// The unit a seat's spend in one run is in. Units are never summed together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpendKind {
    /// The vendor's list price, in USD.
    Priced,
    /// Tokens the vendor counted, and no price.
    TokensOnly,
    /// A vendor total that counts more than the work (re-sent context).
    NotComparable,
    NotAvailable,
}

/// One seat's spend in one run, as the shell read it.
#[derive(Debug, Clone, PartialEq)]
pub struct SpendFigure {
    pub pane: PaneId,
    pub run: String,
    pub kind: SpendKind,
    pub usd: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Cost {
    /// Spend of every task the setup took, failed ones included, over confirmed.
    Priced {
        usd: f64,
    },
    TokensOnly,
    NotComparable,
    NotAvailable,
}

/// A run's start and target repo, for the filters.
#[derive(Debug, Clone, PartialEq)]
pub struct RunFact {
    pub run: String,
    pub started_ms: Option<i64>,
    pub repo: Option<String>,
}

/// What the Scoreboard keeps: runs of one repo, started at or after `since_ms`. A run
/// whose repo or start is unknown never matches a filter on it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    pub repo: Option<String>,
    pub since_ms: Option<i64>,
}

impl Filter {
    fn keeps(&self, facts: &[RunFact], run: &str) -> bool {
        let fact = facts.iter().find(|f| f.run == run);
        let repo_ok =
            self.repo.as_ref().is_none_or(|r| fact.and_then(|f| f.repo.as_ref()) == Some(r));
        let time_ok =
            self.since_ms.is_none_or(|t| fact.and_then(|f| f.started_ms).is_some_and(|s| s >= t));
        repo_ok && time_ok
    }
}

/// One lineage as the Scoreboard reads it: its board, its runs and its spend.
pub struct Lineage<'a> {
    pub board: &'a Scoreboard,
    pub runs: &'a [RunFact],
    pub spend: &'a [SpendFigure],
}

/// Where every compared confirmed interval agrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Overlap {
    pub setups: usize,
    pub lo: f64,
    pub hi: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Setups {
    pub rows: Vec<SetupRow>,
    /// Worker tasks counted across all rows.
    pub tasks: u32,
    pub overlap: Option<Overlap>,
    /// Every repo any run was against, whatever the filter.
    pub repos: Vec<String>,
}

#[derive(Default)]
struct Tally {
    n: u32,
    confirmed: u32,
    rework: u32,
    check_gap: u32,
    comments: u32,
    touched: u32,
    durations: Vec<i64>,
    figures: Vec<(SpendKind, Option<f64>)>,
    seen: BTreeSet<(usize, PaneId, String)>,
    runs: BTreeSet<(usize, String)>,
}

fn median(mut v: Vec<i64>) -> Option<i64> {
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    let mid = v.len() / 2;
    Some(if v.len() % 2 == 1 { v[mid] } else { (v[mid - 1] + v[mid]) / 2 })
}

fn cost_of(figures: &[(SpendKind, Option<f64>)], confirmed: u32) -> Cost {
    if confirmed == 0 || figures.is_empty() {
        return Cost::NotAvailable;
    }
    let kinds: BTreeSet<SpendKind> =
        figures.iter().map(|f| f.0).filter(|k| *k != SpendKind::NotAvailable).collect();
    if kinds.len() > 1 {
        return Cost::NotComparable;
    }
    if figures.iter().any(|f| f.0 == SpendKind::NotAvailable) {
        return Cost::NotAvailable;
    }
    match kinds.into_iter().next() {
        Some(SpendKind::Priced) => {
            let usd: Option<f64> = figures.iter().map(|f| f.1).sum();
            usd.map_or(Cost::NotAvailable, |u| Cost::Priced { usd: u / f64::from(confirmed) })
        }
        Some(SpendKind::TokensOnly) => Cost::TokensOnly,
        Some(SpendKind::NotComparable) => Cost::NotComparable,
        _ => Cost::NotAvailable,
    }
}

/// Regroup lineages' boards by setup, unfiltered and with no spend read.
pub fn setups<'a>(boards: impl IntoIterator<Item = &'a Scoreboard>) -> Setups {
    let lineages: Vec<Lineage> =
        boards.into_iter().map(|board| Lineage { board, runs: &[], spend: &[] }).collect();
    setups_filtered(lineages, &Filter::default())
}

/// Regroup lineages' boards by setup. Each board is one lineage, so a reopened run is
/// counted once (D-162); a task is credited to the seat that took it up last (D-161)
/// and kept or dropped by the run of that take-up. Rows come orch first, then by
/// harness and model, never by result.
///
/// A setup's spend is each credited seat's spend in every run it was credited a task
/// in, failed tasks included, and is priced per confirmed task only within one unit.
pub fn setups_filtered<'a>(
    lineages: impl IntoIterator<Item = Lineage<'a>>,
    filter: &Filter,
) -> Setups {
    type Key = (Role, Option<String>, Option<String>);
    let mut groups: BTreeMap<Key, Tally> = BTreeMap::new();
    let mut repos: BTreeSet<String> = BTreeSet::new();
    let mut messages: Vec<(Key, u32)> = Vec::new();
    for (idx, lineage) in lineages.into_iter().enumerate() {
        let Lineage { board, runs, spend } = lineage;
        repos.extend(runs.iter().filter_map(|f| f.repo.clone()));
        let key_of = |pane: PaneId| -> Key {
            let seat = board.seats.iter().find(|s| s.pane == pane);
            let role = if pane.is_orch() { Role::Orch } else { Role::Worker };
            (role, seat.and_then(|s| s.harness.clone()), seat.and_then(|s| s.model.clone()))
        };
        let figure = |pane: PaneId, run: &str| {
            spend
                .iter()
                .find(|f| f.pane == pane && f.run == run)
                .map_or((SpendKind::NotAvailable, None), |f| (f.kind, f.usd))
        };
        let seat_messages = |pane: PaneId, run: &str| {
            board
                .seats
                .iter()
                .find(|s| s.pane == pane)
                .and_then(|s| s.runs.iter().find(|r| r.run == run))
                .map_or(0, |r| r.counts.operator_messages)
        };
        for seat in &board.seats {
            let total: u32 = seat
                .runs
                .iter()
                .filter(|r| filter.keeps(runs, &r.run))
                .map(|r| r.counts.operator_messages)
                .sum();
            if total > 0 {
                messages.push((key_of(seat.pane), total));
            }
        }
        for t in board.tasks.iter().filter(|t| filter.keeps(runs, &t.run)) {
            let g = groups.entry(key_of(t.seat)).or_default();
            g.n += 1;
            g.confirmed += u32::from(t.confirmed);
            g.rework += u32::from(t.rework);
            g.check_gap += u32::from(t.check_gap);
            g.runs.insert((idx, t.run.clone()));
            g.comments += t.interventions;
            g.touched += u32::from(t.interventions > 0 || seat_messages(t.seat, &t.run) > 0);
            if let Some(met) = t.met_ms {
                g.durations.push((met - t.taken_ms).max(0));
            }
            if g.seen.insert((idx, t.seat, t.run.clone())) {
                g.figures.push(figure(t.seat, &t.run));
            }
        }
        for goal in board.goal_findings.iter().filter(|g| filter.keeps(runs, &g.run)) {
            let g = groups.entry(key_of(goal.seat)).or_default();
            g.n += 1;
            g.confirmed += u32::from(goal.met);
            g.runs.insert((idx, goal.run.clone()));
            g.comments += goal.interventions;
            g.touched +=
                u32::from(goal.interventions > 0 || seat_messages(goal.seat, &goal.run) > 0);
            if g.seen.insert((idx, goal.seat, goal.run.clone())) {
                g.figures.push(figure(goal.seat, &goal.run));
            }
        }
    }
    for (key, count) in messages {
        if let Some(g) = groups.get_mut(&key) {
            g.comments += count;
        }
    }

    let rows: Vec<SetupRow> = groups
        .into_iter()
        .map(|((role, harness, model), g)| {
            let worker = role == Role::Worker;
            SetupRow {
                role,
                harness,
                model,
                n: g.n,
                runs: g.runs.len() as u32,
                enough: g.n >= MIN_N,
                confirmed: Measure::of(g.confirmed, g.n),
                rework: worker.then(|| Measure::of(g.rework, g.n)),
                check_gap: worker.then(|| Measure::of(g.check_gap, g.n)),
                interventions: Interventions {
                    total: g.comments,
                    per_task: f64::from(g.comments) / f64::from(g.n.max(1)),
                    k: g.touched,
                    n: g.n,
                },
                cost: cost_of(&g.figures, g.confirmed),
                median_ms: if worker { median(g.durations) } else { None },
            }
        })
        .collect();
    let tasks = rows.iter().filter(|r| r.role == Role::Worker).map(|r| r.n).sum();
    let overlap = confirmed_overlap(&rows);
    Setups { rows, tasks, overlap, repos: repos.into_iter().collect() }
}

/// The band every worker row's confirmed interval shares, when there are at least
/// two rows with enough tasks and every pair overlaps; otherwise `None`, and no
/// comparison is worded.
fn confirmed_overlap(rows: &[SetupRow]) -> Option<Overlap> {
    let ivs: Vec<Interval> = rows
        .iter()
        .filter(|r| r.role == Role::Worker && r.enough)
        .filter_map(|r| r.confirmed.interval)
        .collect();
    if ivs.len() < 2 {
        return None;
    }
    let lo = ivs.iter().map(|i| i.lo).fold(f64::MIN, f64::max);
    let hi = ivs.iter().map(|i| i.hi).fold(f64::MAX, f64::min);
    (lo <= hi).then_some(Overlap { setups: ivs.len(), lo, hi })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::{Kind, TaskBlock};

    const LIN: &str = "lin";
    const W1: PaneId = PaneId::Worker(1);
    const W2: PaneId = PaneId::Worker(2);

    fn block(parent: Option<u64>) -> TaskBlock {
        TaskBlock {
            kind: Kind::Task,
            outcome: "do it".into(),
            technical: vec!["cargo test".into()],
            vision: vec!["v".into()],
            owner: None,
            instructions: None,
            parent,
            converges_on: None,
            reviewer: None,
        }
    }

    fn line(task: u64, from: PaneId, at: i64, run: &str, entry: ChainEntry) -> FleetEvent {
        FleetEvent::Chain { task, from, at, run: run.into(), lineage: LIN.into(), entry }
    }

    fn take() -> ChainEntry {
        ChainEntry::TakenUp { note: None }
    }

    fn receipt(status: &str) -> ChainEntry {
        ChainEntry::Receipt {
            check: "cargo test".into(),
            status: status.into(),
            branch: None,
            commit: None,
            uncommitted: false,
            accepted: true,
            tail: None,
        }
    }

    fn review(met: bool) -> ChainEntry {
        ChainEntry::Reviewed { met, reason: Some("r".into()), requested: true }
    }

    fn release() -> ChainEntry {
        ChainEntry::Released {
            why: "w".into(),
            done: "d".into(),
            left: "l".into(),
            place: "p".into(),
            on_behalf_of: None,
        }
    }

    fn opened(task: u64) -> FleetEvent {
        line(task, PaneId::Orch, 1, "r1", ChainEntry::Opened { block: block(Some(9)) })
    }

    fn one_run() -> Vec<RunBound> {
        vec![RunBound { run: "r1".into(), last_seq: 100 }]
    }

    fn seat(board: &Scoreboard, pane: PaneId) -> &SeatRow {
        board.seats.iter().find(|s| s.pane == pane).expect("seat")
    }

    #[test]
    fn a_met_review_after_the_last_receipt_is_accepted_and_credited_to_the_owner() {
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            line(1, W1, 3, "r1", receipt("exit 0")),
            line(1, W2, 4, "r1", review(true)),
        ];
        let board = tally(&[], &chain, LIN, &one_run());
        let w1 = seat(&board, W1);
        assert_eq!((w1.total.claimed, w1.total.accepted, w1.total.receipts_ok), (1, 1, 1));
        assert_eq!(w1.total.reviews_met, 1);
        assert_eq!(seat(&board, W2).total.reviews_given, 1);
        assert_eq!(board.tasks[0].standing, Standing::Accepted);
        assert_eq!(board.tasks[0].parent, Some(9));
    }

    #[test]
    fn a_passing_receipt_with_no_review_is_receipt_only_not_accepted() {
        let chain =
            vec![opened(1), line(1, W1, 2, "r1", take()), line(1, W1, 3, "r1", receipt("exit 0"))];
        let board = tally(&[], &chain, LIN, &one_run());
        let w1 = seat(&board, W1);
        assert_eq!((w1.total.accepted, w1.total.receipt_only), (0, 1));
    }

    #[test]
    fn not_met_then_a_new_receipt_and_met_is_accepted_with_one_rework_round() {
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            line(1, W1, 3, "r1", receipt("exit 0")),
            line(1, W2, 4, "r1", review(false)),
            line(1, W1, 5, "r1", receipt("exit 0")),
            line(1, W2, 6, "r1", review(true)),
        ];
        let board = tally(&[], &chain, LIN, &one_run());
        let w1 = seat(&board, W1);
        assert_eq!((w1.total.accepted, w1.total.reviews_met, w1.total.reviews_rework), (1, 1, 1));
        assert_eq!(board.tasks[0].rework_rounds, 1);
    }

    #[test]
    fn a_met_review_followed_by_a_new_receipt_is_no_longer_accepted() {
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            line(1, W1, 3, "r1", receipt("exit 0")),
            line(1, W2, 4, "r1", review(true)),
            line(1, W1, 5, "r1", receipt("exit 0")),
        ];
        let board = tally(&[], &chain, LIN, &one_run());
        let w1 = seat(&board, W1);
        assert_eq!((w1.total.accepted, w1.total.receipt_only), (0, 1));
    }

    #[test]
    fn owner_at_time_a_released_then_retaken_task_credits_each_seat_for_its_own_work() {
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            line(1, W1, 3, "r1", release()),
            line(1, W2, 4, "r1", take()),
            line(1, W2, 5, "r1", receipt("exit 0")),
            line(1, PaneId::Orch, 6, "r1", review(true)),
        ];
        let board = tally(&[], &chain, LIN, &one_run());
        let (w1, w2) = (seat(&board, W1), seat(&board, W2));
        assert_eq!((w1.total.claimed, w1.total.released, w1.total.accepted), (1, 1, 0));
        assert_eq!((w2.total.claimed, w2.total.accepted, w2.total.reviews_met), (1, 1, 1));
        assert_eq!(board.tasks[0].seat, W2);
        assert_eq!(board.tasks[0].windows.len(), 2);
        assert_eq!(board.tasks[0].windows[0].to_ms, Some(3));
    }

    #[test]
    fn a_reopened_runs_log_is_counted_once_and_credited_to_the_run_that_added_it() {
        let cmd = |id: &str, to: PaneId| FleetEvent::Command {
            id: id.into(),
            from: PaneId::Orch,
            to,
            command: "/clear".into(),
            why: "w".into(),
            accepted: true,
            detail: None,
        };
        // The child's log repeats the parent's two events and adds one.
        let log = vec![(3, cmd("a", W1)), (5, cmd("b", W1)), (9, cmd("c", W1))];
        let runs = vec![
            RunBound { run: "parent".into(), last_seq: 6 },
            RunBound { run: "child".into(), last_seq: 9 },
        ];
        let board = tally(&log, &[], LIN, &runs);
        let w1 = seat(&board, W1);
        assert_eq!(w1.total.sent_clear, 3);
        assert_eq!(w1.runs[0].counts.sent_clear, 2);
        assert_eq!(w1.runs[1].counts.sent_clear, 1);
    }

    #[test]
    fn a_command_is_counted_only_when_it_reached_a_pty_and_only_for_the_two_allowed() {
        let cmd = |command: &str, accepted| FleetEvent::Command {
            id: "x".into(),
            from: PaneId::Orch,
            to: W1,
            command: command.into(),
            why: "w".into(),
            accepted,
            detail: None,
        };
        let log = vec![
            (1, cmd("/compact", true)),
            (2, cmd("/compact", false)),
            (3, cmd("/compact keep the plan", true)),
        ];
        let board = tally(&log, &[], LIN, &one_run());
        assert_eq!(seat(&board, W1).total.sent_compact, 2);
    }

    #[test]
    fn entries_of_another_lineage_name_the_goal_but_are_not_counted() {
        let other = FleetEvent::Chain {
            task: 1,
            from: W1,
            at: 2,
            run: "x".into(),
            lineage: "elsewhere".into(),
            entry: take(),
        };
        let board = tally(&[], &[opened(1), other], LIN, &one_run());
        assert!(board.seats.is_empty());
        assert!(board.tasks.is_empty());
    }

    #[test]
    fn labels_come_from_the_logs_last_spawn_and_the_operator_is_never_a_seat() {
        let spawn = |pane, model: &str| FleetEvent::PaneState {
            pane,
            from: PaneState::Dead,
            to: PaneState::Spawning,
            harness: Some("claude-code".into()),
            mark: None,
            model: Some(model.into()),
        };
        let say = FleetEvent::Message {
            id: "m".into(),
            from: PaneId::Operator,
            to: W1,
            body: "hi".into(),
            group: None,
            accepted: true,
            detail: None,
        };
        let log = vec![(1, spawn(W1, "sonnet")), (2, spawn(W1, "opus")), (3, say)];
        let board = tally(&log, &[], LIN, &one_run());
        assert_eq!(board.seats.len(), 1);
        assert_eq!(board.seats[0].model.as_deref(), Some("opus"));
    }

    #[test]
    fn a_log_with_nothing_counted_has_no_seats() {
        assert!(tally(&[], &[], LIN, &one_run()).seats.is_empty());
    }

    fn at(task: u64, from: PaneId, at: i64, entry: ChainEntry) -> FleetEvent {
        line(task, from, at, "r1", entry)
    }

    fn goal_nine() -> FleetEvent {
        let mut b = block(None);
        b.kind = Kind::Goal;
        b.outcome = "one grammar".into();
        at(9, PaneId::Orch, 0, ChainEntry::Opened { block: b })
    }

    fn pair(input: u64, output: u64) -> TokenPair {
        TokenPair { input, output }
    }

    fn call(at_ms: i64, input: u64) -> Call {
        Call { at_ms, tokens: pair(input, 1) }
    }

    /// Calls land in the window of the task the seat held; the most recently taken
    /// task wins an overlap; a call in no window is unattributed, not dropped.
    #[test]
    fn spend_is_spread_over_task_windows_and_the_rest_is_unattributed() {
        let chain = vec![
            goal_nine(),
            at(1, PaneId::Orch, 1, ChainEntry::Opened { block: block(Some(9)) }),
            at(2, PaneId::Orch, 1, ChainEntry::Opened { block: block(Some(9)) }),
            at(1, W1, 10, take()),
            at(2, W1, 15, take()),
            at(2, W1, 30, release()),
            at(1, W1, 40, release()),
        ];
        let board = tally(&[], &chain, LIN, &one_run());
        let mut timelines = BTreeMap::new();
        timelines
            .insert(W1, vec![call(5, 100), call(12, 1), call(20, 10), call(35, 1000), call(50, 7)]);
        let cmp = by_goal(&board, &timelines);
        assert_eq!(cmp.groups.len(), 1);
        let g = &cmp.groups[0];
        assert_eq!((g.goal, g.title.as_deref(), g.tasks), (Some(9), Some("one grammar"), 2));
        // Task 1 is held [10, 40) and task 2 [15, 30); where they overlap the later
        // take-up wins, so call 20 is task 2's and calls 12 and 35 are task 1's.
        assert_eq!(g.tokens, Some(pair(1 + 10 + 1000, 3)), "calls 12, 20 and 35 are in windows");
        assert_eq!(cmp.unattributed, vec![(W1, pair(107, 2))], "calls 5 and 50 are in none");
    }

    /// A task on a seat with no per-call timeline is unavailable, not zero.
    #[test]
    fn a_goal_touching_a_seat_with_no_timeline_has_no_token_figure() {
        let chain = vec![
            goal_nine(),
            at(1, PaneId::Orch, 1, ChainEntry::Opened { block: block(Some(9)) }),
            at(1, W2, 10, take()),
        ];
        let board = tally(&[], &chain, LIN, &one_run());
        let cmp = by_goal(&board, &BTreeMap::new());
        assert_eq!(cmp.groups[0].tokens, None);
        assert_eq!(cmp.groups[0].seats, vec![W2]);
    }

    fn summary(runs: usize, usd: Option<f64>, accepted: u32, model: &str) -> LineageSummary {
        let seat = |orch, model: &str| FleetSeat {
            orch,
            harness: Some("claude-code".into()),
            model: Some(model.into()),
        };
        LineageSummary {
            runs,
            fleet: vec![seat(true, "opus"), seat(false, model), seat(false, model)],
            tasks: accepted + 1,
            accepted,
            rework_rounds: 1,
            receipt_only: 0,
            usd,
        }
    }

    /// Lineages with the same fleet share a row; a row never shows a partial sum;
    /// order is by runs, never by result.
    #[test]
    fn composition_rows_merge_by_fleet_and_never_show_a_partial_price() {
        let rows = by_composition(&[
            summary(1, Some(10.0), 2, "sonnet"),
            summary(2, Some(20.0), 3, "sonnet"),
            summary(1, Some(99.0), 9, "haiku"),
            summary(1, None, 1, "haiku"),
        ]);
        assert_eq!(rows.len(), 2);
        let sonnet = &rows[0];
        assert_eq!(sonnet.label, "orch claude-code opus + 2 claude-code sonnet");
        assert_eq!((sonnet.lineages, sonnet.runs, sonnet.accepted, sonnet.seats), (2, 3, 5, 3));
        assert_eq!((sonnet.usd, sonnet.per_accepted), (Some(30.0), Some(6.0)));
        let haiku = &rows[1];
        assert_eq!(haiku.accepted, 10, "the counts still add");
        assert_eq!(
            (haiku.usd, haiku.per_accepted),
            (None, None),
            "one unpriced lineage withholds the sum"
        );
    }

    #[test]
    fn a_row_with_no_accepted_task_has_no_per_task_figure() {
        let rows = by_composition(&[summary(1, Some(10.0), 0, "sonnet")]);
        assert_eq!((rows[0].usd, rows[0].per_accepted), (Some(10.0), None));
    }

    // --- setups (WP-38) ---

    fn status(s: TaskStatus) -> ChainEntry {
        ChainEntry::Status { status: s, note: None }
    }

    fn goal_block() -> TaskBlock {
        TaskBlock { kind: Kind::Goal, parent: None, ..block(None) }
    }

    fn label(mut board: Scoreboard, who: &[(PaneId, &str, &str)]) -> Scoreboard {
        for (pane, harness, model) in who {
            if let Some(seat) = board.seats.iter_mut().find(|s| s.pane == *pane) {
                seat.harness = Some((*harness).into());
                seat.model = Some((*model).into());
            }
        }
        board
    }

    fn row<'a>(s: &'a Setups, role: Role, model: &str) -> &'a SetupRow {
        s.rows
            .iter()
            .find(|r| r.role == role && r.model.as_deref() == Some(model))
            .unwrap_or_else(|| panic!("no {model} row: {:?}", s.rows))
    }

    fn rounded(k: u32, n: u32) -> (i64, i64) {
        let i = wilson(k, n).expect("interval");
        (i.lo.round() as i64, i.hi.round() as i64)
    }

    #[test]
    fn wilson_bounds_match_known_values_in_whole_percent() {
        assert_eq!(rounded(7, 9), (45, 94));
        assert_eq!(rounded(4, 7), (25, 84));
        assert_eq!(rounded(4, 5), (38, 96));
        assert_eq!(rounded(0, 7), (0, 35));
        assert_eq!(rounded(1, 9), (2, 44));
        assert_eq!(rounded(2, 7), (8, 64));
        assert_eq!(rounded(3, 9), (12, 65));
        assert!(wilson(0, 0).is_none());
        assert_eq!(wilson(7, 9).unwrap().pct.round() as i64, 78);
    }

    /// W1 on sonnet, six tasks, counted by hand:
    /// #1 take, exit 0, met: confirmed.
    /// #2 take, exit 0, not met, exit 0, met: confirmed, rework, check gap.
    /// #3 take, release, retake, exit 0, met: confirmed, rework.
    /// #4 take, exit 1: nothing yet.
    /// #5 take, exit 0, met, dropped: a failure, not confirmed.
    /// #6 take only.
    #[test]
    fn each_measure_is_counted_per_task_and_a_dropped_task_is_a_failure() {
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            line(1, W1, 3, "r1", receipt("exit 0")),
            line(1, W2, 4, "r1", review(true)),
            opened(2),
            line(2, W1, 2, "r1", take()),
            line(2, W1, 3, "r1", receipt("exit 0")),
            line(2, W2, 4, "r1", review(false)),
            line(2, W1, 5, "r1", receipt("exit 0")),
            line(2, W2, 6, "r1", review(true)),
            opened(3),
            line(3, W1, 2, "r1", take()),
            line(3, W1, 3, "r1", release()),
            line(3, W1, 4, "r1", take()),
            line(3, W1, 5, "r1", receipt("exit 0")),
            line(3, W2, 6, "r1", review(true)),
            opened(4),
            line(4, W1, 2, "r1", take()),
            line(4, W1, 3, "r1", receipt("exit 1")),
            opened(5),
            line(5, W1, 2, "r1", take()),
            line(5, W1, 3, "r1", receipt("exit 0")),
            line(5, W2, 4, "r1", review(true)),
            line(5, W1, 5, "r1", status(TaskStatus::Dropped)),
            opened(6),
            line(6, W1, 2, "r1", take()),
        ];
        let board = label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let s = setups([&board]);
        let r = row(&s, Role::Worker, "sonnet");
        assert_eq!(r.n, 6);
        assert_eq!(r.runs, 1);
        assert_eq!((r.confirmed.k, r.confirmed.n), (3, 6));
        assert_eq!(r.rework.unwrap().k, 2);
        assert_eq!(r.check_gap.unwrap().k, 1);
        assert!(r.confirmed.interval.is_some());
        assert_eq!(s.tasks, 6);
    }

    #[test]
    fn an_orch_release_is_a_handoff_not_rework() {
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            line(1, PaneId::Orch, 3, "r1", take()),
            line(1, PaneId::Orch, 4, "r1", release()),
            line(1, W1, 5, "r1", take()),
            line(1, W1, 6, "r1", receipt("exit 0")),
            line(1, W2, 7, "r1", review(true)),
        ];
        let board = label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let r = setups([&board]).rows.remove(0);
        assert_eq!((r.confirmed.k, r.rework.unwrap().k), (1, 0));
    }

    #[test]
    fn under_five_tasks_a_row_has_counts_and_no_interval() {
        let chain: Vec<FleetEvent> =
            (1..=4).flat_map(|t| vec![opened(t), line(t, W1, 2, "r1", take())]).collect();
        let four = label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let r = setups([&four]).rows.remove(0);
        assert!(
            !r.enough && r.confirmed.interval.is_none() && r.rework.unwrap().interval.is_none()
        );

        let mut chain = chain;
        chain.extend([opened(5), line(5, W1, 2, "r1", take())]);
        let five = label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let r = setups([&five]).rows.remove(0);
        assert!(
            r.enough && r.confirmed.interval.is_some() && r.check_gap.unwrap().interval.is_some()
        );
    }

    #[test]
    fn a_task_is_credited_to_the_setup_that_took_it_up_last() {
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            line(1, W1, 3, "r1", release()),
            line(1, W2, 4, "r1", take()),
            line(1, W2, 5, "r1", receipt("exit 0")),
            line(1, PaneId::Orch, 6, "r1", review(true)),
        ];
        let board = label(
            tally(&[], &chain, LIN, &one_run()),
            &[(W1, "claude", "sonnet"), (W2, "codex", "gpt")],
        );
        let s = setups([&board]);
        assert_eq!(s.rows.len(), 1, "{:?}", s.rows);
        let r = row(&s, Role::Worker, "gpt");
        assert_eq!((r.n, r.confirmed.k, r.rework.unwrap().k), (1, 1, 1));
    }

    #[test]
    fn a_reopened_lineage_counts_a_task_once_and_lineages_add_up() {
        let two_runs = vec![
            RunBound { run: "r1".into(), last_seq: 10 },
            RunBound { run: "r2".into(), last_seq: 20 },
        ];
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            line(1, W1, 3, "r1", receipt("exit 0")),
            line(1, W1, 12, "r2", take()),
            line(1, W2, 13, "r2", review(true)),
        ];
        let first = label(tally(&[], &chain, LIN, &two_runs), &[(W1, "claude", "sonnet")]);
        let mut other = vec![opened(1), line(1, W1, 2, "r9", take())];
        other = other
            .into_iter()
            .map(|e| match e {
                FleetEvent::Chain { task, from, at, run, entry, .. } => {
                    FleetEvent::Chain { task, from, at, run, lineage: "lin2".into(), entry }
                }
                e => e,
            })
            .collect();
        let second = label(
            tally(&[], &other, "lin2", &[RunBound { run: "r9".into(), last_seq: 5 }]),
            &[(W1, "claude", "sonnet")],
        );
        assert_eq!(row(&setups([&first]), Role::Worker, "sonnet").n, 1);
        let both = setups([&first, &second]);
        let r = row(&both, Role::Worker, "sonnet");
        assert_eq!((r.n, r.confirmed.k), (2, 1));
    }

    #[test]
    fn an_orch_row_is_goals_met_over_goals_opened_with_no_rework_or_check_gap() {
        let goal =
            |n: u64| line(n, PaneId::Orch, 1, "r1", ChainEntry::Opened { block: goal_block() });
        let chain = vec![
            goal(1),
            line(1, PaneId::Orch, 5, "r1", status(TaskStatus::Done)),
            goal(2),
            line(2, PaneId::Orch, 5, "r1", status(TaskStatus::Done)),
            goal(3),
            line(3, PaneId::Orch, 5, "r1", take()),
            opened(4),
            line(4, W1, 2, "r1", take()),
        ];
        let board = label(
            tally(&[], &chain, LIN, &one_run()),
            &[(PaneId::Orch, "claude", "opus"), (W1, "claude", "sonnet")],
        );
        let s = setups([&board]);
        let r = row(&s, Role::Orch, "opus");
        assert_eq!((r.n, r.confirmed.k), (3, 2));
        assert!(r.rework.is_none() && r.check_gap.is_none() && !r.enough);
        assert_eq!(s.rows[0].role, Role::Orch, "orch comes first");
        assert_eq!(s.tasks, 1, "goals are not worker tasks");
    }

    fn worker_rows(confirmed: &[(u32, u32)]) -> Setups {
        let mut chain = Vec::new();
        let mut labels = Vec::new();
        let mut next = 1;
        for (i, (k, n)) in confirmed.iter().enumerate() {
            let pane = PaneId::Worker(i as u8 + 1);
            labels.push((pane, "claude".to_string(), format!("m{i}")));
            for j in 0..*n {
                chain.extend([opened(next), line(next, pane, 2, "r1", take())]);
                if j < *k {
                    chain.extend([
                        line(next, pane, 3, "r1", receipt("exit 0")),
                        line(next, PaneId::Orch, 4, "r1", review(true)),
                    ]);
                }
                next += 1;
            }
        }
        let who: Vec<(PaneId, &str, &str)> =
            labels.iter().map(|(p, h, m)| (*p, h.as_str(), m.as_str())).collect();
        let board = label(tally(&[], &chain, LIN, &one_run()), &who);
        setups([&board])
    }

    #[test]
    fn overlapping_confirmed_intervals_give_a_shared_band_and_a_gap_gives_none() {
        let same = worker_rows(&[(7, 9), (4, 7), (4, 5)]);
        let o = same.overlap.expect("all three overlap");
        assert_eq!(o.setups, 3);
        assert_eq!((o.lo.round() as i64, o.hi.round() as i64), (45, 84));

        let apart = worker_rows(&[(9, 9), (0, 7), (4, 5)]);
        assert!(apart.overlap.is_none(), "{:?}", apart.overlap);

        assert!(worker_rows(&[(7, 9)]).overlap.is_none(), "one row compares to nothing");
        assert!(
            worker_rows(&[(7, 9), (2, 3)]).overlap.is_none(),
            "a row under n = 5 is not compared"
        );
    }

    const OP: PaneId = PaneId::Operator;

    fn confirmed_task(task: u64, pane: PaneId, run: &str, at: i64, took: i64) -> Vec<FleetEvent> {
        vec![
            opened(task),
            line(task, pane, took, run, take()),
            line(task, pane, took + 1, run, receipt("exit 0")),
            line(task, W2, at, run, review(true)),
        ]
    }

    fn figure(pane: PaneId, run: &str, kind: SpendKind, usd: Option<f64>) -> SpendFigure {
        SpendFigure { pane, run: run.into(), kind, usd }
    }

    fn facts(run: &str, started_ms: i64, repo: &str) -> RunFact {
        RunFact { run: run.into(), started_ms: Some(started_ms), repo: Some(repo.into()) }
    }

    fn one(board: &Scoreboard, runs: &[RunFact], spend: &[SpendFigure], f: &Filter) -> Setups {
        setups_filtered([Lineage { board, runs, spend }], f)
    }

    fn msg(from: PaneId, to: PaneId, accepted: bool) -> FleetEvent {
        FleetEvent::Message {
            id: "m".into(),
            from,
            to,
            body: "b".into(),
            group: None,
            accepted,
            detail: None,
        }
    }

    #[test]
    fn interventions_count_operator_messages_comments_and_flags_over_tasks_taken() {
        let mut chain = Vec::new();
        for t in 1..=4 {
            chain.extend([opened(t), line(t, W1, 2, "r1", take())]);
        }
        chain.extend([
            line(1, OP, 3, "r1", ChainEntry::Commented { text: "c".into() }),
            line(1, OP, 4, "r1", ChainEntry::Flagged { reason: "f".into() }),
            line(2, PaneId::Orch, 3, "r1", ChainEntry::Commented { text: "orch".into() }),
        ]);
        let log =
            vec![(1, msg(OP, W1, true)), (2, msg(OP, W1, false)), (3, msg(PaneId::Orch, W1, true))];
        let board = label(tally(&log, &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let r = one(&board, &[], &[], &Filter::default()).rows.remove(0);
        assert_eq!(r.n, 4);
        assert_eq!(r.interventions.total, 3, "two on task 1 and one accepted message");
        assert_eq!(r.interventions.per_task, 0.75);
        assert_eq!(
            (r.interventions.k, r.interventions.n),
            (4, 4),
            "a message to the seat touches the tasks it took in that run"
        );
    }

    #[test]
    fn a_comment_touches_only_its_own_task_when_the_seat_got_no_message() {
        let chain = vec![
            opened(1),
            line(1, W1, 2, "r1", take()),
            opened(2),
            line(2, W1, 2, "r1", take()),
            line(2, OP, 3, "r1", ChainEntry::Commented { text: "c".into() }),
        ];
        let board = label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let r = one(&board, &[], &[], &Filter::default()).rows.remove(0);
        assert_eq!((r.interventions.total, r.interventions.k, r.interventions.n), (1, 1, 2));
    }

    fn priced_board() -> Scoreboard {
        let mut chain = confirmed_task(1, W1, "r1", 10, 2);
        chain.extend([opened(2), line(2, W1, 3, "r1", take())]);
        label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")])
    }

    #[test]
    fn cost_per_accepted_counts_the_spend_of_failed_tasks_too() {
        let board = priced_board();
        let spend = [figure(W1, "r1", SpendKind::Priced, Some(1.0))];
        let r = one(&board, &[], &spend, &Filter::default()).rows.remove(0);
        assert_eq!((r.n, r.confirmed.k), (2, 1));
        assert_eq!(r.cost, Cost::Priced { usd: 1.0 });
    }

    #[test]
    fn cost_never_sums_across_units_and_names_each_unit() {
        let board = priced_board();
        let cost = |spend: &[SpendFigure]| one(&board, &[], spend, &Filter::default()).rows[0].cost;
        assert_eq!(cost(&[figure(W1, "r1", SpendKind::TokensOnly, None)]), Cost::TokensOnly);
        assert_eq!(cost(&[figure(W1, "r1", SpendKind::NotComparable, None)]), Cost::NotComparable);
        assert_eq!(cost(&[figure(W1, "r1", SpendKind::NotAvailable, None)]), Cost::NotAvailable);
        assert_eq!(cost(&[]), Cost::NotAvailable, "no figure read");
        assert_eq!(cost(&[figure(W1, "r1", SpendKind::Priced, None)]), Cost::NotAvailable);

        let mut chain = confirmed_task(1, W1, "r1", 10, 2);
        chain.extend(confirmed_task(2, W1, "r2", 30, 20));
        let runs = vec![
            RunBound { run: "r1".into(), last_seq: 10 },
            RunBound { run: "r2".into(), last_seq: 20 },
        ];
        let board = label(tally(&[], &chain, LIN, &runs), &[(W1, "claude", "sonnet")]);
        let mixed = [
            figure(W1, "r1", SpendKind::Priced, Some(1.0)),
            figure(W1, "r2", SpendKind::TokensOnly, None),
        ];
        let r = one(&board, &[], &mixed, &Filter::default()).rows.remove(0);
        assert_eq!(r.cost, Cost::NotComparable);
        let both = [
            figure(W1, "r1", SpendKind::Priced, Some(1.0)),
            figure(W1, "r2", SpendKind::Priced, Some(0.5)),
        ];
        let r = one(&board, &[], &both, &Filter::default()).rows.remove(0);
        assert_eq!(r.cost, Cost::Priced { usd: 0.75 });
    }

    #[test]
    fn cost_is_not_available_with_no_confirmed_task() {
        let chain = vec![opened(1), line(1, W1, 2, "r1", take())];
        let board = label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let spend = [figure(W1, "r1", SpendKind::Priced, Some(2.0))];
        let r = one(&board, &[], &spend, &Filter::default()).rows.remove(0);
        assert_eq!(r.cost, Cost::NotAvailable);
    }

    #[test]
    fn median_time_runs_from_taken_up_to_met_over_confirmed_tasks_only() {
        let mut chain = confirmed_task(1, W1, "r1", 12, 2);
        chain.extend(confirmed_task(2, W1, "r1", 40, 20));
        chain.extend(confirmed_task(3, W1, "r1", 100, 60));
        chain.extend([opened(4), line(4, W1, 5, "r1", take())]);
        let board = label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let r = one(&board, &[], &[], &Filter::default()).rows.remove(0);
        assert_eq!(r.median_ms, Some(20), "10, 20 and 40, the open task left out");
        chain.extend(confirmed_task(5, W1, "r1", 90, 50));
        let board = label(tally(&[], &chain, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        let r = one(&board, &[], &[], &Filter::default()).rows.remove(0);
        assert_eq!(r.median_ms, Some(30), "10, 20, 40, 40: the middle two average");
        let none = vec![opened(1), line(1, W1, 2, "r1", take())];
        let board = label(tally(&[], &none, LIN, &one_run()), &[(W1, "claude", "sonnet")]);
        assert_eq!(one(&board, &[], &[], &Filter::default()).rows[0].median_ms, None);
    }

    #[test]
    fn filters_change_the_rows_and_n_and_the_repo_list_stays_whole() {
        let mut chain = confirmed_task(1, W1, "r1", 10, 2);
        chain.extend(confirmed_task(2, W1, "r2", 30, 20));
        chain.extend(confirmed_task(3, W1, "r2", 31, 21));
        let runs = vec![
            RunBound { run: "r1".into(), last_seq: 10 },
            RunBound { run: "r2".into(), last_seq: 20 },
        ];
        let board = label(tally(&[], &chain, LIN, &runs), &[(W1, "claude", "sonnet")]);
        let facts = [facts("r1", 1_000, "alpha"), facts("r2", 9_000, "beta")];
        let n = |f: &Filter| one(&board, &facts, &[], f).rows.first().map_or(0, |r| r.n);
        assert_eq!(n(&Filter::default()), 3);
        assert_eq!(n(&Filter { repo: Some("beta".into()), since_ms: None }), 2);
        assert_eq!(n(&Filter { repo: None, since_ms: Some(5_000) }), 2);
        assert_eq!(n(&Filter { repo: Some("alpha".into()), since_ms: Some(5_000) }), 0);
        let empty =
            one(&board, &facts, &[], &Filter { repo: Some("gamma".into()), since_ms: None });
        assert!(empty.rows.is_empty());
        assert_eq!(empty.repos, ["alpha", "beta"]);
    }

    #[test]
    fn a_run_with_no_facts_is_dropped_by_any_filter_and_kept_without_one() {
        let board = label(
            tally(&[], &confirmed_task(1, W1, "r1", 10, 2), LIN, &one_run()),
            &[(W1, "claude", "sonnet")],
        );
        let by_time = Filter { repo: None, since_ms: Some(0) };
        assert!(one(&board, &[], &[], &by_time).rows.is_empty());
        assert_eq!(one(&board, &[], &[], &Filter::default()).rows.len(), 1);
    }

    #[test]
    fn a_run_where_the_setup_only_failed_still_adds_its_spend() {
        let mut chain = confirmed_task(1, W1, "r1", 10, 2);
        chain.extend([opened(2), line(2, W1, 21, "r2", take())]);
        let runs = vec![
            RunBound { run: "r1".into(), last_seq: 10 },
            RunBound { run: "r2".into(), last_seq: 20 },
        ];
        let board = label(tally(&[], &chain, LIN, &runs), &[(W1, "claude", "sonnet")]);
        let spend = [
            figure(W1, "r1", SpendKind::Priced, Some(1.0)),
            figure(W1, "r2", SpendKind::Priced, Some(3.0)),
        ];
        let r = one(&board, &[], &spend, &Filter::default()).rows.remove(0);
        assert_eq!((r.n, r.confirmed.k), (2, 1));
        assert_eq!(r.cost, Cost::Priced { usd: 4.0 });
    }
}
