//! Run limits (D-259): spend, wall-clock time and failed attempts per task, checked by
//! the app and enforced by the pre-tool hook. A breach halts panes at their next tool
//! call (every tool but `fleet`), never a message in flight (D-034), and asks the operator.

use std::path::Path;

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
        Self { spend_usd: Some(25.0), time_min: Some(240), attempts: Some(3) }
    }
}

/// What the checker read this tick.
#[derive(Debug, Default)]
pub struct Reading {
    /// Priced spend so far; harnesses that report no price add nothing.
    pub spent_usd: f64,
    pub elapsed_min: u64,
    /// Failed `fleet done` receipts per task and seat in this run.
    pub failed: Vec<(u64, PaneId, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Breach {
    /// The needs-you key: `limit:spend`, `limit:time`, `limit:attempts:<task>`.
    pub key: String,
    /// Who is halted: `all`, or one pane's name.
    pub scope: String,
    pub text: String,
}

pub fn breaches(limits: &Limits, r: &Reading) -> Vec<Breach> {
    let mut out = Vec::new();
    if let Some(cap) = limits.spend_usd.filter(|cap| r.spent_usd >= *cap) {
        out.push(Breach {
            key: "limit:spend".into(),
            scope: "all".into(),
            text: format!("spend reached ${:.2} of the ${cap:.2} limit", r.spent_usd),
        });
    }
    if let Some(cap) = limits.time_min.filter(|cap| r.elapsed_min >= *cap) {
        out.push(Breach {
            key: "limit:time".into(),
            scope: "all".into(),
            text: format!("the run has been going {} min, the limit is {cap} min", r.elapsed_min),
        });
    }
    if let Some(cap) = limits.attempts {
        for (task, pane, n) in r.failed.iter().filter(|(_, _, n)| *n >= cap) {
            out.push(Breach {
                key: format!("limit:attempts:{task}"),
                scope: pane.to_string(),
                text: format!(
                    "{pane}'s check on task #{task} failed {n} times, the limit is {cap}"
                ),
            });
        }
    }
    out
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
        let l = Limits::default();
        let under =
            Reading { spent_usd: 24.99, elapsed_min: 239, failed: vec![(7, PaneId::Worker(2), 2)] };
        assert!(breaches(&l, &under).is_empty());
        let over =
            Reading { spent_usd: 25.0, elapsed_min: 240, failed: vec![(7, PaneId::Worker(2), 3)] };
        let keys: Vec<_> = breaches(&l, &over).into_iter().map(|b| (b.key, b.scope)).collect();
        assert_eq!(
            keys,
            [
                ("limit:spend".into(), "all".into()),
                ("limit:time".into(), "all".into()),
                ("limit:attempts:7".into(), "worker-2".into())
            ]
        );
    }

    #[test]
    fn an_absent_limit_never_breaches() {
        let none = Limits { spend_usd: None, time_min: None, attempts: None };
        let r =
            Reading { spent_usd: 1e9, elapsed_min: u64::MAX, failed: vec![(1, PaneId::Orch, 99)] };
        assert!(breaches(&none, &r).is_empty());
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
