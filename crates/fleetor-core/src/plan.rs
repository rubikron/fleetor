//! What a harness says is left of its plan (D-304).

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
