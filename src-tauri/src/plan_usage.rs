//! Remaining plan usage per harness (D-304), for S5's status bar. Read from what each
//! harness already writes for its own pane; a harness that exposes nothing shows nothing.
//! Measured in `docs/notes/plan-usage-notes.md`.

use fleetor_core::pane::PaneId;
pub use fleetor_core::plan::{PlanUsage, PlanWindow};

use crate::attention::TranscriptTurn;

/// A reading is only as new as the last turn, so a limit whose window has since
/// reset is over.
fn at(mut usage: PlanUsage, now_ms: i64) -> PlanUsage {
    let mut full = usage.windows.iter().filter(|w| w.used_percent >= 100.0).peekable();
    let known = full.peek().is_some();
    usage.reached &= !known || full.any(|w| w.resets_at_ms.is_none_or(|at| at > now_ms));
    usage
}

/// The readings in `now` that differ from the last one logged for their harness (D-516).
/// A reset time that moved by under a minute is the same reading.
pub fn changed(last: &mut Vec<PlanUsage>, now: Vec<PlanUsage>) -> Vec<PlanUsage> {
    let near = |a: Option<i64>, b: Option<i64>| match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < 60_000,
        (a, b) => a == b,
    };
    let same = |a: &PlanUsage, b: &PlanUsage| {
        (&a.plan, a.reached, a.windows.len()) == (&b.plan, b.reached, b.windows.len())
            && a.windows.iter().zip(&b.windows).all(|(a, b)| {
                a.label == b.label
                    && a.used_percent == b.used_percent
                    && near(a.resets_at_ms, b.resets_at_ms)
            })
    };
    let mut out = Vec::new();
    for reading in now {
        match last.iter_mut().find(|u| u.harness == reading.harness) {
            Some(was) if same(was, &reading) => continue,
            Some(was) => *was = reading.clone(),
            None => last.push(reading.clone()),
        }
        out.push(reading);
    }
    out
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
                out.push(at(r, now_ms));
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
            let usage = PlanUsage { harness: "codex".into(), plan: None, windows, reached: true };
            at(usage, 1_000).reached
        };
        assert!(reached(vec![window(100.0, Some(2_000))]));
        assert!(!reached(vec![window(100.0, Some(900)), window(40.0, Some(9_000))]));
        assert!(reached(vec![window(100.0, Some(900)), window(100.0, Some(9_000))]));
        assert!(reached(vec![window(100.0, None)]), "no reset time: still reached");
        assert!(reached(vec![window(40.0, Some(9_000))]), "the vendor's own word");
    }
    #[test]
    fn a_reading_is_logged_when_it_changes_and_once_per_harness() {
        let read = |harness: &str, used_percent, resets_at_ms| PlanUsage {
            harness: harness.into(),
            plan: None,
            windows: vec![PlanWindow { label: "week".into(), used_percent, resets_at_ms }],
            reached: false,
        };
        let mut last = Vec::new();
        let first = vec![read("codex", 40.0, Some(900_000)), read("claude-code", 9.0, None)];
        assert_eq!(changed(&mut last, first.clone()), first);
        let drifted = vec![read("codex", 40.0, Some(901_000)), read("claude-code", 9.0, None)];
        assert!(changed(&mut last, drifted).is_empty(), "the same reading");
        assert!(changed(&mut last, Vec::new()).is_empty(), "no reading is not a change");
        let more = vec![read("codex", 41.0, Some(900_000)), read("claude-code", 9.0, None)];
        assert_eq!(changed(&mut last, more.clone()), more[..1]);
    }
}
