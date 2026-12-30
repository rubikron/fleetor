//! Remaining plan usage per harness (D-304), for S5's status bar. Read from what each
//! harness already writes for its own pane; a harness that exposes nothing shows nothing.
//! Measured in `docs/notes/plan-usage-notes.md`.

use fleetor_core::pane::PaneId;
use serde::{Deserialize, Serialize};

use crate::attention::TranscriptTurn;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanWindow {
    /// "5 h", "week", or the window in minutes when it is neither.
    pub label: String,
    pub used_percent: f64,
    pub resets_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanUsage {
    pub harness: String,
    pub plan: Option<String>,
    pub windows: Vec<PlanWindow>,
    /// The harness says a limit is reached: S5 raises a needs-you item.
    pub reached: bool,
}

impl PlanUsage {
    /// A reading is only as new as the last turn, so a limit whose window has since
    /// reset is over.
    fn at(mut self, now_ms: i64) -> Self {
        let mut full = self.windows.iter().filter(|w| w.used_percent >= 100.0).peekable();
        let known = full.peek().is_some();
        self.reached &= !known || full.any(|w| w.resets_at_ms.is_none_or(|at| at > now_ms));
        self
    }
}

/// Whether `pane` is at a usage limit: its own last turn, else its harness's plan.
/// `None` when neither can say.
pub fn at_limit(gauges: &crate::context_gauge::GaugeSources, pane: PaneId) -> Option<bool> {
    let harness = gauges.source(pane)?.harness.spec().name;
    if let Some(TranscriptTurn::Failed(verdict)) = gauges.attention(pane) {
        if verdict.rate_limited {
            return Some(true);
        }
    }
    read(gauges).into_iter().find(|u| u.harness == harness).map(|u| u.reached)
}

/// When the plan `pane` runs on is usable again: the last reset among its full windows.
pub fn resets_at(gauges: &crate::context_gauge::GaugeSources, pane: PaneId) -> Option<i64> {
    /// A refused turn can leave the last reading just short of full.
    const FULL: f64 = 95.0;
    let harness = gauges.source(pane)?.harness.spec().name;
    let usage = read(gauges).into_iter().find(|u| u.harness == harness)?;
    let full = usage.windows.iter().filter(|w| w.used_percent >= FULL);
    full.filter_map(|w| w.resets_at_ms).max()
}

/// One reading per harness among the live seats, then what moved seats ran before.
pub fn read(gauges: &crate::context_gauge::GaugeSources) -> Vec<PlanUsage> {
    let mut out: Vec<PlanUsage> = Vec::new();
    let now_ms = fleetor_core::time::now_ms();
    for source in gauges.with_past() {
        let reading = match source.harness.spec().name {
            "codex" => crate::placement::codex::plan_usage(&source.config_dir),
            "claude-code" => crate::placement::claude_code::plan_usage(&source.config_dir),
            _ => None,
        };
        if let Some(r) = reading {
            if !out.iter().any(|u| u.harness == r.harness) {
                out.push(r.at(now_ms));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_ends_when_its_window_resets() {
        let window = |used_percent, resets_at_ms| PlanWindow {
            label: "5 h".into(),
            used_percent,
            resets_at_ms,
        };
        let reached = |windows: Vec<PlanWindow>| {
            PlanUsage { harness: "codex".into(), plan: None, windows, reached: true }
                .at(1_000)
                .reached
        };
        assert!(reached(vec![window(100.0, Some(2_000))]));
        assert!(!reached(vec![window(100.0, Some(900)), window(40.0, Some(9_000))]));
        assert!(reached(vec![window(100.0, Some(900)), window(100.0, Some(9_000))]));
        assert!(reached(vec![window(100.0, None)]), "no reset time: still reached");
        assert!(reached(vec![window(40.0, Some(9_000))]), "the vendor's own word");
    }
}
