//! Asks and pop-ups, folded from the run's log (D-516). They share one number series,
//! which a reopen carries on because its log starts as its parent's.

use crate::event::FleetEvent;
use crate::pane::PaneId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskState {
    Open,
    Answered,
    Done,
    Dismissed,
}

impl AskState {
    pub fn is_closed(self) -> bool {
        matches!(self, Self::Done | Self::Dismissed)
    }
}

/// The highest number any ask or pop-up in this log has; 0 in a log from before D-516.
pub fn last_number(log: &[(i64, FleetEvent)]) -> u64 {
    log.iter()
        .filter_map(|(_, event)| match event {
            FleetEvent::AskOpened { n, .. } | FleetEvent::PopUpOpened { n, .. } => Some(*n),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// Where ask `n` stands; `None` when no ask has that number.
pub fn state(log: &[(i64, FleetEvent)], n: u64) -> Option<AskState> {
    log.iter().fold(None, |state, (_, event)| match event {
        FleetEvent::AskOpened { n: m, .. } if *m == n => Some(AskState::Open),
        FleetEvent::AskAnswered { n: m, accepted: true, .. } if *m == n => Some(AskState::Answered),
        FleetEvent::AskDone { n: m, .. } if *m == n => Some(AskState::Done),
        FleetEvent::AskDismissed { n: m, .. } if *m == n => Some(AskState::Dismissed),
        _ => state,
    })
}

/// Pop-ups with no close yet.
pub fn open_pop_ups(log: &[(i64, FleetEvent)]) -> Vec<(u64, PaneId)> {
    let mut open = Vec::new();
    for (_, event) in log {
        match event {
            FleetEvent::PopUpOpened { n, pane, .. } => open.push((*n, *pane)),
            FleetEvent::PopUpClosed { n, .. } => open.retain(|(m, _)| m != n),
            _ => {}
        }
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(lines: &[&str]) -> Vec<(i64, FleetEvent)> {
        (1..).zip(lines.iter().map(|l| serde_json::from_str(l).unwrap())).collect()
    }

    #[test]
    fn a_log_from_before_asks_had_numbers_reads_and_starts_at_one() {
        let old = log(&[
            r#"{"type":"message","id":"m","from":"orch","to":"operator","body":"ok?","accepted":false}"#,
            r#"{"type":"notice","level":"info","text":"target: x"}"#,
        ]);
        assert_eq!(last_number(&old), 0);
        assert_eq!(state(&old, 1), None);
        assert!(open_pop_ups(&old).is_empty());
    }

    #[test]
    fn asks_and_pop_ups_count_in_one_series() {
        let got = log(&[
            r#"{"type":"ask-opened","n":1,"at":1,"question":"q","order":"o"}"#,
            r#"{"type":"pop-up-opened","n":2,"at":2,"pane":"worker-1","harness":"codex","dialog":"update"}"#,
            r#"{"type":"ask-answered","n":1,"at":3,"answer":"a","accepted":false,"detail":"busy"}"#,
        ]);
        assert_eq!(last_number(&got), 2);
        assert_eq!(state(&got, 1), Some(AskState::Open), "a refused answer leaves it open");
        assert_eq!(state(&got, 2), None, "2 is a pop-up");
        assert_eq!(open_pop_ups(&got), [(2, PaneId::Worker(1))]);
    }
}
