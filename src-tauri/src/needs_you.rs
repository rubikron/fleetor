//! The live run's needs-you log (D-380, `docs/notes/needs-you.md`).
//!
//! Producers raise and withdraw; only the operator resolves. Every change is
//! written before it is announced (Tier 1.6), and nothing here writes to a pane
//! (D-110): a resolution calls the producer's handler and nothing else.

use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::PathBuf;
use std::sync::Mutex;

use fleetor_core::needs_you::open_items;
pub use fleetor_core::needs_you::{Choice, Item, Kind, Line, Link};

pub const FILE: &str = "needs-you.jsonl";

/// What the operator picked, as a producer's handler receives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    pub key: String,
    pub choice: String,
    pub note: Option<String>,
}

type Emit = Box<dyn Fn(&[Item]) + Send + Sync>;
type Handler = fn(&Resolution);

static FILE_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static EMIT: Mutex<Option<Emit>> = Mutex::new(None);
static HANDLERS: Mutex<Vec<(&'static str, Handler)>> = Mutex::new(Vec::new());

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Point the log at a run's directory; `None` when the fleet is torn down.
pub fn open(path: Option<PathBuf>) {
    if let Ok(mut slot) = FILE_PATH.lock() {
        *slot = path;
    }
    announce();
}

/// How the open list reaches the UI; set once at startup.
pub fn set_emitter(emit: Emit) {
    if let Ok(mut slot) = EMIT.lock() {
        *slot = Some(emit);
    }
}

/// Register the handler that applies resolutions for keys starting with `prefix`.
pub fn on_resolved(prefix: &'static str, handler: Handler) {
    if let Ok(mut handlers) = HANDLERS.lock() {
        handlers.retain(|(p, _)| *p != prefix);
        handlers.push((prefix, handler));
    }
}

/// One run's log file. The functions below act on the live run's.
pub struct Log(pub PathBuf);

impl Log {
    pub fn raise(&self, mut item: Item) -> Result<(), String> {
        let at = now_ms();
        if item.raised_ms == 0 {
            item.raised_ms = at;
        }
        self.append(&Line::Raised { at, item })
    }

    pub fn withdraw(&self, key: &str) -> Result<bool, String> {
        if !self.open()?.iter().any(|i| i.key == key) {
            return Ok(false);
        }
        self.append(&Line::Withdrawn { at: now_ms(), key: key.to_string() })?;
        Ok(true)
    }

    pub fn resolve(
        &self,
        key: &str,
        choice: &str,
        note: Option<String>,
    ) -> Result<Resolution, String> {
        if !self.open()?.iter().any(|i| i.key == key) {
            return Err(format!("no open needs-you item `{key}`"));
        }
        let line = Line::Resolved {
            at: now_ms(),
            key: key.to_string(),
            choice: choice.to_string(),
            note: note.clone(),
        };
        self.append(&line)?;
        Ok(Resolution { key: key.to_string(), choice: choice.to_string(), note })
    }

    pub fn open(&self) -> Result<Vec<Item>, String> {
        let text = match std::fs::read_to_string(&self.0) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("read {}: {e}", self.0.display())),
        };
        Ok(open_items(text.lines().filter_map(|l| serde_json::from_str::<Line>(l).ok())))
    }

    fn append(&self, line: &Line) -> Result<(), String> {
        let text = serde_json::to_string(line).map_err(|e| e.to_string())?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.0)
            .map_err(|e| format!("open {}: {e}", self.0.display()))?;
        writeln!(file, "{text}").map_err(|e| format!("write {}: {e}", self.0.display()))
    }
}

fn live() -> Result<Log, String> {
    FILE_PATH
        .lock()
        .map_err(|_| "needs-you log poisoned".to_string())?
        .clone()
        .map(Log)
        .ok_or_else(|| "no fleet is running".to_string())
}

pub fn raise(item: Item) -> Result<(), String> {
    live()?.raise(item)?;
    announce();
    Ok(())
}

pub fn withdraw(key: &str) -> Result<(), String> {
    if live()?.withdraw(key)? {
        announce();
    }
    Ok(())
}

/// The operator's pick: written, announced, then handed to the producer.
pub fn resolve(key: &str, choice: &str, note: Option<String>) -> Result<(), String> {
    let resolution = live()?.resolve(key, choice, note)?;
    announce();
    if let Some(handler) = handler_for(key) {
        handler(&resolution);
    }
    Ok(())
}

fn handler_for(key: &str) -> Option<Handler> {
    HANDLERS.lock().ok()?.iter().find(|(prefix, _)| key.starts_with(prefix)).map(|(_, h)| *h)
}

pub fn open_now() -> Result<Vec<Item>, String> {
    match live() {
        Ok(log) => log.open(),
        Err(_) => Ok(Vec::new()),
    }
}

fn announce() {
    let open = open_now().unwrap_or_default();
    if let Ok(emit) = EMIT.lock() {
        if let Some(emit) = emit.as_ref() {
            emit(&open);
        }
    }
}

#[tauri::command]
pub fn needs_you_open() -> Result<Vec<Item>, String> {
    open_now()
}

#[tauri::command]
pub fn needs_you_resolve(key: String, choice: String, note: Option<String>) -> Result<(), String> {
    resolve(&key, &choice, note)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(text: &str) -> Item {
        Item {
            key: "limit:spend".into(),
            kind: Kind::Limit,
            seat: None,
            text: text.into(),
            ask: None,
            choices: vec![Choice {
                id: "raise-60".into(),
                label: "Raise to $60".into(),
                draft: None,
            }],
            link: None,
            raised_ms: 0,
        }
    }

    #[test]
    fn raise_withdraw_and_resolve_go_through_the_log() {
        let dir = std::env::temp_dir().join(format!("needs-you-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = Log(dir.join(FILE));
        let _ = std::fs::remove_file(&log.0);

        log.raise(limit("$40 of $40")).unwrap();
        log.raise(limit("$40.10 of $40")).unwrap();
        let open = log.open().unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].text, "$40.10 of $40");
        assert!(open[0].raised_ms > 0, "raise stamps the time");

        assert!(!log.withdraw("amend:9").unwrap());
        assert_eq!(
            std::fs::read_to_string(&log.0).unwrap().lines().count(),
            2,
            "withdrawing a closed key writes nothing"
        );

        assert!(log.resolve("amend:9", "accept", None).is_err());
        let r = log.resolve("limit:spend", "raise-60", Some("one more block".into())).unwrap();
        assert_eq!(r.choice, "raise-60");
        assert!(log.open().unwrap().is_empty());
        let last = std::fs::read_to_string(&log.0).unwrap().lines().last().unwrap().to_string();
        assert!(
            last.contains(r#""event":"resolved""#) && last.contains("one more block"),
            "{last}"
        );
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            std::fs::metadata(&log.0).unwrap().permissions().mode() & 0o777,
            0o600,
            "the log is private (D-244)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_handler_is_found_by_key_prefix() {
        on_resolved("test-prefix:", |_| {});
        assert!(handler_for("test-prefix:7").is_some());
        assert!(handler_for("other:7").is_none());
    }
}
