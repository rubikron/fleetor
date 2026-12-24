//! Freezing a run's event log into an archive file, and reading one back
//! (WP-11, D-058).
//!
//! The live log is a WAL-mode database, which means it is **three** files and
//! the interesting one is usually `-wal`: SQLite only folds the write-ahead log
//! into `state.db` at a checkpoint, and the fleet's last connection frequently
//! does not get a clean close to do it in. A force-quit leaves a 4 KB `state.db`
//! that does not even contain the schema, beside a multi-megabyte `-wal` that
//! contains the entire run.
//!
//! So [`freeze`] is not tidying — it is the difference between archiving a run
//! and destroying it. `docs/notes/run-rotation-notes.md` measures all four
//! candidate strategies against a real crashed log; this module implements the
//! one that won.
//!
//! Everything here works on **paths, not [`Store`](fleetor_core::Store)s**. An
//! archived run is a file, not a seam: nothing appends to it, nothing migrates
//! it, and it never becomes the fourth trait `building.md` §3 forbids.

use std::path::Path;

use anyhow::{bail, Context, Result};
use fleetor_core::event::FleetEvent;
use fleetor_core::legacy_task::TaskChange;
use rusqlite::{Connection, OpenFlags};

/// How much of a headline a suggested run label gets before it is cut.
const HEADLINE_CHARS: usize = 72;

/// What one archived run holds, **counted from its own log** rather than
/// asserted by whatever wrote it (Tier 1.6).
///
/// `headline` is the one line worth putting in a suggested label: the first task
/// block's outcome if the fleet got as far as decomposing anything, else the
/// first thing anyone said. `None` means the run has neither — a start-then-quit
/// with nothing but boot notices in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Digest {
    pub events: i64,
    pub messages: i64,
    pub tasks: i64,
    pub first_ts: Option<i64>,
    pub last_ts: Option<i64>,
    pub headline: Option<String>,
}

/// Take a database out of WAL mode: fold the write-ahead log into the main file
/// and delete it, leaving **one self-contained file** that can be moved, copied
/// or opened read-only on its own.
///
/// Verified rather than assumed (`docs/notes/run-rotation-notes.md` strategy D):
/// leaving WAL mode checkpoints and removes `-wal` as a single operation, so
/// there is no window in which a half-archived run exists on disk.
///
/// The returned mode is checked instead of trusted. A live reader elsewhere can
/// make the change silently fail — SQLite reports the mode it *kept* — and a
/// caller that took that for success would go on to move a `state.db` whose
/// contents are still in a `-wal` it is about to leave behind.
pub fn freeze(path: &Path) -> Result<()> {
    let conn = Connection::open(path)
        .with_context(|| format!("opening {} to freeze it", path.display()))?;
    let mode: String = conn
        .query_row("PRAGMA journal_mode=DELETE", [], |row| row.get(0))
        .with_context(|| format!("leaving WAL mode on {}", path.display()))?;
    if mode.eq_ignore_ascii_case("wal") {
        bail!("{} is still in WAL mode — something else holds it open", path.display());
    }
    Ok(())
}

/// Summarize an archived run without modifying it.
///
/// Opened **read-only**, and deliberately not through
/// [`SqliteStore::open`](crate::SqliteStore::open): that constructor migrates,
/// and an archive is finished. A run written by a schema this build does not
/// know should fail to summarize with a reason, never be silently upgraded by a
/// migration that has not been tested against it.
pub fn digest(path: &Path) -> Result<Digest> {
    let events = read(path)?;
    let mut digest = Digest { events: events.len() as i64, ..Digest::default() };
    let mut operators_first: Option<String> = None;
    let mut first_message: Option<String> = None;
    let mut first_outcome: Option<String> = None;
    let mut purpose: Option<String> = None;

    for (_, event) in &events {
        match event {
            FleetEvent::Message { body, from, group, .. } => {
                digest.messages += 1;
                // A broadcast (the approval among them) is the fleet's, never the run's name.
                if group.is_none() && !body.trim().is_empty() {
                    let body = Some(body.trim().to_string());
                    if *from == fleetor_core::pane::PaneId::Operator && operators_first.is_none() {
                        operators_first.clone_from(&body);
                    }
                    if first_message.is_none() {
                        first_message = body;
                    }
                }
            }
            FleetEvent::OrderIntent { purpose: Some(p), .. } if !p.trim().is_empty() => {
                purpose = Some(p.trim().to_string());
            }
            FleetEvent::Task { change, at, .. } => {
                digest.tasks += 1;
                if let TaskChange::Posted { block } = change {
                    if first_outcome.is_none() && !block.outcome.trim().is_empty() {
                        first_outcome = Some(block.outcome.trim().to_string());
                    }
                }
                // A task carries its own timestamp on the payload; the DB `ts`
                // column below covers every other variant.
                digest.first_ts = Some(digest.first_ts.map_or(*at, |t: i64| t.min(*at)));
                digest.last_ts = Some(digest.last_ts.map_or(*at, |t: i64| t.max(*at)));
            }
            _ => {}
        }
    }

    let (db_first, db_last) = timestamps(path)?;
    digest.first_ts = min_opt(digest.first_ts, db_first);
    digest.last_ts = max_opt(digest.last_ts, db_last);
    // The operator's purpose names the run; then what it was for; then what they said.
    digest.headline = purpose
        .or(first_outcome)
        .or(operators_first)
        .or(first_message)
        .map(|h| truncate(&h, HEADLINE_CHARS));
    Ok(digest)
}

/// Replay an archived run, oldest first — the History view's whole data source.
///
/// Mirrors [`SqliteStore::events_since`](crate::SqliteStore) in the one way that
/// matters: **a row that will not decode is skipped, not fatal.** An archive is
/// read by builds newer than the one that wrote it, so a single payload from a
/// deleted variant must not blank the entire run (L9).
pub fn events(path: &Path, after: i64) -> Result<Vec<(i64, FleetEvent)>> {
    Ok(read(path)?.into_iter().filter(|(seq, _)| *seq > after).collect())
}

/// The log with each row's `ts` (ms), read-only; for a reader that must place an
/// event in time, which the payload of a message does not say.
pub fn timed(path: &Path) -> Result<Vec<(i64, i64, FleetEvent)>> {
    let conn = open_readonly(path)?;
    let mut stmt = conn
        .prepare("SELECT seq, ts, payload FROM events ORDER BY seq")
        .with_context(|| format!("{} does not hold an event log", path.display()))?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (seq, ts, payload) = row?;
        if let Ok(event) = serde_json::from_str::<FleetEvent>(&payload) {
            out.push((seq, ts, event));
        }
    }
    Ok(out)
}

/// The whole log as a JSON array — the form a reader with a shell and `jq` can
/// use, with no SQLite and no running app.
///
/// This is the **agent-facing** shape, and the reason it exists rather than a
/// "download" button generating it on demand: an agent reading past runs
/// should be able to `cat` a directory, not drive a GUI to produce its own input.
///
/// Each element is the event exactly as it crossed the wire, plus the two
/// columns that live on the row rather than in the payload:
///
/// ```json
/// { "seq": 4, "ts": 1786038180002, "type": "message", "from": "orch", … }
/// ```
///
/// The payload is re-emitted as parsed JSON rather than re-serialized from
/// [`FleetEvent`], so a field this build's enum does not know about survives the
/// round trip instead of being silently dropped by a newer reader.
pub fn to_json(path: &Path) -> Result<String> {
    let conn = open_readonly(path)?;
    let mut stmt = conn
        .prepare("SELECT seq, ts, payload FROM events ORDER BY seq")
        .with_context(|| format!("{} does not hold an event log", path.display()))?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))
    })?;

    let mut out = Vec::new();
    for row in rows {
        let (seq, ts, payload) = row?;
        let Ok(serde_json::Value::Object(mut fields)) =
            serde_json::from_str::<serde_json::Value>(&payload)
        else {
            eprintln!("archive: skipping event {seq} — its payload is not a JSON object");
            continue;
        };
        // Inserted rather than merged over: a payload that somehow carried its
        // own `seq` would be shadowing the column the reader orders by.
        fields.insert("seq".into(), seq.into());
        fields.insert("ts".into(), ts.into());
        out.push(serde_json::Value::Object(fields));
    }
    serde_json::to_string_pretty(&out).context("serializing the run as JSON")
}

// --- internals ----------------------------------------------------------------

fn open_readonly(path: &Path) -> Result<Connection> {
    if !path.is_file() {
        bail!("{} is not there", path.display());
    }
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("opening {} read-only", path.display()))
}

fn read(path: &Path) -> Result<Vec<(i64, FleetEvent)>> {
    let conn = open_readonly(path)?;
    let mut stmt = conn
        .prepare("SELECT seq, payload FROM events ORDER BY seq")
        .with_context(|| format!("{} does not hold an event log", path.display()))?;
    let rows = stmt.query_map([], |r| {
        let seq: i64 = r.get(0)?;
        let payload: String = r.get(1)?;
        Ok((seq, payload))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (seq, payload) = row?;
        match serde_json::from_str::<FleetEvent>(&payload) {
            Ok(event) => out.push((seq, event)),
            Err(e) => eprintln!("archive: skipping event {seq} — it does not decode: {e}"),
        }
    }
    Ok(out)
}

fn timestamps(path: &Path) -> Result<(Option<i64>, Option<i64>)> {
    let conn = open_readonly(path)?;
    let row = conn.query_row("SELECT MIN(ts), MAX(ts) FROM events", [], |r| {
        Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?))
    })?;
    Ok(row)
}

fn min_opt(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (x, y) => x.or(y),
    }
}

fn max_opt(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (x, y) => x.or(y),
    }
}

/// Cut at a word boundary where there is one nearby, so a suggested label reads
/// as a phrase rather than a severed token.
fn truncate(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let head: String = flat.chars().take(max).collect();
    let cut = head.rfind(' ').filter(|i| *i > max / 2).unwrap_or(head.len());
    format!("{}…", head[..cut].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SqliteStore;
    use fleetor_core::event::NoticeLevel;
    use fleetor_core::legacy_task::TaskBlock;
    use fleetor_core::pane::PaneId;
    use fleetor_core::Store;

    fn message(body: &str) -> FleetEvent {
        FleetEvent::Message {
            id: fleetor_core::ids::new_id("msg"),
            from: PaneId::Orch,
            to: PaneId::Worker(2),
            body: body.into(),
            group: None,
            accepted: true,
            detail: None,
        }
    }

    fn posted(outcome: &str, at: i64) -> FleetEvent {
        FleetEvent::Task {
            task: "task-1-0".into(),
            from: PaneId::Orch,
            at,
            change: TaskChange::Posted {
                block: TaskBlock {
                    outcome: outcome.into(),
                    technical: vec!["cargo test".into()],
                    semantic: vec!["the parser is the vision".into()],
                    worker: PaneId::Worker(2),
                    instructions: None,
                    parent: None,
                    converges_on: None,
                },
            },
        }
    }

    /// A store written and dropped, so the file on disk is whatever SQLite left.
    fn write_log(path: &Path, events: &[FleetEvent]) {
        let store = SqliteStore::open(path).unwrap();
        for event in events {
            store.append_event(event).unwrap();
        }
    }

    #[test]
    fn freezing_leaves_one_self_contained_file() {
        let dir = tempdir();
        let db = dir.join("state.db");
        write_log(&db, &[message("take the parser"), message("on it")]);

        freeze(&db).unwrap();

        assert!(!dir.join("state.db-wal").exists(), "the -wal must be gone, not merely stale");
        // The whole point: state.db alone, moved somewhere else, still reads.
        let moved = dir.join("moved.db");
        std::fs::rename(&db, &moved).unwrap();
        assert_eq!(digest(&moved).unwrap().messages, 2);
    }

    #[test]
    fn a_digest_counts_the_log_and_prefers_an_outcome_for_its_headline() {
        let dir = tempdir();
        let db = dir.join("state.db");
        write_log(
            &db,
            &[
                FleetEvent::Notice { level: NoticeLevel::Info, text: "target: logstat".into() },
                message("what is the --version flag for?"),
                posted("logstat can report its own version", 1_800_000_000_000),
                message("on it"),
            ],
        );
        freeze(&db).unwrap();

        let d = digest(&db).unwrap();
        assert_eq!(d.events, 4);
        assert_eq!(d.messages, 2);
        assert_eq!(d.tasks, 1);
        assert_eq!(d.headline.as_deref(), Some("logstat can report its own version"));
        assert!(d.first_ts.is_some() && d.last_ts.is_some());
    }

    /// The order's purpose names the run; without one, the operator's first direct
    /// message, never a broadcast such as the approval.
    #[test]
    fn the_headline_is_the_purpose_then_the_operators_word_never_a_broadcast() {
        let dir = tempdir();
        let from = |from: PaneId, group: Option<&str>, body: &str| FleetEvent::Message {
            id: fleetor_core::ids::new_id("msg"),
            from,
            to: PaneId::Orch,
            body: body.into(),
            group: group.map(str::to_string),
            accepted: true,
            detail: None,
        };
        let approval = "Order approved (draft 1). Build to it: `fleet order show`.";
        let db = dir.join("a.db");
        write_log(
            &db,
            &[
                from(PaneId::Operator, Some("g1"), approval),
                from(PaneId::Orch, None, "drafting"),
                from(PaneId::Operator, None, "make config errors readable"),
            ],
        );
        assert_eq!(digest(&db).unwrap().headline.as_deref(), Some("make config errors readable"));

        let db = dir.join("b.db");
        write_log(
            &db,
            &[
                from(PaneId::Operator, None, "make config errors readable"),
                FleetEvent::OrderIntent {
                    from: PaneId::Operator,
                    at: 1,
                    purpose: Some("old".into()),
                    end_state: None,
                },
                FleetEvent::OrderIntent {
                    from: PaneId::Operator,
                    at: 2,
                    purpose: Some("Config files load with clear errors".into()),
                    end_state: None,
                },
                from(PaneId::Operator, Some("g2"), approval),
            ],
        );
        assert_eq!(
            digest(&db).unwrap().headline.as_deref(),
            Some("Config files load with clear errors")
        );

        let db = dir.join("c.db");
        write_log(&db, &[from(PaneId::Operator, Some("g3"), approval)]);
        assert_eq!(digest(&db).unwrap().headline, None);
    }

    /// D-100 moved tasks out of the run log. A `state.db` written before that
    /// still digests and replays, from the payload bytes an old build wrote.
    #[test]
    fn a_run_log_with_old_shape_task_events_still_digests_and_replays() {
        let dir = tempdir();
        let db = dir.join("state.db");
        write_log(&db, &[message("take the parser")]);
        let old = [
            r#"{"type":"task","task":"task-1730413200123-0","from":"orch","at":1730413200123,"change":{"change":"posted","block":{"outcome":"the parser accepts nested groups","technical":["cargo test -p parser"],"semantic":["one grammar"],"worker":"worker-2"}}}"#,
            r#"{"type":"task","task":"task-1730413200123-0","from":"worker-2","at":1730413300000,"change":{"change":"updated","status":"claimed","note":"on it"}}"#,
        ];
        {
            let conn = Connection::open(&db).unwrap();
            for payload in old {
                conn.execute(
                    "INSERT INTO events (ts, kind, payload) VALUES (1730413200123, 'task', ?1)",
                    [payload],
                )
                .unwrap();
            }
        }
        freeze(&db).unwrap();

        let digest = digest(&db).unwrap();
        assert_eq!(digest.events, 3, "no row was skipped");
        assert_eq!(digest.headline.as_deref(), Some("the parser accepts nested groups"));

        let replayed = events(&db, 0).unwrap();
        assert_eq!(replayed.len(), 3);
        for ((_, event), payload) in replayed[1..].iter().zip(old) {
            assert_eq!(
                serde_json::to_string(event).unwrap(),
                payload,
                "replayed as it was written"
            );
        }
    }

    #[test]
    fn a_run_with_nothing_but_notices_has_no_headline() {
        let dir = tempdir();
        let db = dir.join("state.db");
        write_log(
            &db,
            &[FleetEvent::Notice { level: NoticeLevel::Warn, text: "no fleet binary".into() }],
        );
        freeze(&db).unwrap();

        let d = digest(&db).unwrap();
        assert_eq!(d.events, 1);
        assert_eq!(d.messages, 0);
        assert_eq!(
            d.headline, None,
            "a start-then-quit must be labellable as empty, not guessed at"
        );
    }

    #[test]
    fn replay_is_ordered_and_tailable() {
        let dir = tempdir();
        let db = dir.join("state.db");
        write_log(&db, &[message("one"), message("two"), message("three")]);
        freeze(&db).unwrap();

        let all = events(&db, 0).unwrap();
        assert_eq!(all.len(), 3);
        assert!(all[0].0 < all[1].0 && all[1].0 < all[2].0);
        assert_eq!(events(&db, all[0].0).unwrap().len(), 2);
    }

    #[test]
    fn the_json_export_carries_the_row_columns_and_the_whole_payload() {
        let dir = tempdir();
        let db = dir.join("state.db");
        write_log(&db, &[message("take the parser"), posted("a parser exists", 1_800_000_000_000)]);
        freeze(&db).unwrap();

        let json = to_json(&db).unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();

        assert_eq!(rows.len(), 2);
        // The two columns a reader orders and dates by, which are not in the payload.
        assert_eq!(rows[0]["seq"].as_i64(), Some(1));
        assert!(rows[0]["ts"].as_i64().unwrap() > 0);
        // The event, exactly as it crossed the wire.
        assert_eq!(rows[0]["type"], "message");
        assert_eq!(rows[0]["from"], "orch");
        assert_eq!(rows[0]["body"], "take the parser");
        assert_eq!(rows[1]["type"], "task");
        assert_eq!(rows[1]["change"]["block"]["outcome"], "a parser exists");
    }

    /// The export is read back through `serde_json`, not through `FleetEvent`, so
    /// a run written by a build that knew a field this one does not still exports
    /// whole. An agent reading old runs is the entire point of the format.
    #[test]
    fn a_payload_field_this_build_does_not_know_survives_the_export() {
        let dir = tempdir();
        let db = dir.join("state.db");
        write_log(&db, &[message("take the parser")]);
        {
            let conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute(
                "INSERT INTO events (ts, kind, payload) VALUES (?1, 'notice', ?2)",
                rusqlite::params![
                    1_800_000_000_001i64,
                    r#"{"type":"notice","level":"info","text":"hi","invented_later":42}"#
                ],
            )
            .unwrap();
        }
        freeze(&db).unwrap();

        let rows: Vec<serde_json::Value> = serde_json::from_str(&to_json(&db).unwrap()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["invented_later"].as_i64(), Some(42));
    }

    #[test]
    fn reading_something_that_is_not_an_event_log_says_so_rather_than_panicking() {
        let dir = tempdir();
        let db = dir.join("state.db");
        assert!(digest(&db).is_err(), "a missing file is an error, not an empty run");

        std::fs::write(&db, b"not a database at all").unwrap();
        assert!(digest(&db).is_err());
    }

    #[test]
    fn a_headline_is_cut_at_a_word_boundary() {
        assert_eq!(truncate("short enough", 72), "short enough");
        assert_eq!(truncate("a\n  b   c", 72), "a b c", "newlines would break a one-line label");
        let long = "the parser accepts deeply nested groups and reports the position of the first unbalanced one";
        let cut = truncate(long, 40);
        assert!(cut.ends_with('…') && cut.chars().count() <= 41, "{cut}");
        assert!(!cut.contains("  "));
    }

    fn tempdir() -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!(
            "fleetor-archive-{}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }
}
