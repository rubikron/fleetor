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
    /// The commit of the last receipt, when it named one.
    pub commit: Option<String>,
    /// Accepted fleet messages that quote the task (D-210).
    pub messages: u32,
}

/// A review verdict a seat wrote, and what came after it on the task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub task: u64,
    pub reviewer: PaneId,
    pub met: bool,
    pub run: String,
    pub at: i64,
    /// The commit of the last receipt before the review.
    pub commit: Option<String>,
    /// The task was taken up again, released or set back to planned or in progress.
    pub reopened_after: bool,
    /// A later review of the task was not met.
    pub reworked_after: bool,
}

/// A goal an orch opened, and whether it ended done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GoalFinding {
    pub task: u64,
    pub seat: PaneId,
    pub met: bool,
    pub run: String,
    pub interventions: u32,
    pub messages: u32,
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
    pub verdicts: Vec<Verdict>,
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
    let mut found = Found::default();
    for (number, lines) in by_task {
        replay_task(number, &lines, lineage, &mut credits, &mut seen, &mut found);
    }
    let Found { mut tasks, mut goal_findings, verdicts } = found;
    for (_, event) in log {
        if let FleetEvent::Message { body, accepted: true, .. } = event {
            for t in tasks.iter_mut().filter(|t| quotes_task(body, t.task)) {
                t.messages += 1;
            }
            for g in goal_findings.iter_mut().filter(|g| quotes_task(body, g.task)) {
                g.messages += 1;
            }
        }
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

    Scoreboard { runs: order, seats, tasks, goals, goal_findings, verdicts }
}

#[derive(Default)]
struct Found {
    tasks: Vec<TaskFinding>,
    goal_findings: Vec<GoalFinding>,
    verdicts: Vec<Verdict>,
}

fn replay_task(
    number: u64,
    lines: &[&FleetEvent],
    lineage: &str,
    credits: &mut Vec<(PaneId, String, Count)>,
    seen: &mut BTreeSet<PaneId>,
    found: &mut Found,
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
    let mut commit: Option<String> = None;
    let mut mine: Vec<Verdict> = Vec::new();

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
                reopen(&mut mine);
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
                reopen(&mut mine);
                let who = on_behalf_of.unwrap_or(*from);
                seen.insert(who);
                credits.push((who, run.clone(), Count::Released));
                close_window(&mut windows, *at);
                owner = None;
                released |= !who.is_orch();
                status = TaskStatus::Planned;
            }
            ChainEntry::Status { status: next, .. } => {
                if matches!(next, TaskStatus::Planned | TaskStatus::InProgress) {
                    reopen(&mut mine);
                }
                status = *next;
                if matches!(next, TaskStatus::Done | TaskStatus::Dropped) {
                    close_window(&mut windows, *at);
                }
            }
            ChainEntry::Receipt { status, commit: sha, .. } => {
                commit = sha.clone();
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
                    for v in mine.iter_mut().filter(|v| v.met) {
                        v.reworked_after = true;
                    }
                }
                mine.push(Verdict {
                    task: number,
                    reviewer: *from,
                    met: *met,
                    run: run.clone(),
                    at: *at,
                    commit: commit.clone(),
                    reopened_after: false,
                    reworked_after: false,
                });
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

    found.verdicts.append(&mut mine);
    if let Some(seat) = goal_opener {
        found.goal_findings.push(GoalFinding {
            task: number,
            seat,
            met: status == TaskStatus::Done,
            run: goal_run,
            interventions,
            messages: 0,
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
    found.tasks.push(TaskFinding {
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
        commit,
        messages: 0,
    });
}

fn reopen(verdicts: &mut [Verdict]) {
    for v in verdicts.iter_mut().filter(|v| v.met) {
        v.reopened_after = true;
    }
}

fn close_window(windows: &mut [Window], at: i64) {
    if let Some(open) = windows.last_mut().filter(|w| w.to_ms.is_none()) {
        open.to_ms = Some(at);
    }
}

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// `#n` as a whole token: not inside a word or after another `#`, and not the
/// start of a longer number or word.
pub fn quotes_task(text: &str, n: u64) -> bool {
    let want = n.to_string();
    let bytes = text.as_bytes();
    let mut at = 0;
    while let Some(i) = text[at..].find('#') {
        let hash = at + i;
        let start = hash + 1;
        at = start;
        if hash > 0 && (word(bytes[hash - 1]) || bytes[hash - 1] == b'#') {
            continue;
        }
        let end = start + bytes[start..].iter().take_while(|b| word(**b)).count();
        if text[start..end] == want {
            return true;
        }
    }
    false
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
    pub fn keeps(&self, facts: &[RunFact], run: &str) -> bool {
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
        let key_of = |pane: PaneId| -> Key { key_in(board, pane) };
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

// --- teams: whole fleet compositions (WP-38, D-204, D-205, D-206) ----------------------

/// One seat of a run's fleet as the run recorded it at launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetSeat {
    pub pane: PaneId,
    pub harness: Option<String>,
    pub model: Option<String>,
}

/// The seats a run launched with. A run that recorded none has no fleet here and
/// counts in no team.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFleet {
    pub run: String,
    pub seats: Vec<FleetSeat>,
}

const NOT_RECORDED: &str = "not recorded";

/// A fleet composition's name: the orch part first (`opus orch`), then worker parts
/// as `N× model`, most seats first and then by name. A part is its model slug (the
/// harness when no model was recorded), prefixed with the harness only when that slug
/// runs under two harnesses in this composition. The same fleet names the same in any
/// seat order.
pub fn team_name(seats: &[SetupKey]) -> String {
    let base = |s: &SetupKey| {
        s.2.clone().or_else(|| s.1.clone()).unwrap_or_else(|| NOT_RECORDED.to_string())
    };
    let mut harnesses: BTreeMap<String, BTreeSet<&Option<String>>> = BTreeMap::new();
    for s in seats {
        harnesses.entry(base(s)).or_default().insert(&s.1);
    }
    let part = |s: &SetupKey| {
        let slug = base(s);
        if harnesses[&slug].len() > 1 {
            format!("{} {slug}", s.1.as_deref().unwrap_or(NOT_RECORDED))
        } else {
            slug
        }
    };
    let mut orchs: Vec<String> =
        seats.iter().filter(|s| s.0 == Role::Orch).map(|s| format!("{} orch", part(s))).collect();
    orchs.sort();
    let mut workers: BTreeMap<String, usize> = BTreeMap::new();
    for s in seats.iter().filter(|s| s.0 == Role::Worker) {
        *workers.entry(part(s)).or_default() += 1;
    }
    let mut workers: Vec<(String, usize)> = workers.into_iter().collect();
    workers.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    orchs
        .into_iter()
        .chain(workers.into_iter().map(|(name, n)| format!("{n}\u{d7} {name}")))
        .collect::<Vec<_>>()
        .join(" + ")
}

/// One composition's row. Its tasks are the worker tasks taken up in runs that
/// launched with it; spend is every seat's spend in those runs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TeamRow {
    pub name: String,
    pub seats: usize,
    pub runs: u32,
    pub n: u32,
    pub enough: bool,
    pub confirmed: Measure,
    pub rework: Measure,
    pub interventions: Interventions,
    pub cost: Cost,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Teams {
    pub rows: Vec<TeamRow>,
    pub tasks: u32,
    pub repos: Vec<String>,
}

#[derive(Default)]
struct TeamTally {
    n: u32,
    confirmed: u32,
    rework: u32,
    comments: u32,
    touched: u32,
    figures: Vec<(SpendKind, Option<f64>)>,
    runs: BTreeSet<(usize, String)>,
}

/// Regroup lineages' worker tasks by the fleet their run launched with, kept by
/// `filter`. A task belongs to the run of the take-up that credits it (D-161); a run
/// with no recorded fleet is left out. Rows come most runs first, then by name, never
/// by result (D-160).
///
/// Interventions are every operator message to any seat in a counted run plus the
/// operator's comments and flags on its tasks and goals; a task is touched when it
/// has a comment or its seat was messaged in its run.
pub fn teams_filtered<'a>(
    lineages: impl IntoIterator<Item = (Lineage<'a>, &'a [RunFleet])>,
    filter: &Filter,
) -> Teams {
    let mut groups: BTreeMap<Vec<SetupKey>, TeamTally> = BTreeMap::new();
    let mut repos: BTreeSet<String> = BTreeSet::new();
    let mut goal_comments: Vec<(Vec<SetupKey>, u32)> = Vec::new();
    let key_of = |fleet: &RunFleet| -> Vec<SetupKey> {
        let mut key: Vec<SetupKey> = fleet
            .seats
            .iter()
            .map(|s| {
                let role = if s.pane.is_orch() { Role::Orch } else { Role::Worker };
                (role, s.harness.clone(), s.model.clone())
            })
            .collect();
        key.sort();
        key
    };
    for (idx, (lineage, fleets)) in lineages.into_iter().enumerate() {
        let Lineage { board, runs, spend } = lineage;
        repos.extend(runs.iter().filter_map(|f| f.repo.clone()));
        let messages_in = |run: &str, only: Option<PaneId>| -> u32 {
            board
                .seats
                .iter()
                .filter(|s| only.is_none_or(|p| s.pane == p))
                .filter_map(|s| s.runs.iter().find(|r| r.run == run))
                .map(|r| r.counts.operator_messages)
                .sum()
        };
        for t in board.tasks.iter().filter(|t| filter.keeps(runs, &t.run)) {
            let Some(fleet) = fleets.iter().find(|f| f.run == t.run && !f.seats.is_empty()) else {
                continue;
            };
            let g = groups.entry(key_of(fleet)).or_default();
            g.n += 1;
            g.confirmed += u32::from(t.confirmed);
            g.rework += u32::from(t.rework);
            g.comments += t.interventions;
            g.touched += u32::from(t.interventions > 0 || messages_in(&t.run, Some(t.seat)) > 0);
            if g.runs.insert((idx, t.run.clone())) {
                g.comments += messages_in(&t.run, None);
                for seat in &fleet.seats {
                    g.figures.push(
                        spend
                            .iter()
                            .find(|f| f.pane == seat.pane && f.run == t.run)
                            .map_or((SpendKind::NotAvailable, None), |f| (f.kind, f.usd)),
                    );
                }
            }
        }
        for goal in board.goal_findings.iter().filter(|g| filter.keeps(runs, &g.run)) {
            if let Some(fleet) = fleets.iter().find(|f| f.run == goal.run && !f.seats.is_empty()) {
                goal_comments.push((key_of(fleet), goal.interventions));
            }
        }
    }
    for (key, count) in goal_comments {
        if let Some(g) = groups.get_mut(&key) {
            g.comments += count;
        }
    }

    let mut rows: Vec<TeamRow> = groups
        .into_iter()
        .map(|(key, g)| TeamRow {
            name: team_name(&key),
            seats: key.len(),
            runs: g.runs.len() as u32,
            n: g.n,
            enough: g.n >= MIN_N,
            confirmed: Measure::of(g.confirmed, g.n),
            rework: Measure::of(g.rework, g.n),
            interventions: Interventions {
                total: g.comments,
                per_task: f64::from(g.comments) / f64::from(g.n.max(1)),
                k: g.touched,
                n: g.n,
            },
            cost: cost_of(&g.figures, g.confirmed),
        })
        .collect();
    rows.sort_by(|a, b| b.runs.cmp(&a.runs).then_with(|| a.name.cmp(&b.name)));
    let tasks = rows.iter().map(|r| r.n).sum();
    Teams { rows, tasks, repos: repos.into_iter().collect() }
}

// --- the drill-in: the evidence behind a row (WP-38, D-204, D-205) -------------------

/// A setup as the table keys it.
pub type SetupKey = (Role, Option<String>, Option<String>);

/// Whether a receipt commit is an ancestor of trunk, by (run, commit). A pair that
/// is absent is unknown: the repo could not be read or the commit is not in it.
pub type Trunk = HashMap<(String, String), bool>;

fn key_in(board: &Scoreboard, pane: PaneId) -> SetupKey {
    let seat = board.seats.iter().find(|s| s.pane == pane);
    let role = if pane.is_orch() { Role::Orch } else { Role::Worker };
    (role, seat.and_then(|s| s.harness.clone()), seat.and_then(|s| s.model.clone()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskOutcome {
    Confirmed,
    ConfirmedAfterRework,
    NeededRework,
    Dropped,
    GoalMet,
    Open,
}

fn outcome_of(t: &TaskFinding) -> TaskOutcome {
    match (t.dropped, t.confirmed, t.rework) {
        (true, _, _) => TaskOutcome::Dropped,
        (_, true, true) => TaskOutcome::ConfirmedAfterRework,
        (_, true, false) => TaskOutcome::Confirmed,
        (_, false, true) => TaskOutcome::NeededRework,
        _ => TaskOutcome::Open,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskLine {
    pub task: u64,
    pub title: String,
    pub outcome: TaskOutcome,
    pub run: String,
    /// The shell sets it for a task of the live fleet, the only one the app can open.
    pub open_in_app: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Survival {
    Collecting,
    /// `k` of the `n` confirmed tasks whose commit could be checked reached trunk.
    Reached {
        k: u32,
        n: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Context {
    pub tasks: u32,
    pub messages: u32,
    pub messages_per_task: f64,
    pub clears_compacts: u32,
    pub clears_compacts_per_task: f64,
    pub survival: Survival,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Contradicted {
    Reopened,
    Reworked,
    NotReachedTrunk,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FirstContradiction {
    pub task: u64,
    pub how: Contradicted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reviewer {
    pub gave: u32,
    pub met: u32,
    pub contradicted: u32,
    pub first: Option<FirstContradiction>,
}

/// One line of the guardrail journal (`write_guardrail.py`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardrailLine {
    pub ts: i64,
    pub pane: String,
    pub error: bool,
}

pub fn parse_guardrail_line(line: &str) -> Option<GuardrailLine> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    Some(GuardrailLine {
        ts: v.get("ts")?.as_i64()?,
        pane: v.get("pane")?.as_str()?.to_string(),
        error: v.get("level").and_then(|l| l.as_str()) == Some("error"),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GuardrailExample {
    pub task: Option<u64>,
    pub what: String,
    pub at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Guardrail {
    NotAvailable,
    Read { blocks: u32, tasks: u32, latest: Option<GuardrailExample> },
}

/// Refusals the journal holds for the setup's seats of the live fleet, with the
/// newest as an example, placed on the task whose window for that seat held its time.
/// A failure of the guardrail itself is not a refusal of a write and is not counted.
pub fn guardrail_blocks(
    lines: &[GuardrailLine],
    live: &Scoreboard,
    key: &SetupKey,
    tasks: u32,
) -> Guardrail {
    let ours: Vec<PaneId> =
        live.seats.iter().filter(|s| key_in(live, s.pane) == *key).map(|s| s.pane).collect();
    let mut mine: Vec<(&GuardrailLine, PaneId)> = lines
        .iter()
        .filter(|l| !l.error)
        .filter_map(|l| ours.iter().find(|p| p.to_string() == l.pane).map(|p| (l, *p)))
        .collect();
    mine.sort_by_key(|(l, _)| l.ts);
    let latest = mine.last().map(|(l, pane)| GuardrailExample {
        task: live
            .tasks
            .iter()
            .filter(|t| key_in(live, t.seat) == *key)
            .flat_map(|t| t.windows.iter().map(move |w| (t.task, w)))
            .filter(|(_, w)| {
                w.seat == *pane && l.ts >= w.from_ms && w.to_ms.is_none_or(|end| l.ts < end)
            })
            .max_by_key(|(_, w)| w.from_ms)
            .map(|(task, _)| task),
        what: "write outside worktree refused".into(),
        at_ms: l.ts,
    });
    Guardrail::Read { blocks: mine.len() as u32, tasks, latest }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pairing {
    pub task: u64,
    pub title: String,
    pub this: String,
    pub other: String,
    pub this_what: String,
    pub other_what: String,
}

/// One line of a run's `attention.jsonl` (D-207): a pane's attention word from `ts` on.
/// `word` is `None` when the pane had no signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionLine {
    pub ts: i64,
    pub pane: String,
    pub word: Option<String>,
}

pub fn parse_attention_line(line: &str) -> Option<AttentionLine> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let word = v.get("word")?;
    Some(AttentionLine {
        ts: v.get("ts")?.as_i64()?,
        pane: v.get("pane")?.as_str()?.to_string(),
        word: if word.is_null() { None } else { Some(word.as_str()?.to_string()) },
    })
}

/// A run's launch facts and, when it kept one, its attention record.
pub struct AttendedRun<'a> {
    pub facts: &'a [RunFact],
    pub fleet: &'a RunFleet,
    pub lines: Option<&'a [AttentionLine]>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Availability {
    Collecting,
    Read {
        rate_limited_ms: i64,
        errored_ms: i64,
        /// Panes of this setup that exited before their run ended.
        exited: u32,
        runs: u32,
        /// Rate-limited and errored time over seat time; `None` with no seat time yet.
        share: Option<f64>,
    },
}

/// What the setup's seats spent rate-limited, errored and exited, over the kept runs that
/// recorded attention. A seat's time runs from its first line to its `exited` line, or to
/// the run's last line; so exited time is a count, not a duration, and the share is of
/// time the seat existed.
pub fn availability<'a>(
    runs: impl IntoIterator<Item = AttendedRun<'a>>,
    filter: &Filter,
    key: &SetupKey,
) -> Availability {
    let (mut rate_limited, mut errored, mut seat, mut exited, mut counted) =
        (0i64, 0i64, 0i64, 0u32, 0u32);
    for run in runs {
        let Some(lines) = run.lines else { continue };
        let kept = run.fleet.run.as_str();
        if !filter.keeps(run.facts, kept) {
            continue;
        }
        let ours: Vec<String> = run
            .fleet
            .seats
            .iter()
            .filter(|s| {
                let role = if s.pane.is_orch() { Role::Orch } else { Role::Worker };
                (role, s.harness.clone(), s.model.clone()) == *key
            })
            .map(|s| s.pane.to_string())
            .collect();
        let end = lines.iter().map(|l| l.ts).max().unwrap_or(0);
        let mut any = false;
        for pane in &ours {
            let mut mine: Vec<&AttentionLine> = lines.iter().filter(|l| &l.pane == pane).collect();
            mine.sort_by_key(|l| l.ts);
            let Some(first) = mine.first() else { continue };
            any = true;
            let stop = mine.iter().find(|l| l.word.as_deref() == Some("exited")).map(|l| l.ts);
            if stop.is_some() {
                exited += 1;
            }
            let until = stop.unwrap_or(end);
            seat += (until - first.ts).max(0);
            for (i, l) in mine.iter().enumerate() {
                let next = mine.get(i + 1).map_or(until, |n| n.ts).min(until);
                let span = (next - l.ts).max(0);
                match l.word.as_deref() {
                    Some("rate-limited") => rate_limited += span,
                    Some("errored") => errored += span,
                    _ => {}
                }
            }
        }
        counted += u32::from(any);
    }
    if counted == 0 {
        return Availability::Collecting;
    }
    Availability::Read {
        rate_limited_ms: rate_limited,
        errored_ms: errored,
        exited,
        runs: counted,
        share: (seat > 0).then(|| (rate_limited + errored) as f64 / seat as f64),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetupDetail {
    pub n: u32,
    /// Newest first.
    pub tasks: Vec<TaskLine>,
    pub context: Context,
    pub reviewer: Reviewer,
    pub guardrail: Guardrail,
    pub availability: Availability,
    pub head_to_head: Vec<Pairing>,
}

fn per_task(total: u32, n: u32) -> f64 {
    f64::from(total) / f64::from(n.max(1))
}

/// Survival after trunk: of the confirmed tasks whose receipt commit could be
/// checked, how many reached trunk. Commits that could not be checked are not counted.
pub fn survival(confirmed: &[(String, String)], trunk: &Trunk) -> Survival {
    let known: Vec<bool> = confirmed
        .iter()
        .filter_map(|(run, commit)| trunk.get(&(run.clone(), commit.clone())).copied())
        .collect();
    if known.is_empty() {
        return Survival::Collecting;
    }
    Survival::Reached { k: known.iter().filter(|r| **r).count() as u32, n: known.len() as u32 }
}

/// A seat's verdicts, and the met ones that a reopen, a rework or a commit that
/// never reached trunk contradicted. `first` is the earliest such verdict.
pub fn reviewer_record(verdicts: &[&Verdict], trunk: &Trunk) -> Reviewer {
    let how = |v: &Verdict| {
        if !v.met {
            return None;
        }
        if v.reopened_after {
            return Some(Contradicted::Reopened);
        }
        if v.reworked_after {
            return Some(Contradicted::Reworked);
        }
        let reached = v.commit.as_ref().and_then(|c| trunk.get(&(v.run.clone(), c.clone())));
        (reached == Some(&false)).then_some(Contradicted::NotReachedTrunk)
    };
    let mut bad: Vec<(&Verdict, Contradicted)> =
        verdicts.iter().filter_map(|v| how(v).map(|h| (*v, h))).collect();
    bad.sort_by_key(|(v, _)| (v.at, v.task));
    Reviewer {
        gave: verdicts.len() as u32,
        met: verdicts.iter().filter(|v| v.met).count() as u32,
        contradicted: bad.len() as u32,
        first: bad.first().map(|(v, h)| FirstContradiction { task: v.task, how: *h }),
    }
}

fn phrase(t: &TaskFinding) -> String {
    match outcome_of(t) {
        TaskOutcome::Dropped => "dropped".into(),
        TaskOutcome::Confirmed => "met first review".into(),
        TaskOutcome::ConfirmedAfterRework if t.rework_rounds > 0 => {
            format!("met after {} rework", t.rework_rounds)
        }
        TaskOutcome::ConfirmedAfterRework => "met after a release".into(),
        TaskOutcome::NeededRework if t.rework_rounds > 0 => {
            format!("needed {} rework", t.rework_rounds)
        }
        TaskOutcome::NeededRework => "was released".into(),
        _ if t.standing == Standing::ReceiptOnly => "receipt, no verdict".into(),
        _ => "still open".into(),
    }
}

fn setup_label(key: &SetupKey, other: &SetupKey) -> String {
    let model =
        |k: &SetupKey| k.2.clone().or_else(|| k.1.clone()).unwrap_or_else(|| "not recorded".into());
    if model(key) == model(other) {
        [key.1.as_deref(), key.2.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ")
    } else {
        model(key)
    }
}

/// The (run, commit) pairs whose trunk reach [`setup_detail`] reads: the commits of the
/// setup's confirmed tasks and of its met verdicts. The shell checks them against git.
pub fn trunk_questions<'a>(
    lineages: impl IntoIterator<Item = Lineage<'a>>,
    filter: &Filter,
    key: &SetupKey,
) -> Vec<(String, String)> {
    let mut out: BTreeSet<(String, String)> = BTreeSet::new();
    for Lineage { board, runs, .. } in lineages {
        for t in board.tasks.iter().filter(|t| key_in(board, t.seat) == *key) {
            if let (true, Some(c), true) = (t.confirmed, &t.commit, filter.keeps(runs, &t.run)) {
                out.insert((t.run.clone(), c.clone()));
            }
        }
        for v in board.verdicts.iter().filter(|v| v.met && key_in(board, v.reviewer) == *key) {
            if let (Some(c), true) = (&v.commit, filter.keeps(runs, &v.run)) {
                out.insert((v.run.clone(), c.clone()));
            }
        }
    }
    out.into_iter().collect()
}

/// The evidence behind one setup's row, from the same lineages and filter as the table.
/// Ancestry comes in as `trunk` so the numbers are computed without git.
pub fn setup_detail<'a>(
    lineages: impl IntoIterator<Item = Lineage<'a>>,
    filter: &Filter,
    key: &SetupKey,
    trunk: &Trunk,
) -> SetupDetail {
    let mut lines: Vec<(i64, TaskLine)> = Vec::new();
    let (mut messages, mut clears) = (0, 0);
    let mut confirmed: Vec<(String, String)> = Vec::new();
    let mut verdicts: Vec<&Verdict> = Vec::new();
    type Worked = Vec<(SetupKey, String)>;
    let mut worked: BTreeMap<(String, u64), (String, Worked)> = BTreeMap::new();
    let lineages: Vec<Lineage> = lineages.into_iter().collect();

    for (idx, Lineage { board, runs, .. }) in lineages.iter().enumerate() {
        for seat in board.seats.iter().filter(|s| key_in(board, s.pane) == *key) {
            clears += seat
                .runs
                .iter()
                .filter(|r| filter.keeps(runs, &r.run))
                .map(|r| r.counts.sent_clear + r.counts.sent_compact)
                .sum::<u32>();
        }
        for t in board.tasks.iter().filter(|t| filter.keeps(runs, &t.run)) {
            let credited = key_in(board, t.seat);
            let scope = runs
                .iter()
                .find(|f| f.run == t.run)
                .and_then(|f| f.repo.clone())
                .unwrap_or_else(|| format!("lineage {idx}"));
            let entry =
                worked.entry((scope, t.task)).or_insert_with(|| (t.outcome.clone(), Vec::new()));
            entry.1.push((credited.clone(), phrase(t)));
            for seat in t.claimed_by.iter().filter(|p| **p != t.seat) {
                entry.1.push((key_in(board, *seat), "released it".into()));
            }
            if credited != *key {
                continue;
            }
            messages += t.messages;
            if let (true, Some(c)) = (t.confirmed, &t.commit) {
                confirmed.push((t.run.clone(), c.clone()));
            }
            lines.push((
                t.taken_ms,
                TaskLine {
                    task: t.task,
                    title: t.outcome.clone(),
                    outcome: outcome_of(t),
                    run: t.run.clone(),
                    open_in_app: false,
                },
            ));
        }
        for g in board.goal_findings.iter().filter(|g| filter.keeps(runs, &g.run)) {
            if key_in(board, g.seat) != *key {
                continue;
            }
            messages += g.messages;
            let title = board
                .goals
                .iter()
                .find(|n| n.task == g.task)
                .map(|n| n.outcome.clone())
                .unwrap_or_default();
            lines.push((
                0,
                TaskLine {
                    task: g.task,
                    title,
                    outcome: if g.met { TaskOutcome::GoalMet } else { TaskOutcome::Open },
                    run: g.run.clone(),
                    open_in_app: false,
                },
            ));
        }
        verdicts.extend(
            board
                .verdicts
                .iter()
                .filter(|v| key_in(board, v.reviewer) == *key && filter.keeps(runs, &v.run)),
        );
    }

    lines.sort_by_key(|(at, l)| std::cmp::Reverse((*at, l.task)));
    let tasks: Vec<TaskLine> = lines.into_iter().map(|(_, l)| l).collect();
    let n = tasks.len() as u32;

    let mut head_to_head = Vec::new();
    for ((_, task), (title, sides)) in &worked {
        let Some((_, this_what)) = sides.iter().find(|(k, _)| k == key) else { continue };
        let mut others: Vec<&SetupKey> = Vec::new();
        for (other, what) in sides.iter().filter(|(k, _)| k != key) {
            if others.contains(&other) {
                continue;
            }
            others.push(other);
            head_to_head.push(Pairing {
                task: *task,
                title: title.clone(),
                this: setup_label(key, other),
                other: setup_label(other, key),
                this_what: this_what.clone(),
                other_what: what.clone(),
            });
        }
    }
    head_to_head.sort_by_key(|p| std::cmp::Reverse(p.task));

    SetupDetail {
        n,
        tasks,
        context: Context {
            tasks: n,
            messages,
            messages_per_task: per_task(messages, n),
            clears_compacts: clears,
            clears_compacts_per_task: per_task(clears, n),
            survival: survival(&confirmed, trunk),
        },
        reviewer: reviewer_record(&verdicts, trunk),
        guardrail: Guardrail::NotAvailable,
        availability: Availability::Collecting,
        head_to_head,
    }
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

    // --- the drill-in ---

    const SONNET: &str = "sonnet";
    const OPUS: &str = "opus";

    fn sonnet_key() -> SetupKey {
        (Role::Worker, Some("claude".into()), Some(SONNET.into()))
    }

    fn receipt_at(commit: &str) -> ChainEntry {
        match receipt("exit 0") {
            ChainEntry::Receipt { check, status, branch, uncommitted, accepted, tail, .. } => {
                ChainEntry::Receipt {
                    check,
                    status,
                    branch,
                    commit: Some(commit.into()),
                    uncommitted,
                    accepted,
                    tail,
                }
            }
            other => other,
        }
    }

    fn drill_board(chain: &[FleetEvent], log: &[(i64, FleetEvent)]) -> Scoreboard {
        label(tally(log, chain, LIN, &one_run()), &[(W1, "claude", SONNET), (W2, "claude", OPUS)])
    }

    fn detail_of(board: &Scoreboard, trunk: &Trunk) -> SetupDetail {
        let runs = [facts("r1", 0, "repo")];
        setup_detail(
            [Lineage { board, runs: &runs, spend: &[] }],
            &Filter::default(),
            &sonnet_key(),
            trunk,
        )
    }

    fn said(body: &str) -> (i64, FleetEvent) {
        (
            1,
            FleetEvent::Message {
                id: "m".into(),
                from: PaneId::Orch,
                to: W1,
                body: body.into(),
                group: None,
                accepted: true,
                detail: None,
            },
        )
    }

    fn clear_to(pane: PaneId, command: &str) -> (i64, FleetEvent) {
        (
            2,
            FleetEvent::Command {
                id: "c".into(),
                from: PaneId::Orch,
                to: pane,
                command: command.into(),
                why: "w".into(),
                accepted: true,
                detail: None,
            },
        )
    }

    fn five_tasks() -> Vec<FleetEvent> {
        let mut chain = Vec::new();
        // #1 confirmed first time, #2 confirmed after one rework, #3 needed rework and
        // is still not met, #4 dropped, #5 open.
        chain.extend([opened(1), line(1, W1, 10, "r1", take())]);
        chain
            .extend([line(1, W1, 11, "r1", receipt_at("c1")), line(1, W2, 12, "r1", review(true))]);
        chain.extend([opened(2), line(2, W1, 20, "r1", take())]);
        chain.extend([
            line(2, W1, 21, "r1", receipt("exit 0")),
            line(2, W2, 22, "r1", review(false)),
        ]);
        chain
            .extend([line(2, W1, 23, "r1", receipt_at("c2")), line(2, W2, 24, "r1", review(true))]);
        chain.extend([opened(3), line(3, W1, 30, "r1", take())]);
        chain.extend([
            line(3, W1, 31, "r1", receipt("exit 0")),
            line(3, W2, 32, "r1", review(false)),
        ]);
        chain.extend([opened(4), line(4, W1, 40, "r1", take())]);
        chain.push(line(4, PaneId::Orch, 41, "r1", status(TaskStatus::Dropped)));
        chain.extend([opened(5), line(5, W1, 50, "r1", take())]);
        chain
    }

    #[test]
    fn the_tasks_block_lists_newest_first_with_each_outcome() {
        let board = drill_board(&five_tasks(), &[]);
        let d = detail_of(&board, &Trunk::new());
        let seen: Vec<(u64, TaskOutcome)> = d.tasks.iter().map(|t| (t.task, t.outcome)).collect();
        assert_eq!(
            seen,
            vec![
                (5, TaskOutcome::Open),
                (4, TaskOutcome::Dropped),
                (3, TaskOutcome::NeededRework),
                (2, TaskOutcome::ConfirmedAfterRework),
                (1, TaskOutcome::Confirmed),
            ]
        );
        assert_eq!((d.n, d.tasks[3].title.as_str()), (5, "do it"));
    }

    #[test]
    fn messages_count_only_accepted_whole_token_quotes_of_the_setups_tasks() {
        let mut refused = said("look at #1");
        if let FleetEvent::Message { accepted, .. } = &mut refused.1 {
            *accepted = false;
        }
        let log = vec![
            said("start #1 now"),
            said("#1, then (#2)"),
            said("#12 is another task"),
            said("two for one: #1 and #1"),
            refused,
            clear_to(W1, "/clear"),
            clear_to(W1, "/compact"),
            clear_to(W1, "/model"),
            clear_to(W2, "/clear"),
        ];
        let board = drill_board(&five_tasks(), &log);
        let d = detail_of(&board, &Trunk::new());
        assert_eq!(d.context.messages, 4, "#1 in three messages, #2 in one");
        assert_eq!(d.context.messages_per_task, 0.8);
        assert_eq!(d.context.clears_compacts, 2, "the other seat's /clear and /model are not ours");
        assert_eq!(d.context.clears_compacts_per_task, 0.4);
    }

    fn trunk_of(facts: &[(&str, bool)]) -> Trunk {
        facts.iter().map(|(c, r)| (("r1".to_string(), (*c).to_string()), *r)).collect()
    }

    #[test]
    fn survival_is_collecting_until_a_confirmed_commit_can_be_checked() {
        let board = drill_board(&five_tasks(), &[]);
        assert_eq!(detail_of(&board, &Trunk::new()).context.survival, Survival::Collecting);
        let unreadable = detail_of(&board, &trunk_of(&[("other", true)]));
        assert_eq!(unreadable.context.survival, Survival::Collecting);
        let two = detail_of(&board, &trunk_of(&[("c1", true), ("c2", false)]));
        assert_eq!(two.context.survival, Survival::Reached { k: 1, n: 2 });
        let one_known = detail_of(&board, &trunk_of(&[("c2", true)]));
        assert_eq!(one_known.context.survival, Survival::Reached { k: 1, n: 1 });
        let no_commit = drill_board(
            &[
                opened(1),
                line(1, W1, 2, "r1", take()),
                line(1, W1, 3, "r1", receipt("exit 0")),
                line(1, W2, 4, "r1", review(true)),
            ],
            &[],
        );
        assert_eq!(
            detail_of(&no_commit, &trunk_of(&[("c1", true)])).context.survival,
            Survival::Collecting,
            "a confirmed task with no receipt commit cannot be checked"
        );
    }

    fn reviewed_chain() -> Vec<FleetEvent> {
        let mut chain = Vec::new();
        // #1 met, left alone. #2 met, then taken up again. #3 met, then not met.
        // #4 met, commit d4 never reached trunk. #5 not met. #6 met, d6 reached trunk.
        for (task, base) in [(1, 10), (2, 20), (3, 30), (4, 40), (6, 60)] {
            chain.extend([opened(task), line(task, W2, base, "r1", take())]);
            chain.push(line(task, W2, base + 1, "r1", receipt_at(&format!("d{task}"))));
            chain.push(line(task, W1, base + 2, "r1", review(true)));
        }
        chain.push(line(2, W2, 25, "r1", take()));
        chain.push(line(3, W1, 35, "r1", review(false)));
        chain.extend([opened(5), line(5, W2, 50, "r1", take())]);
        chain.extend([
            line(5, W2, 51, "r1", receipt_at("d5")),
            line(5, W1, 52, "r1", review(false)),
        ]);
        chain
    }

    #[test]
    fn reviewer_record_counts_verdicts_and_names_the_first_contradicted_met_one() {
        let board = drill_board(&reviewed_chain(), &[]);
        let trunk = trunk_of(&[("d1", true), ("d4", false), ("d6", true)]);
        let r = detail_of(&board, &trunk).reviewer;
        assert_eq!((r.gave, r.met), (7, 5), "five met and two not met, all by sonnet");
        assert_eq!(r.contradicted, 3, "#2 reopened, #3 reworked, #4 never reached trunk");
        assert_eq!(r.first, Some(FirstContradiction { task: 2, how: Contradicted::Reopened }));
    }

    #[test]
    fn a_commit_that_could_not_be_checked_does_not_contradict_a_verdict() {
        let board = drill_board(&reviewed_chain(), &[]);
        let r = detail_of(&board, &Trunk::new()).reviewer;
        assert_eq!(r.contradicted, 2, "only the reopen and the rework; trunk is unknown");
        let only_trunk = drill_board(
            &[
                opened(4),
                line(4, W2, 40, "r1", take()),
                line(4, W2, 41, "r1", receipt_at("d4")),
                line(4, W1, 42, "r1", review(true)),
            ],
            &[],
        );
        let r = detail_of(&only_trunk, &trunk_of(&[("d4", false)])).reviewer;
        assert_eq!(
            r.first,
            Some(FirstContradiction { task: 4, how: Contradicted::NotReachedTrunk })
        );
        assert_eq!(detail_of(&only_trunk, &trunk_of(&[("d4", true)])).reviewer.contradicted, 0);
    }

    #[test]
    fn questions_for_git_are_the_confirmed_and_met_commits_of_the_setup_only() {
        let board = drill_board(&reviewed_chain(), &[]);
        let runs = [facts("r1", 0, "repo")];
        let asked = trunk_questions(
            [Lineage { board: &board, runs: &runs, spend: &[] }],
            &Filter::default(),
            &sonnet_key(),
        );
        let commits: Vec<&str> = asked.iter().map(|(_, c)| c.as_str()).collect();
        assert_eq!(commits, ["d1", "d2", "d3", "d4", "d6"], "d5 was not met; opus has no verdict");
    }

    fn live_board() -> Scoreboard {
        drill_board(&five_tasks(), &[])
    }

    fn refusal(ts: i64, pane: &str, error: bool) -> GuardrailLine {
        GuardrailLine { ts, pane: pane.into(), error }
    }

    #[test]
    fn guardrail_blocks_count_our_seats_refusals_and_name_the_latest_on_its_task() {
        let board = live_board();
        let lines = [
            refusal(11, "worker-1", false),
            refusal(21, "worker-1", false),
            refusal(22, "worker-2", false),
            refusal(23, "worker-1", true),
            refusal(900, "worker-1", false),
        ];
        let got = guardrail_blocks(&lines, &board, &sonnet_key(), 5);
        let Guardrail::Read { blocks, tasks, latest } = got else { panic!("{got:?}") };
        assert_eq!((blocks, tasks), (3, 5), "worker-2 is opus and the error is not a refusal");
        let latest = latest.expect("an example");
        assert_eq!((latest.at_ms, latest.task), (900, Some(5)), "worker-1 still held #5");
        let early = guardrail_blocks(&lines[..2], &board, &sonnet_key(), 5);
        let Guardrail::Read { latest, .. } = early else { panic!() };
        assert_eq!(latest.expect("an example").task, Some(2), "at 21 worker-1 held #2");
    }

    #[test]
    fn a_journal_with_no_line_for_the_setup_is_zero_and_unparseable_lines_are_skipped() {
        let board = live_board();
        let got = guardrail_blocks(&[], &board, &sonnet_key(), 5);
        assert_eq!(got, Guardrail::Read { blocks: 0, tasks: 5, latest: None });
        assert!(parse_guardrail_line("not json").is_none());
        assert!(parse_guardrail_line(r#"{"pane":"worker-1"}"#).is_none());
        let line =
            r#"{"ts": 5, "pane": "worker-1", "tool": "Write", "paths": ["/x"], "level": "warn"}"#;
        assert_eq!(parse_guardrail_line(line), Some(refusal(5, "worker-1", false)));
        let bad =
            r#"{"ts": 5, "pane": "worker-1", "tool": "guardrail", "paths": [], "level": "error"}"#;
        assert_eq!(parse_guardrail_line(bad), Some(refusal(5, "worker-1", true)));
    }

    #[test]
    fn head_to_head_pairs_setups_that_worked_one_task_and_is_empty_otherwise() {
        let alone = detail_of(&drill_board(&five_tasks(), &[]), &Trunk::new());
        assert!(alone.head_to_head.is_empty(), "no other setup touched these tasks");

        // #7: sonnet took it, released it, opus took it and was met.
        let chain = vec![
            opened(7),
            line(7, W1, 70, "r1", take()),
            line(7, W1, 71, "r1", release()),
            line(7, W2, 72, "r1", take()),
            line(7, W2, 73, "r1", receipt("exit 0")),
            line(7, PaneId::Orch, 74, "r1", review(true)),
        ];
        let board = drill_board(&chain, &[]);
        let pairs = detail_of(&board, &Trunk::new()).head_to_head;
        assert_eq!(pairs.len(), 1);
        let p = &pairs[0];
        assert_eq!((p.task, p.this.as_str(), p.other.as_str()), (7, "sonnet", "opus"));
        assert_eq!(
            (p.this_what.as_str(), p.other_what.as_str()),
            ("released it", "met after a release")
        );
    }

    #[test]
    fn head_to_head_pairs_one_task_met_in_two_lineages_by_two_setups() {
        let a = drill_board(
            &[
                opened(12),
                line(12, W1, 10, "r1", take()),
                line(12, W1, 11, "r1", receipt("exit 0")),
                line(12, W2, 12, "r1", review(true)),
            ],
            &[],
        );
        let b = label(
            tally(
                &[],
                &[
                    opened(12),
                    line(12, W1, 10, "r2", take()),
                    line(12, W1, 11, "r2", receipt("exit 0")),
                    line(12, W2, 12, "r2", review(false)),
                ],
                LIN,
                &[RunBound { run: "r2".into(), last_seq: 100 }],
            ),
            &[(W1, "claude", OPUS), (W2, "claude", "x")],
        );
        let (fa, fb) = ([facts("r1", 0, "repo")], [facts("r2", 0, "repo")]);
        let lineages = || {
            [
                Lineage { board: &a, runs: &fa, spend: &[] },
                Lineage { board: &b, runs: &fb, spend: &[] },
            ]
        };
        let d = setup_detail(lineages(), &Filter::default(), &sonnet_key(), &Trunk::new());
        assert_eq!(d.head_to_head.len(), 1);
        assert_eq!(
            (d.head_to_head[0].this_what.as_str(), d.head_to_head[0].other_what.as_str()),
            ("met first review", "needed 1 rework")
        );
        let other_repo = [facts("r2", 0, "elsewhere")];
        let apart = [
            Lineage { board: &a, runs: &fa, spend: &[] },
            Lineage { board: &b, runs: &other_repo, spend: &[] },
        ];
        let d = setup_detail(apart, &Filter::default(), &sonnet_key(), &Trunk::new());
        assert!(d.head_to_head.is_empty(), "the same number in another repo is another task");
    }

    #[test]
    fn the_detail_keeps_only_the_runs_the_filter_keeps() {
        let board = drill_board(&five_tasks(), &[]);
        let runs = [facts("r1", 1_000, "repo")];
        let kept = |f: &Filter| {
            setup_detail(
                [Lineage { board: &board, runs: &runs, spend: &[] }],
                f,
                &sonnet_key(),
                &Trunk::new(),
            )
        };
        assert_eq!(kept(&Filter { repo: Some("repo".into()), since_ms: Some(500) }).n, 5);
        assert_eq!(kept(&Filter { repo: Some("other".into()), since_ms: None }).n, 0);
        assert_eq!(kept(&Filter { repo: None, since_ms: Some(2_000) }).reviewer.gave, 0);
    }

    #[test]
    fn an_orch_row_lists_its_goals_and_counts_messages_that_quote_them() {
        let goal = line(9, PaneId::Orch, 1, "r1", ChainEntry::Opened { block: goal_block() });
        let done = line(9, PaneId::Orch, 5, "r1", status(TaskStatus::Done));
        let board = label(
            tally(&[said("how is #9")], &[goal, done], LIN, &one_run()),
            &[(PaneId::Orch, "claude", OPUS)],
        );
        let runs = [facts("r1", 0, "repo")];
        let key = (Role::Orch, Some("claude".into()), Some(OPUS.into()));
        let d = setup_detail(
            [Lineage { board: &board, runs: &runs, spend: &[] }],
            &Filter::default(),
            &key,
            &Trunk::new(),
        );
        assert_eq!(
            (d.tasks.len(), d.tasks[0].outcome, d.context.messages),
            (1, TaskOutcome::GoalMet, 1)
        );
        assert_eq!(d.context.survival, Survival::Collecting);
    }

    // --- teams (WP-38) ---

    fn tseat(role: Role, harness: &str, model: &str) -> SetupKey {
        (role, Some(harness.into()), Some(model.into()))
    }

    #[test]
    fn a_team_is_named_orch_first_then_workers_by_count_and_name_in_any_seat_order() {
        let mut seats = vec![
            tseat(Role::Worker, "claude", "sonnet"),
            tseat(Role::Orch, "claude", "opus"),
            tseat(Role::Worker, "codex", "gpt-5"),
            tseat(Role::Worker, "claude", "sonnet"),
            tseat(Role::Worker, "codex", "gpt-5"),
        ];
        let name = "opus orch + 2\u{d7} gpt-5 + 2\u{d7} sonnet";
        assert_eq!(team_name(&seats), name, "a tie in count breaks by name");
        seats.reverse();
        assert_eq!(team_name(&seats), name);
        seats.rotate_left(2);
        assert_eq!(team_name(&seats), name);

        let more = [
            tseat(Role::Worker, "claude", "zeta"),
            tseat(Role::Worker, "claude", "zeta"),
            tseat(Role::Worker, "claude", "alpha"),
            tseat(Role::Orch, "claude", "opus"),
        ];
        assert_eq!(
            team_name(&more),
            "opus orch + 2\u{d7} zeta + 1\u{d7} alpha",
            "count before name"
        );
    }

    #[test]
    fn a_part_carries_its_harness_only_when_one_model_runs_under_two() {
        let mixed = [
            tseat(Role::Orch, "claude", "opus"),
            tseat(Role::Worker, "claude", "sonnet"),
            tseat(Role::Worker, "claude", "sonnet"),
            tseat(Role::Worker, "opencode", "sonnet"),
        ];
        assert_eq!(
            team_name(&mixed),
            "opus orch + 2\u{d7} claude sonnet + 1\u{d7} opencode sonnet"
        );
        let same_harness =
            [tseat(Role::Orch, "claude", "sonnet"), tseat(Role::Worker, "claude", "sonnet")];
        assert_eq!(team_name(&same_harness), "sonnet orch + 1\u{d7} sonnet");
        let no_model = [
            (Role::Orch, Some("claude".to_string()), Some("opus".to_string())),
            (Role::Worker, Some("cursor".to_string()), None),
            (Role::Worker, None, None),
        ];
        assert_eq!(team_name(&no_model), "opus orch + 1\u{d7} cursor + 1\u{d7} not recorded");
    }

    fn run_fleet(run: &str, seats: &[(PaneId, &str, &str)]) -> RunFleet {
        RunFleet {
            run: run.into(),
            seats: seats
                .iter()
                .map(|(pane, h, m)| FleetSeat {
                    pane: *pane,
                    harness: Some((*h).into()),
                    model: Some((*m).into()),
                })
                .collect(),
        }
    }

    #[test]
    fn runs_with_the_same_fleet_share_a_row_and_a_seat_order_does_not_split_them() {
        let mut chain = Vec::new();
        let mut n = 1;
        for run in ["r1", "r2", "r3"] {
            for _ in 0..2 {
                chain.extend([
                    opened(n),
                    line(n, W1, 2, run, take()),
                    line(n, W1, 3, run, receipt("exit 0")),
                    line(n, PaneId::Orch, 4, run, review(true)),
                ]);
                n += 1;
            }
        }
        chain.extend([
            line(1, OP, 5, "r1", ChainEntry::Commented { text: "c".into() }),
            opened(n),
            line(n, W1, 2, "r3", take()),
        ]);
        let runs = [
            RunBound { run: "r1".into(), last_seq: 10 },
            RunBound { run: "r2".into(), last_seq: 20 },
            RunBound { run: "r3".into(), last_seq: 30 },
        ];
        let log = vec![(1, msg(OP, PaneId::Orch, true))];
        let board = tally(&log, &chain, LIN, &runs);
        let a = [(PaneId::Orch, "claude", "opus"), (W1, "claude", "sonnet")];
        let b = [(W1, "claude", "sonnet"), (PaneId::Orch, "claude", "opus")];
        let c = [(PaneId::Orch, "claude", "opus"), (W1, "claude", "haiku")];
        let fleets = [run_fleet("r1", &a), run_fleet("r2", &b), run_fleet("r3", &c)];
        let facts = [facts("r1", 0, "x"), facts("r2", 1, "x"), facts("r3", 2, "y")];
        let spend = [
            figure(PaneId::Orch, "r1", SpendKind::Priced, Some(1.0)),
            figure(W1, "r1", SpendKind::Priced, Some(1.0)),
            figure(PaneId::Orch, "r2", SpendKind::Priced, Some(1.0)),
            figure(W1, "r2", SpendKind::Priced, Some(1.0)),
        ];
        let lin = || (Lineage { board: &board, runs: &facts, spend: &spend }, &fleets[..]);
        let t = teams_filtered([lin()], &Filter::default());
        assert_eq!(t.rows.len(), 2);
        let opus = &t.rows[0];
        assert_eq!((opus.name.as_str(), opus.runs, opus.n), ("opus orch + 1\u{d7} sonnet", 2, 4));
        assert_eq!((opus.confirmed.k, opus.rework.k), (4, 0));
        assert_eq!((opus.interventions.total, opus.interventions.k), (2, 1));
        assert_eq!(
            opus.cost,
            Cost::Priced { usd: 1.0 },
            "two seats at $1 in each of two runs, over four confirmed"
        );
        let haiku = &t.rows[1];
        assert_eq!(
            (haiku.name.as_str(), haiku.runs, haiku.n, haiku.enough),
            ("opus orch + 1\u{d7} haiku", 1, 3, false)
        );
        assert_eq!(haiku.cost, Cost::NotAvailable, "a fleet with no spend read has no price");
        assert_eq!(t.repos, ["x", "y"]);

        let only_x = Filter { repo: Some("x".into()), since_ms: None };
        let t = teams_filtered([lin()], &only_x);
        assert_eq!((t.rows.len(), t.tasks), (1, 4));
    }

    #[test]
    fn a_run_with_no_recorded_fleet_counts_in_no_team() {
        let chain = vec![opened(1), line(1, W1, 2, "r1", take())];
        let board = tally(&[], &chain, LIN, &one_run());
        let t = teams_filtered(
            [(Lineage { board: &board, runs: &[], spend: &[] }, &[][..])],
            &Filter::default(),
        );
        assert!(t.rows.is_empty());
        let empty = [RunFleet { run: "r1".into(), seats: vec![] }];
        let t = teams_filtered(
            [(Lineage { board: &board, runs: &[], spend: &[] }, &empty[..])],
            &Filter::default(),
        );
        assert!(t.rows.is_empty(), "a manifest with no seats names no team");
    }

    #[test]
    fn team_rows_come_most_runs_first_then_by_name() {
        let mut chain = Vec::new();
        let mut fleets = Vec::new();
        for (i, (run, model)) in
            [("r1", "b"), ("r2", "a"), ("r3", "c"), ("r4", "c")].iter().enumerate()
        {
            chain.extend([opened(i as u64 + 1), line(i as u64 + 1, W1, 2, run, take())]);
            fleets.push(run_fleet(run, &[(PaneId::Orch, "claude", "opus"), (W1, "claude", model)]));
        }
        let runs: Vec<RunBound> =
            (1..=4).map(|i| RunBound { run: format!("r{i}"), last_seq: i * 10 }).collect();
        let board = tally(&[], &chain, LIN, &runs);
        let t = teams_filtered(
            [(Lineage { board: &board, runs: &[], spend: &[] }, &fleets[..])],
            &Filter::default(),
        );
        let names: Vec<&str> = t.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            ["opus orch + 1\u{d7} c", "opus orch + 1\u{d7} a", "opus orch + 1\u{d7} b"]
        );
    }

    fn fleet_seat(pane: PaneId, model: &str) -> FleetSeat {
        FleetSeat { pane, harness: Some("claude".into()), model: Some(model.into()) }
    }

    fn att(ts: i64, pane: &str, word: Option<&str>) -> AttentionLine {
        AttentionLine { ts, pane: pane.into(), word: word.map(str::to_string) }
    }

    fn attended_fleet(run: &str) -> RunFleet {
        RunFleet {
            run: run.into(),
            seats: vec![
                fleet_seat(PaneId::Orch, OPUS),
                fleet_seat(W1, SONNET),
                fleet_seat(W2, SONNET),
            ],
        }
    }

    fn record() -> Vec<AttentionLine> {
        vec![
            att(0, "worker-1", Some("working")),
            att(0, "worker-2", Some("working")),
            att(0, "orch", Some("working")),
            att(60_000, "worker-1", Some("rate-limited")),
            att(180_000, "worker-1", Some("working")),
            att(300_000, "worker-2", Some("errored")),
            att(360_000, "worker-2", Some("exited")),
            att(600_000, "orch", Some("quiet")),
            att(600_000, "worker-2", Some("exited")),
        ]
    }

    #[test]
    fn availability_sums_time_in_each_word_and_shares_it_of_seat_time() {
        let fleet = attended_fleet("r1");
        let runs = [facts("r1", 0, "repo")];
        let lines = record();
        let got = availability(
            [AttendedRun { facts: &runs, fleet: &fleet, lines: Some(&lines) }],
            &Filter::default(),
            &sonnet_key(),
        );
        assert_eq!(
            got,
            Availability::Read {
                rate_limited_ms: 120_000,
                errored_ms: 60_000,
                exited: 1,
                runs: 1,
                share: Some(180_000.0 / 960_000.0),
            },
            "worker-1 is a seat for 600s, worker-2 for 360s until it exited; opus is not counted"
        );
    }

    #[test]
    fn availability_skips_runs_without_a_record_and_runs_the_filter_drops() {
        let fleet = attended_fleet("r1");
        let bare = attended_fleet("r2");
        let other = attended_fleet("r3");
        let runs = [facts("r1", 0, "repo"), facts("r2", 0, "repo"), facts("r3", 0, "elsewhere")];
        let lines = record();
        let all = |f: &Filter| {
            availability(
                [
                    AttendedRun { facts: &runs, fleet: &fleet, lines: Some(&lines) },
                    AttendedRun { facts: &runs, fleet: &bare, lines: None },
                    AttendedRun { facts: &runs, fleet: &other, lines: Some(&lines) },
                ],
                f,
                &sonnet_key(),
            )
        };
        let Availability::Read { runs: n, rate_limited_ms, .. } =
            all(&Filter { repo: Some("repo".into()), since_ms: None })
        else {
            panic!("a record exists")
        };
        assert_eq!((n, rate_limited_ms), (1, 120_000));
        let Availability::Read { runs: n, rate_limited_ms, .. } = all(&Filter::default()) else {
            panic!("a record exists")
        };
        assert_eq!((n, rate_limited_ms), (2, 240_000));
        let none = Filter { repo: Some("nowhere".into()), since_ms: None };
        assert_eq!(all(&none), Availability::Collecting);
    }

    #[test]
    fn availability_is_collecting_with_no_record_and_has_no_share_without_seat_time() {
        let fleet = attended_fleet("r1");
        let runs = [facts("r1", 0, "repo")];
        let key = sonnet_key();
        let none = [AttendedRun { facts: &runs, fleet: &fleet, lines: None }];
        assert_eq!(availability(none, &Filter::default(), &key), Availability::Collecting);
        let once = [att(5, "worker-1", Some("working"))];
        let got = availability(
            [AttendedRun { facts: &runs, fleet: &fleet, lines: Some(&once) }],
            &Filter::default(),
            &key,
        );
        let Availability::Read { share, runs, .. } = got else { panic!("{got:?}") };
        assert_eq!((share, runs), (None, 1));
    }

    #[test]
    fn an_attention_line_parses_a_word_and_a_null_and_refuses_the_rest() {
        assert_eq!(
            parse_attention_line(r#"{"ts": 7, "pane": "worker-1", "word": "errored"}"#),
            Some(att(7, "worker-1", Some("errored")))
        );
        assert_eq!(
            parse_attention_line(r#"{"ts": 7, "pane": "orch", "word": null}"#),
            Some(att(7, "orch", None))
        );
        assert!(parse_attention_line(r#"{"ts": 7, "pane": "orch"}"#).is_none());
        assert!(parse_attention_line("not json").is_none());
    }
}
