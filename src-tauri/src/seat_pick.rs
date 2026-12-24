//! Which harness and model each seat starts on (D-248): the best setup on the operator's
//! Scoreboard where there is enough evidence, otherwise a spread across the plans they
//! are logged in to. The gate pre-fills with it and `fleet seat add` reuses it.

use fleetor_core::scoreboard::{Cost, Role, SetupRow};
use serde::Serialize;

/// A harness this machine can run, by name; `orchestrator` when it may take orch's seat.
#[derive(Debug, Clone)]
pub struct Available {
    pub name: String,
    pub orchestrator: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Pick {
    pub harness: String,
    pub model: Option<String>,
    pub why: String,
}

fn rate(k: u32, n: u32) -> f64 {
    if n == 0 {
        0.0
    } else {
        f64::from(k) / f64::from(n)
    }
}

fn cost(row: &SetupRow) -> f64 {
    match row.cost {
        Cost::Priced { usd } => usd,
        _ => f64::INFINITY,
    }
}

/// The best setup for `role` among rows with enough evidence on a harness in `available`.
fn best<'a>(role: Role, available: &[Available], rows: &'a [SetupRow]) -> Option<&'a SetupRow> {
    let runnable =
        |h: &str| available.iter().any(|a| a.name == h && (role == Role::Worker || a.orchestrator));
    rows.iter()
        .filter(|r| r.role == role && r.enough)
        .filter(|r| r.harness.as_deref().is_some_and(runnable))
        .max_by(|a, b| {
            let rework = |r: &SetupRow| r.rework.as_ref().map_or(0.0, |m| rate(m.k, m.n));
            rate(a.confirmed.k, a.confirmed.n)
                .total_cmp(&rate(b.confirmed.k, b.confirmed.n))
                .then(rework(b).total_cmp(&rework(a)))
                .then(cost(b).total_cmp(&cost(a)))
        })
}

/// One seat's pick. `spread` is the seat's index among its role, so seats without
/// evidence go round-robin across the available plans.
pub fn pick_seat(
    role: Role,
    available: &[Available],
    rows: &[SetupRow],
    spread: usize,
) -> Option<Pick> {
    if let Some(row) = best(role, available, rows) {
        let what = if role == Role::Orch { "goals met" } else { "tasks confirmed" };
        return Some(Pick {
            harness: row.harness.clone().unwrap_or_default(),
            model: row.model.clone(),
            why: format!(
                "best on your Scoreboard: {} of {} {what}",
                row.confirmed.k, row.confirmed.n
            ),
        });
    }
    let pool: Vec<&Available> =
        available.iter().filter(|a| role == Role::Worker || a.orchestrator).collect();
    let chosen = pool.get(spread % pool.len().max(1))?;
    let why = if pool.len() > 1 { "spread across your plans" } else { "your logged-in plan" };
    Some(Pick { harness: chosen.name.clone(), model: None, why: why.to_string() })
}

/// orch's pick, then one per worker slot.
pub fn auto_seats(
    available: &[Available],
    rows: &[SetupRow],
    workers: usize,
) -> Option<(Pick, Vec<Pick>)> {
    let orch = pick_seat(Role::Orch, available, rows, 0)?;
    let workers = (0..workers)
        .map(|i| pick_seat(Role::Worker, available, rows, i))
        .collect::<Option<Vec<_>>>()?;
    Some((orch, workers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fleetor_core::scoreboard::{Interventions, Measure};

    fn avail(names: &[(&str, bool)]) -> Vec<Available> {
        names.iter().map(|(n, o)| Available { name: n.to_string(), orchestrator: *o }).collect()
    }

    fn row(role: Role, harness: &str, model: &str, k: u32, n: u32, enough: bool) -> SetupRow {
        SetupRow {
            role,
            harness: Some(harness.to_string()),
            model: Some(model.to_string()),
            n,
            runs: 3,
            enough,
            confirmed: Measure { k, n, interval: None },
            rework: None,
            check_gap: None,
            interventions: Interventions { total: 0, per_task: 0.0, k: 0, n },
            cost: Cost::NotAvailable,
            median_ms: None,
        }
    }

    #[test]
    fn no_history_spreads_workers_across_plans_and_orch_takes_an_orchestrator() {
        let a = avail(&[("claude-code", true), ("opencode", false)]);
        let (orch, workers) = auto_seats(&a, &[], 3).unwrap();
        assert_eq!(orch.harness, "claude-code");
        let names: Vec<_> = workers.iter().map(|p| p.harness.as_str()).collect();
        assert_eq!(names, ["claude-code", "opencode", "claude-code"]);
        assert!(workers.iter().all(|p| p.why == "spread across your plans" && p.model.is_none()));
    }

    #[test]
    fn enough_evidence_picks_the_best_runnable_setup() {
        let a = avail(&[("claude-code", true), ("codex", true)]);
        let rows = [
            row(Role::Worker, "codex", "gpt-6", 9, 10, true),
            row(Role::Worker, "claude-code", "opus", 7, 10, true),
            row(Role::Worker, "opencode", "x", 10, 10, true),
            row(Role::Worker, "claude-code", "sonnet", 3, 3, false),
        ];
        let p = pick_seat(Role::Worker, &a, &rows, 2).unwrap();
        assert_eq!((p.harness.as_str(), p.model.as_deref()), ("codex", Some("gpt-6")));
        assert!(p.why.contains("9 of 10"), "{}", p.why);
    }

    #[test]
    fn orch_never_lands_on_a_workers_only_harness() {
        let a = avail(&[("opencode", false), ("claude-code", true)]);
        let rows = [row(Role::Orch, "opencode", "x", 5, 5, true)];
        assert_eq!(pick_seat(Role::Orch, &a, &rows, 0).unwrap().harness, "claude-code");
    }

    #[test]
    fn nothing_available_picks_nothing() {
        assert!(auto_seats(&[], &[], 3).is_none());
    }
}
