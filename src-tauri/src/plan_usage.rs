//! Remaining plan usage per harness (D-304), for S5's status bar. Read from what each
//! harness already writes for its own pane; a harness that exposes nothing shows nothing.
//! Measured in `docs/notes/plan-usage-notes.md`.

use serde::{Deserialize, Serialize};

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

/// One reading per harness among the live seats, from the seat whose reading is freshest.
pub fn read(gauges: &crate::context_gauge::GaugeSources) -> Vec<PlanUsage> {
    let mut out: Vec<PlanUsage> = Vec::new();
    let slots: Vec<u8> = (1..=fleetor_core::pane::SEAT_CEILING).collect();
    for pane in fleetor_core::pane::PaneId::roster(&slots) {
        let Some(source) = gauges.source(pane) else { continue };
        let reading = match source.harness.spec().name {
            "codex" => crate::placement::codex::plan_usage(&source.config_dir),
            "claude-code" => crate::placement::claude_code::plan_usage(&source.config_dir),
            _ => None,
        };
        if let Some(r) = reading {
            if !out.iter().any(|u| u.harness == r.harness) {
                out.push(r);
            }
        }
    }
    out
}
