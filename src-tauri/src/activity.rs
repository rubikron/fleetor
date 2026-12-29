//! What the overview's activity lanes draw (D-382): the live run's attention
//! record and when each message was logged; the Fleet view also reads when every
//! other entry was (D-499). Reads files only.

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

/// When a run-log entry that is not a message was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stamp {
    pub seq: i64,
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Activity {
    pub attention: Vec<Change>,
    pub messages: Vec<Sent>,
    pub stamps: Vec<Stamp>,
}

/// `shell` is the live run's directory.
pub fn read(shell: &Path) -> Activity {
    let attention = std::fs::read_to_string(shell.join(crate::attention_record::FILE))
        .map(|text| text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
        .unwrap_or_default();
    let mut messages = Vec::new();
    let mut stamps = Vec::new();
    for (seq, at, event) in fleetor_db::archive::timed(&shell.join("state.db")).unwrap_or_default()
    {
        match event {
            FleetEvent::Message { from, to, .. } => {
                messages.push(Sent { seq, at, from: from.to_string(), to: to.to_string() })
            }
            _ => stamps.push(Stamp { seq, at }),
        }
    }
    Activity { attention, messages, stamps }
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

    #[test]
    fn an_event_that_is_no_message_is_stamped_with_its_time() {
        let dir = std::env::temp_dir().join(format!("activity-stamps-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let conn = rusqlite::Connection::open(dir.join("state.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE events (seq INTEGER PRIMARY KEY, ts INTEGER, payload TEXT);",
        )
        .unwrap();
        let rows = [
            (
                1,
                10,
                r#"{"type":"message","id":"m1","from":"orch","to":"worker-1","body":"go","accepted":true}"#,
            ),
            (2, 20, r#"{"type":"handoff","id":"h1","from":"orch","built":"it","evidence":[]}"#),
        ];
        for (seq, ts, payload) in rows {
            conn.execute(
                "INSERT INTO events VALUES (?1, ?2, ?3)",
                rusqlite::params![seq, ts, payload],
            )
            .unwrap();
        }
        drop(conn);
        let got = read(&dir);
        assert_eq!(got.messages.len(), 1);
        assert_eq!(got.stamps, vec![Stamp { seq: 2, at: 20 }]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
