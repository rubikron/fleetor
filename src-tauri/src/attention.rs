//! Which pane needs the operator (WP-35, D-170..D-175).
//!
//! Observation only. [`fold`] is a pure function from what was seen to one word
//! or none; nothing here writes to a pane, and nothing on the message path reads
//! it (Tier 1.4, D-110).

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use fleetor_core::pane::PaneId;
use serde::Serialize;

use crate::context_gauge::GaugeSources;
use crate::pty::PaneRegistry;

/// How often the shell and the UI re-read attention.
pub const POLL_MS: u64 = 3_000;

/// No paint for longer than this reads as `quiet`.
pub const QUIET_AFTER_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AttentionState {
    Working,
    Idle,
    Quiet,
    RateLimited,
    /// A permission dialog is open in the pane (D-452).
    Permission,
    /// Another harness dialog is on screen and waits for the operator (D-485).
    Dialog,
    Errored,
    Exited,
}

impl AttentionState {
    pub fn needs_operator(self) -> bool {
        matches!(
            self,
            Self::RateLimited | Self::Permission | Self::Dialog | Self::Errored | Self::Exited
        )
    }
}

/// What a harness's own transcript says its last turn ended in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscriptTurn {
    Failed(TranscriptVerdict),
    Ended,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptVerdict {
    pub rate_limited: bool,
    pub error: String,
    pub text: String,
}

/// What the registry saw of one pane's process and output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observed {
    pub last_paint_ms: Option<u64>,
    pub exited: bool,
    /// The harness dialog on screen now (D-485).
    pub dialog: Option<&'static str>,
    pub harness: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneSignals {
    pub now_ms: u64,
    pub observed: Observed,
    pub transcript: Option<TranscriptTurn>,
    /// What an open permission dialog asks for (D-452).
    pub permission: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attention {
    pub state: AttentionState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quiet_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Attention {
    fn of(state: AttentionState) -> Self {
        Self { state, quiet_ms: None, error: None, text: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PaneAttention {
    pub pane: PaneId,
    #[serde(flatten)]
    pub attention: Attention,
}

/// A pane with no signal folds to `None`, which renders nothing.
pub fn fold(signals: &PaneSignals) -> Option<Attention> {
    if signals.observed.exited {
        return Some(Attention::of(AttentionState::Exited));
    }
    if let Some(what) = &signals.permission {
        return Some(Attention {
            text: Some(what.clone()),
            ..Attention::of(AttentionState::Permission)
        });
    }
    if let Some(name) = signals.observed.dialog {
        return Some(Attention {
            text: Some(name.to_string()),
            ..Attention::of(AttentionState::Dialog)
        });
    }
    if let Some(TranscriptTurn::Ended) = signals.transcript {
        return Some(Attention::of(AttentionState::Idle));
    }
    if let Some(TranscriptTurn::Failed(verdict)) = &signals.transcript {
        let state = if verdict.rate_limited {
            AttentionState::RateLimited
        } else {
            AttentionState::Errored
        };
        return Some(Attention {
            error: Some(verdict.error.clone()),
            text: Some(verdict.text.clone()),
            ..Attention::of(state)
        });
    }
    let painted = signals.observed.last_paint_ms?;
    let age = signals.now_ms.saturating_sub(painted);
    if age > QUIET_AFTER_MS {
        Some(Attention { quiet_ms: Some(age), ..Attention::of(AttentionState::Quiet) })
    } else {
        Some(Attention::of(AttentionState::Working))
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Every pane the registry holds, folded; a pane with no signal is `None`.
pub fn sample(registry: &PaneRegistry, gauges: &GaugeSources) -> Vec<(PaneId, Option<Attention>)> {
    sample_at(registry, gauges, now_ms())
}

pub fn sample_at(
    registry: &PaneRegistry,
    gauges: &GaugeSources,
    now: u64,
) -> Vec<(PaneId, Option<Attention>)> {
    registry
        .observed()
        .into_iter()
        .map(|(pane, observed)| {
            let (transcript, permission) = if observed.exited {
                (None, None)
            } else {
                (gauges.attention(pane), gauges.permission(pane))
            };
            (pane, fold(&PaneSignals { now_ms: now, observed, transcript, permission }))
        })
        .collect()
}

pub fn snapshot(registry: &PaneRegistry, gauges: &GaugeSources) -> Vec<PaneAttention> {
    sample(registry, gauges)
        .into_iter()
        .filter_map(|(pane, attention)| Some(PaneAttention { pane, attention: attention? }))
        .collect()
}

/// Remembers each pane's last state so the dock bounces once per change.
#[derive(Default)]
pub struct Tracker(HashMap<PaneId, AttentionState>);

impl Tracker {
    /// Whether any pane just changed into a state that needs the operator.
    /// A pane seen for the first time alerts only if it has already exited.
    pub fn observe(&mut self, snapshot: &[PaneAttention]) -> bool {
        let mut alert = false;
        let mut next = HashMap::new();
        for entry in snapshot {
            let now = entry.attention.state;
            let changed = match self.0.get(&entry.pane) {
                Some(prev) => *prev != now,
                None => now == AttentionState::Exited,
            };
            alert |= changed && now.needs_operator();
            next.insert(entry.pane, now);
        }
        self.0 = next;
        alert
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000;

    fn signals(last_paint_ms: Option<u64>, exited: bool) -> PaneSignals {
        PaneSignals {
            now_ms: NOW,
            observed: Observed { last_paint_ms, exited, dialog: None, harness: "claude-code" },
            transcript: None,
            permission: None,
        }
    }

    #[test]
    fn an_open_permission_dialog_outranks_the_transcript_but_not_an_exit() {
        let asking = |exited| PaneSignals {
            transcript: Some(TranscriptTurn::Ended),
            permission: Some("Bash · git push".into()),
            ..signals(Some(NOW), exited)
        };
        let open = fold(&asking(false)).unwrap();
        assert_eq!(open.state, AttentionState::Permission);
        assert_eq!(open.text.as_deref(), Some("Bash · git push"));
        assert!(open.state.needs_operator());
        assert_eq!(fold(&asking(true)).unwrap().state, AttentionState::Exited);
    }

    fn verdict(rate_limited: bool) -> TranscriptTurn {
        TranscriptTurn::Failed(TranscriptVerdict {
            rate_limited,
            error: "e".into(),
            text: "t".into(),
        })
    }

    fn state(s: &PaneSignals) -> Option<AttentionState> {
        fold(s).map(|a| a.state)
    }

    #[test]
    fn no_signal_folds_to_nothing() {
        assert_eq!(fold(&signals(None, false)), None);
    }

    #[test]
    fn recent_paint_is_working_and_old_paint_is_quiet() {
        assert_eq!(state(&signals(Some(NOW - 1_000), false)), Some(AttentionState::Working));
        assert_eq!(
            state(&signals(Some(NOW - QUIET_AFTER_MS), false)),
            Some(AttentionState::Working),
            "the threshold itself is still working"
        );
        let quiet = fold(&signals(Some(NOW - QUIET_AFTER_MS - 1), false)).unwrap();
        assert_eq!(quiet.state, AttentionState::Quiet);
        assert_eq!(quiet.quiet_ms, Some(QUIET_AFTER_MS + 1));
    }

    #[test]
    fn an_ended_turn_is_idle_whatever_the_paint_says() {
        for painted in [Some(NOW), Some(NOW - QUIET_AFTER_MS - 1), None] {
            let mut s = signals(painted, false);
            s.transcript = Some(TranscriptTurn::Ended);
            let a = fold(&s).unwrap();
            assert_eq!((a.state, a.quiet_ms), (AttentionState::Idle, None));
        }
        let mut s = signals(Some(NOW), true);
        s.transcript = Some(TranscriptTurn::Ended);
        assert_eq!(state(&s), Some(AttentionState::Exited), "exit still wins");
    }

    #[test]
    fn a_paint_time_in_the_future_is_working_not_a_panic() {
        assert_eq!(state(&signals(Some(NOW + 5), false)), Some(AttentionState::Working));
    }

    #[test]
    fn exit_wins_over_everything() {
        let mut s = signals(Some(NOW), true);
        s.transcript = Some(verdict(true));
        assert_eq!(state(&s), Some(AttentionState::Exited));
        assert_eq!(state(&signals(None, true)), Some(AttentionState::Exited));
    }

    #[test]
    fn a_transcript_verdict_wins_over_paint() {
        let mut s = signals(Some(NOW), false);
        s.transcript = Some(verdict(false));
        let a = fold(&s).unwrap();
        assert_eq!(a.state, AttentionState::Errored);
        assert_eq!((a.error.as_deref(), a.text.as_deref()), (Some("e"), Some("t")));
        s.transcript = Some(verdict(true));
        assert_eq!(state(&s), Some(AttentionState::RateLimited));
    }

    fn entry(n: fleetor_core::pane::Slot, state: AttentionState) -> PaneAttention {
        PaneAttention { pane: PaneId::Worker(n), attention: Attention::of(state) }
    }

    #[test]
    fn the_tracker_alerts_once_per_change_into_a_state_that_needs_you() {
        use AttentionState::*;
        let mut t = Tracker::default();
        assert!(!t.observe(&[entry(1, Working)]));
        assert!(!t.observe(&[entry(1, Quiet)]), "working to quiet never alerts");
        assert!(t.observe(&[entry(1, Errored)]));
        assert!(!t.observe(&[entry(1, Errored)]), "an unchanged state does not alert again");
        assert!(t.observe(&[entry(1, Exited)]), "errored to exited is a change");
        assert!(!t.observe(&[entry(1, Exited)]));
    }

    #[test]
    fn the_tracker_alerts_on_a_first_sight_only_for_exited() {
        use AttentionState::*;
        let mut t = Tracker::default();
        assert!(!t.observe(&[entry(1, Errored), entry(2, RateLimited)]));
        assert!(t.observe(&[entry(1, Errored), entry(2, RateLimited), entry(3, Exited)]));
    }

    #[test]
    fn a_pane_that_leaves_and_returns_is_a_first_sight() {
        use AttentionState::*;
        let mut t = Tracker::default();
        t.observe(&[entry(1, Errored)]);
        t.observe(&[]);
        assert!(!t.observe(&[entry(1, Errored)]));
    }

    #[test]
    fn the_wire_shape_is_flat_and_kebab() {
        let v = serde_json::to_value(PaneAttention {
            pane: PaneId::Worker(3),
            attention: Attention {
                state: AttentionState::RateLimited,
                error: Some("e".into()),
                ..Attention::of(AttentionState::RateLimited)
            },
        })
        .unwrap();
        assert_eq!(v, serde_json::json!({"pane":"worker-3","state":"rate-limited","error":"e"}));
    }
}
