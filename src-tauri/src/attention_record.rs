//! A run's attention changes, kept beside it (WP-38, D-207).
//!
//! Observation only: the recorder samples [`crate::attention::sample`] and appends
//! to a file. It never writes to a pane and is not on the message path (D-110,
//! Tier 1.4; `tests/attention_observes_only.rs`).

use std::collections::HashMap;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

use fleetor_core::pane::PaneId;
use serde::Serialize;

use crate::attention::{now_ms, sample_at, AttentionState};
use crate::context_gauge::GaugeSources;
use crate::pty::PaneRegistry;

pub const FILE: &str = "attention.jsonl";

pub const ATTENTION_SAMPLE_MS: u64 = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub ts: u64,
    pub pane: PaneId,
    pub word: Option<AttentionState>,
}

/// Remembers each pane's last word so only changes, and a pane's first sight, are lines.
#[derive(Default)]
pub struct Changes(HashMap<PaneId, Option<AttentionState>>);

impl Changes {
    pub fn lines(&mut self, ts: u64, sampled: &[(PaneId, Option<AttentionState>)]) -> Vec<Line> {
        let mut out = Vec::new();
        for (pane, word) in sampled {
            if self.0.insert(*pane, *word) != Some(*word) {
                out.push(Line { ts, pane: *pane, word: *word });
            }
        }
        out
    }

    /// One line per pane at the run's end, so the last interval has a close.
    pub fn closing(&self, ts: u64) -> Vec<Line> {
        let mut out: Vec<Line> =
            self.0.iter().map(|(pane, word)| Line { ts, pane: *pane, word: *word }).collect();
        out.sort_by_key(|l| l.pane.to_string());
        out
    }
}

fn append(file: &PathBuf, lines: &[Line]) {
    if lines.is_empty() {
        return;
    }
    let Ok(mut out) = std::fs::OpenOptions::new().create(true).append(true).open(file) else {
        return;
    };
    for line in lines {
        if let Ok(text) = serde_json::to_string(line) {
            let _ = writeln!(out, "{text}");
        }
    }
}

/// Samples for as long as it lives; dropping it stops the thread and closes the record.
pub struct Recorder {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Recorder {
    pub fn start(
        file: PathBuf,
        registry: Arc<PaneRegistry>,
        gauges: Arc<GaugeSources>,
        every: Duration,
    ) -> Self {
        Self::start_with_clock(file, registry, gauges, every, Arc::new(now_ms))
    }

    /// The clock is the only thing a test replaces.
    pub fn start_with_clock(
        file: PathBuf,
        registry: Arc<PaneRegistry>,
        gauges: Arc<GaugeSources>,
        every: Duration,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        let (stop, rx) = mpsc::channel::<()>();
        let thread = std::thread::spawn(move || {
            let mut changes = Changes::default();
            loop {
                let now = clock();
                let words: Vec<_> = sample_at(&registry, &gauges, now)
                    .into_iter()
                    .map(|(pane, attention)| (pane, attention.map(|a| a.state)))
                    .collect();
                append(&file, &changes.lines(now, &words));
                if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(every) {
                    break;
                }
            }
            append(&file, &changes.closing(clock()));
        });
        Self { stop: Some(stop), thread: Some(thread) }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AttentionState::*;

    const W1: PaneId = PaneId::Worker(1);

    #[test]
    fn only_a_change_and_a_first_sight_make_a_line() {
        let mut c = Changes::default();
        assert_eq!(c.lines(1, &[(W1, Some(Working))]).len(), 1, "first sight");
        assert!(c.lines(2, &[(W1, Some(Working))]).is_empty(), "no change");
        let got = c.lines(3, &[(W1, Some(Quiet))]);
        assert_eq!(got, [Line { ts: 3, pane: W1, word: Some(Quiet) }]);
        assert_eq!(c.lines(4, &[(W1, None)]).len(), 1, "no signal is a change to null");
        assert_eq!(c.lines(5, &[(PaneId::Orch, None)]).len(), 1, "a pane's first sight is a line");
    }

    #[test]
    fn a_line_is_one_flat_json_object() {
        let line = Line { ts: 9, pane: W1, word: Some(RateLimited) };
        assert_eq!(
            serde_json::to_string(&line).unwrap(),
            r#"{"ts":9,"pane":"worker-1","word":"rate-limited"}"#
        );
        let none = Line { ts: 9, pane: PaneId::Orch, word: None };
        assert_eq!(serde_json::to_string(&none).unwrap(), r#"{"ts":9,"pane":"orch","word":null}"#);
    }

    #[test]
    fn closing_repeats_each_panes_last_word() {
        let mut c = Changes::default();
        c.lines(1, &[(W1, Some(Exited)), (PaneId::Orch, Some(Working))]);
        let got = c.closing(8);
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(|l| l.ts == 8));
        assert!(got.iter().any(|l| l.pane == W1 && l.word == Some(Exited)));
    }
}
