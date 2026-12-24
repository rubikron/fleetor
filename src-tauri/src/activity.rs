//! What the overview's activity lanes draw (D-382): the live run's attention
//! record and when each message was logged. Reads files only.

use std::path::Path;

use fleetor_core::event::FleetEvent;
use serde::{Deserialize, Serialize};

/// One attention change, as `attention.jsonl` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub ts: u64,
    pub pane: String,
    pub word: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sent {
    pub seq: i64,
    pub at: i64,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Activity {
    pub attention: Vec<Change>,
    pub messages: Vec<Sent>,
}

/// `shell` is the live run's directory.
pub fn read(shell: &Path) -> Activity {
    let attention = std::fs::read_to_string(shell.join(crate::attention_record::FILE))
        .map(|text| text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
        .unwrap_or_default();
    let messages = fleetor_db::archive::timed(&shell.join("state.db"))
        .map(|log| {
            log.into_iter()
                .filter_map(|(seq, at, event)| match event {
                    FleetEvent::Message { from, to, .. } => {
                        Some(Sent { seq, at, from: from.to_string(), to: to.to_string() })
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    Activity { attention, messages }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_attention_record_reads_back_and_a_missing_run_reads_empty() {
        let dir = std::env::temp_dir().join(format!("activity-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(&dir), Activity::default());
        let line = crate::attention_record::Line {
            ts: 5,
            pane: fleetor_core::pane::PaneId::Worker(2),
            word: Some(crate::attention::AttentionState::RateLimited),
        };
        std::fs::write(
            dir.join(crate::attention_record::FILE),
            format!("{}\nnot json\n", serde_json::to_string(&line).unwrap()),
        )
        .unwrap();
        let got = read(&dir);
        assert_eq!(
            got.attention,
            vec![Change { ts: 5, pane: "worker-2".into(), word: Some("rate-limited".into()) }]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
