//! Run limits (D-259): spend, wall-clock time and failed attempts per task, checked by
//! the app and enforced by the pre-tool hook. A breach halts panes at their next tool
//! call (every tool but `fleet`), never a message in flight (D-034), and asks the operator
//! through a needs-you item (D-366).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use fleetor_core::needs_you::{Choice, Item, Kind, Link};
use fleetor_core::pane::PaneId;
use fleetor_core::task::{ChainEntry, TaskRecord};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    pub spend_usd: Option<f64>,
    pub time_min: Option<u64>,
    pub attempts: Option<u32>,
}

impl Default for Limits {
    fn default() -> Self {
        Self { spend_usd: Some(25.0), time_min: None, attempts: Some(3) }
    }
}

/// What the checker read this tick.
#[derive(Debug, Default)]
pub struct Reading {
    /// Priced spend so far; harnesses that report no price add nothing.
    pub spent_usd: f64,
    pub elapsed_min: u64,
    /// Failed `fleet done` receipts per task and seat in this run, less any the
    /// operator allowed past.
    pub failed: Vec<(u64, PaneId, u32)>,
    /// The same, counting every failure; differs from `failed` after an Allow.
    pub total_failed: Vec<(u64, PaneId, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Breach {
    /// The needs-you key: `limit:spend`, `limit:time`, `limit:attempts:<task>`.
    pub key: String,
    /// The halted seat; `None` halts every pane.
    pub seat: Option<PaneId>,
    pub task: Option<u64>,
    pub text: String,
}

impl Breach {
    /// The halt file's name: `all`, or the seat's.
    pub fn scope(&self) -> String {
        self.seat.map_or_else(|| "all".to_string(), |s| s.to_string())
    }
}

pub fn breaches(limits: &Limits, r: &Reading) -> Vec<Breach> {
    let mut out = Vec::new();
    if let Some(cap) = limits.spend_usd.filter(|cap| r.spent_usd >= *cap) {
        out.push(Breach {
            key: "limit:spend".into(),
            seat: None,
            task: None,
            // `+ 0.0` turns the empty sum's -0.0 into 0.0, so it never prints "$-0.00".
            text: format!("Spend reached ${:.2} of the ${cap:.2} limit.", r.spent_usd + 0.0),
        });
    }
    if let Some(cap) = limits.time_min.filter(|cap| r.elapsed_min >= *cap) {
        out.push(Breach {
            key: "limit:time".into(),
            seat: None,
            task: None,
            text: format!("The run has gone {}, the limit is {}.", span(r.elapsed_min), span(cap)),
        });
    }
    if let Some(cap) = limits.attempts {
        let mut tasks: BTreeMap<u64, (PaneId, u32)> = BTreeMap::new();
        for &(task, pane, n) in r.failed.iter().filter(|(_, _, n)| *n >= cap) {
            let worst = tasks.entry(task).or_insert((pane, n));
            if n > worst.1 {
                *worst = (pane, n);
            }
        }
        for (task, (pane, n)) in tasks {
            let total =
                r.total_failed.iter().find(|(t, p, _)| *t == task && *p == pane).map_or(n, |f| f.2);
            let failed = if total > n {
                format!("failed {n} more times since you allowed more ({total} in all)")
            } else {
                format!("failed {n} times")
            };
            out.push(Breach {
                key: format!("limit:attempts:{task}"),
                seat: Some(pane),
                task: Some(task),
                text: format!("{pane}'s check on task #{task} {failed}, the limit is {cap}."),
            });
        }
    }
    out
}

fn span(min: u64) -> String {
    match (min / 60, min % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// The next spend cap offered: half again, rounded up to $5.
fn next_spend(cap: f64) -> u64 {
    ((cap * 1.5 / 5.0).ceil() as u64 * 5).max(5)
}

/// The operator's item for `b`: raise the limit, or keep the pause.
pub fn item(b: &Breach, limits: &Limits) -> Item {
    let paused = match b.seat {
        None => "Every pane is paused at its next tool call; messages still go.".to_string(),
        Some(seat) => format!("{seat} is paused at its next tool call; messages still go."),
    };
    let raise = match b.key.as_str() {
        "limit:spend" => limits.spend_usd.map(|cap| {
            let to = next_spend(cap);
            Choice { id: format!("raise-{to}"), label: format!("Raise to ${to}"), draft: None }
        }),
        "limit:time" => limits.time_min.map(|cap| {
            let to = cap + 60;
            Choice {
                id: format!("raise-{to}"),
                label: format!("Raise to {}", span(to)),
                draft: None,
            }
        }),
        _ => limits.attempts.map(|cap| Choice {
            id: "allow".into(),
            label: format!("Allow {cap} more"),
            draft: None,
        }),
    };
    let keep = Choice { id: "keep".into(), label: "Keep paused".into(), draft: None };
    Item {
        key: b.key.clone(),
        kind: Kind::Limit,
        seat: b.seat,
        text: format!("{} {paused}", b.text),
        ask: None,
        choices: raise.into_iter().chain([keep]).collect(),
        link: b.task.map(|number| Link::Task { number }),
        raised_ms: 0,
    }
}

/// Make the halt files match `breaches`: one per scope, the reasons joined, none left over.
pub fn sync_halts(shell: &Path, breaches: &[Breach]) -> Result<(), String> {
    let dir = crate::guardrail::halt_dir(shell);
    let mut want: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for b in breaches {
        want.entry(b.scope()).or_default().push(&b.text);
    }
    if !want.is_empty() {
        std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    for (scope, reasons) in &want {
        let reason = reasons.join(" ");
        let file = dir.join(scope);
        if std::fs::read_to_string(&file).ok().as_deref() != Some(reason.as_str()) {
            crate::safe_write::replace(&file, &reason)?;
        }
    }
    let Ok(entries) = std::fs::read_dir(&dir) else { return Ok(()) };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name == "all" || name.parse::<PaneId>().is_ok();
        if ours && !want.contains_key(&name) {
            release(shell, &name)?;
        }
    }
    Ok(())
}

/// The live run's limits, as the checker reads them and the operator's answers change them.
pub struct Live {
    pub limits: Arc<Mutex<Limits>>,
    /// Failed attempts the operator allowed past, per task and seat.
    forgiven: Mutex<Vec<(u64, PaneId, u32)>>,
    /// Failed attempts at the last check, before forgiveness.
    seen: Mutex<Vec<(u64, PaneId, u32)>>,
    pub wake: tokio::sync::Notify,
}

static LIVE: Mutex<Option<Arc<Live>>> = Mutex::new(None);

impl Live {
    pub fn new(limits: Arc<Mutex<Limits>>) -> Self {
        Self {
            limits,
            forgiven: Mutex::default(),
            seen: Mutex::default(),
            wake: tokio::sync::Notify::new(),
        }
    }

    /// Record `raw` as seen and return it less what the operator allowed past.
    pub fn net_failed(&self, raw: Vec<(u64, PaneId, u32)>) -> Vec<(u64, PaneId, u32)> {
        let forgiven = self.forgiven.lock().map(|f| f.clone()).unwrap_or_default();
        let net = raw
            .iter()
            .map(|&(t, p, n)| {
                let less = forgiven.iter().find(|f| f.0 == t && f.1 == p).map_or(0, |f| f.2);
                (t, p, n.saturating_sub(less))
            })
            .collect();
        if let Ok(mut seen) = self.seen.lock() {
            *seen = raw;
        }
        net
    }

    /// Apply the operator's pick on a `limit:` item, then check again at once.
    pub fn apply(&self, r: &crate::needs_you::Resolution) {
        let to = r.choice.strip_prefix("raise-");
        if let Ok(mut l) = self.limits.lock() {
            match (r.key.as_str(), to) {
                ("limit:spend", Some(to)) => l.spend_usd = to.parse().ok().or(l.spend_usd),
                ("limit:time", Some(to)) => l.time_min = to.parse().ok().or(l.time_min),
                _ => {}
            }
        }
        let task = r.key.strip_prefix("limit:attempts:").and_then(|t| t.parse::<u64>().ok());
        if let (Some(task), "allow") = (task, r.choice.as_str()) {
            let seen = self.seen.lock().map(|s| s.clone()).unwrap_or_default();
            if let Ok(mut forgiven) = self.forgiven.lock() {
                for &(t, p, n) in seen.iter().filter(|s| s.0 == task) {
                    forgiven.retain(|f| !(f.0 == t && f.1 == p));
                    forgiven.push((t, p, n));
                }
            }
        }
        self.wake.notify_one();
    }
}

/// Set when a fleet starts, cleared at teardown.
pub fn set_live(live: Option<Arc<Live>>) {
    if let Ok(mut slot) = LIVE.lock() {
        *slot = live;
    }
}

pub fn live() -> Option<Arc<Live>> {
    LIVE.lock().ok()?.clone()
}

/// The needs-you handler for `limit:` keys, registered at startup.
pub fn on_resolved(r: &crate::needs_you::Resolution) {
    if let Some(live) = live() {
        live.apply(r);
    }
}

/// The order's limits to apply when its approval or an accepted amendment is newer than
/// `applied`, with the mark to remember. `None` before approval or when nothing changed.
pub fn order_update(
    view: &fleetor_core::order::OrderView,
    applied: Option<&str>,
) -> Option<(String, fleetor_core::order::Limits)> {
    use fleetor_core::order::{AmendmentStatus, OrderStatus};
    if view.status != OrderStatus::Approved {
        return None;
    }
    let accepted = view.amendments.iter().filter(|a| a.status == AmendmentStatus::Accepted);
    let mark = format!("{}:{}", view.approved.as_ref().map_or(0, |a| a.draft), accepted.count());
    (applied != Some(mark.as_str())).then(|| (mark, view.body.limits.clone().unwrap_or_default()))
}

/// The order's limits over `current`: a limit the order leaves out keeps its value (D-367).
pub fn with_order(current: Limits, order: &fleetor_core::order::Limits) -> Limits {
    Limits {
        spend_usd: order.spend_usd.or(current.spend_usd),
        time_min: order.time_min.or(current.time_min),
        attempts: order.attempts.or(current.attempts),
    }
}

/// Failed receipts per (task, seat) in `run`: any status other than `exit 0`.
pub fn failed_attempts(records: &[TaskRecord], run: &str) -> Vec<(u64, PaneId, u32)> {
    let mut out: Vec<(u64, PaneId, u32)> = Vec::new();
    for record in records {
        for line in record.chain.iter().filter(|l| l.run == run) {
            let ChainEntry::Receipt { status, .. } = &line.entry else { continue };
            if status == "exit 0" {
                continue;
            }
            match out.iter_mut().find(|(t, p, _)| *t == record.number && *p == line.from) {
                Some(hit) => hit.2 += 1,
                None => out.push((record.number, line.from, 1)),
            }
        }
    }
    out
}

/// Halt `scope` with `reason`; the hook reads it at each pane's next tool call.
pub fn halt(shell: &Path, scope: &str, reason: &str) -> Result<(), String> {
    let dir = crate::guardrail::halt_dir(shell);
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    crate::safe_write::replace(&dir.join(scope), reason)
}

pub fn release(shell: &Path, scope: &str) -> Result<(), String> {
    match std::fs::remove_file(crate::guardrail::halt_dir(shell).join(scope)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// Every halt left from the last run is lifted when a fleet starts.
pub fn clear(shell: &Path) {
    let _ = std::fs::remove_dir_all(crate::guardrail::halt_dir(shell));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_limit_breaches_at_its_cap_and_not_before() {
        let l = Limits { time_min: Some(240), ..Limits::default() };
        let under = Reading {
            spent_usd: 24.99,
            elapsed_min: 239,
            failed: vec![(7, PaneId::Worker(2), 2)],
            ..Default::default()
        };
        assert!(breaches(&l, &under).is_empty());
        let over = Reading {
            spent_usd: 25.0,
            elapsed_min: 240,
            failed: vec![(7, PaneId::Worker(2), 3)],
            ..Default::default()
        };
        let keys: Vec<_> = breaches(&l, &over).into_iter().map(|b| (b.scope(), b.key)).collect();
        assert_eq!(
            keys,
            [
                ("all".into(), "limit:spend".into()),
                ("all".into(), "limit:time".into()),
                ("worker-2".into(), "limit:attempts:7".into())
            ]
        );
    }

    #[test]
    fn a_run_has_no_time_limit_unless_one_is_set() {
        let days = Reading { elapsed_min: 7 * 24 * 60, ..Default::default() };
        assert!(breaches(&Limits::default(), &days).is_empty());
    }

    #[test]
    fn an_absent_limit_never_breaches() {
        let none = Limits { spend_usd: None, time_min: None, attempts: None };
        let r = Reading {
            spent_usd: 1e9,
            elapsed_min: u64::MAX,
            failed: vec![(1, PaneId::Orch, 99)],
            ..Default::default()
        };
        assert!(breaches(&none, &r).is_empty());
    }

    fn spend_breach() -> Breach {
        breaches(&Limits::default(), &Reading { spent_usd: 25.4, ..Default::default() }).remove(0)
    }

    #[test]
    fn a_breach_asks_to_raise_or_keep_and_links_its_task() {
        let l = Limits { time_min: Some(240), ..Limits::default() };
        let it = item(&spend_breach(), &l);
        assert_eq!(it.kind, Kind::Limit);
        assert_eq!(it.seat, None);
        assert!(
            it.text.starts_with("Spend reached $25.40 of the $25.00 limit. Every pane"),
            "{}",
            it.text
        );
        let ids: Vec<_> = it.choices.iter().map(|c| (c.id.as_str(), c.label.as_str())).collect();
        assert_eq!(ids, [("raise-40", "Raise to $40"), ("keep", "Keep paused")]);

        let time = breaches(&l, &Reading { elapsed_min: 250, ..Default::default() }).remove(0);
        assert_eq!(item(&time, &l).choices[0].label, "Raise to 5 h");

        let failed = Reading {
            failed: vec![(7, PaneId::Worker(2), 3), (7, PaneId::Worker(3), 4)],
            ..Default::default()
        };
        let attempts = breaches(&l, &failed);
        assert_eq!(attempts.len(), 1, "one item per task");
        let it = item(&attempts[0], &l);
        assert_eq!(it.seat, Some(PaneId::Worker(3)));
        assert_eq!(it.link, Some(Link::Task { number: 7 }));
        assert_eq!(it.choices[0].id, "allow");
    }

    fn resolution(key: &str, choice: &str) -> crate::needs_you::Resolution {
        crate::needs_you::Resolution { key: key.into(), choice: choice.into(), note: None }
    }

    #[test]
    fn the_operators_pick_raises_the_cap_or_allows_more_attempts() {
        let live = Live::new(Arc::new(Mutex::new(Limits::default())));
        live.apply(&resolution("limit:spend", "raise-40"));
        live.apply(&resolution("limit:time", "raise-300"));
        live.apply(&resolution("limit:spend", "keep"));
        let l = *live.limits.lock().unwrap();
        assert_eq!((l.spend_usd, l.time_min, l.attempts), (Some(40.0), Some(300), Some(3)));

        let raw = vec![(7, PaneId::Worker(2), 3), (8, PaneId::Worker(1), 3)];
        assert_eq!(live.net_failed(raw.clone()), raw);
        live.apply(&resolution("limit:attempts:7", "allow"));
        assert_eq!(
            live.net_failed(vec![(7, PaneId::Worker(2), 4), (8, PaneId::Worker(1), 3)]),
            [(7, PaneId::Worker(2), 1), (8, PaneId::Worker(1), 3)]
        );
    }

    #[test]
    fn halts_follow_the_breaches() {
        let shell = std::env::temp_dir().join(format!("fleetor-sync-{}", std::process::id()));
        let dir = crate::guardrail::halt_dir(&shell);
        let attempts = Breach {
            key: "limit:attempts:7".into(),
            seat: Some(PaneId::Worker(2)),
            task: Some(7),
            text: "failed".into(),
        };
        sync_halts(&shell, &[spend_breach(), attempts.clone()]).unwrap();
        assert!(dir.join("all").exists() && dir.join("worker-2").exists());
        sync_halts(&shell, &[attempts]).unwrap();
        assert!(!dir.join("all").exists(), "a cleared breach lifts its halt");
        assert_eq!(std::fs::read_to_string(dir.join("worker-2")).unwrap(), "failed");
        sync_halts(&shell, &[]).unwrap();
        assert!(!dir.join("worker-2").exists());
        let _ = std::fs::remove_dir_all(&shell);
    }

    #[test]
    fn the_approved_order_sets_the_limits_it_names_once_per_change() {
        use fleetor_core::order::{Amendment, AmendmentStatus, Approval, OrderStatus, OrderView};
        let mut view = OrderView::default();
        assert_eq!(order_update(&view, None), None, "no order, no change");

        view.status = OrderStatus::Approved;
        view.approved = Some(Approval { draft: 2, at: 1 });
        view.body.limits = Some(fleetor_core::order::Limits {
            spend_usd: Some(15.0),
            time_min: None,
            attempts: None,
        });
        let (mark, order) = order_update(&view, None).expect("the approval applies");
        assert_eq!(order_update(&view, Some(&mark)), None, "applied once");
        let l = with_order(Limits { time_min: Some(300), ..Limits::default() }, &order);
        assert_eq!((l.spend_usd, l.time_min, l.attempts), (Some(15.0), Some(300), Some(3)));

        view.amendments.push(Amendment {
            n: 1,
            from: "orch".into(),
            seats: vec![],
            note: String::new(),
            status: AmendmentStatus::Pending,
            at: 2,
            body: None,
            intent: None,
        });
        assert_eq!(order_update(&view, Some(&mark)), None, "a pending amendment changes nothing");
        view.amendments[0].status = AmendmentStatus::Accepted;
        assert!(order_update(&view, Some(&mark)).is_some(), "an accepted one applies again");
    }

    #[test]
    fn a_limit_the_operator_changes_after_approval_takes_effect() {
        use fleetor_core::event::FleetEvent;
        use fleetor_core::order::{fold, Limits as Order, OrderBody};
        let from = PaneId::Operator;
        let body = |spend: f64| OrderBody {
            check: Some("t".into()),
            limits: Some(Order { spend_usd: Some(spend), ..Order::default() }),
            ..OrderBody::default()
        };
        let mut log = vec![
            FleetEvent::OrderDrafted { draft: 1, from: PaneId::Orch, at: 1, body: body(15.0) },
            FleetEvent::OrderApproved { draft: 1, from, at: 2 },
        ];
        let (mark, _) = order_update(&fold(&log), None).unwrap();
        log.push(FleetEvent::OrderAmended {
            n: 1,
            from,
            at: 3,
            seats: vec![],
            note: "The operator changed the limits.".into(),
            body: Some(body(40.0)),
            intent: None,
        });
        let (_, order) = order_update(&fold(&log), Some(&mark)).expect("the edit applies");
        assert_eq!(with_order(Limits::default(), &order).spend_usd, Some(40.0));
    }

    #[test]
    fn an_empty_spend_prints_zero_and_an_allow_says_more_times() {
        let none = Reading { spent_usd: -0.0, ..Default::default() };
        let spend = breaches(&Limits { spend_usd: Some(0.0), ..Limits::default() }, &none);
        assert_eq!(spend[0].text, "Spend reached $0.00 of the $0.00 limit.");

        let allowed = Reading {
            failed: vec![(7, PaneId::Worker(1), 3)],
            total_failed: vec![(7, PaneId::Worker(1), 6)],
            ..Default::default()
        };
        let text = &breaches(&Limits::default(), &allowed)[0].text;
        assert!(text.contains("failed 3 more times since you allowed more (6 in all)"), "{text}");
    }

    #[test]
    fn halt_and_release_write_the_file_the_hook_reads() {
        let shell = std::env::temp_dir().join(format!("fleetor-limits-{}", std::process::id()));
        halt(&shell, "all", "spend reached $25.00").unwrap();
        let file = crate::guardrail::halt_dir(&shell).join("all");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "spend reached $25.00");
        release(&shell, "all").unwrap();
        assert!(!file.exists());
        release(&shell, "all").expect("releasing twice is fine");
        let _ = std::fs::remove_dir_all(&shell);
    }
}
