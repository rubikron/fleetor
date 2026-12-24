//! The chat view's reader (D-255, D-383; `docs/notes/chat-view-notes.md`).
//!
//! Each harness names its live transcript and turns one line into chat items;
//! this module tails the file by byte offset and splits fLeetor's framed
//! messages. Read-only: nothing here writes to a pane or a transcript.

use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The first read of a large transcript starts this far from its end.
const FIRST_LOAD: u64 = 2 * 1024 * 1024;
/// The most one call reads; the next poll continues.
const MAX_READ: u64 = 4 * 1024 * 1024;
/// A tool's output is cut to this many characters for the card.
pub const OUTPUT_CHARS: usize = 4000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatItem {
    /// Stable across polls: a later item with the same id updates this one.
    pub id: String,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Body {
    /// Typed into the TUI by the operator.
    Typed {
        text: String,
    },
    /// A message fLeetor delivered (`[fleet · from] …`).
    Fleet {
        from: String,
        to_all: bool,
        text: String,
    },
    Assistant {
        text: String,
    },
    Tool {
        name: String,
        what: String,
    },
    /// Fills in the target of the `Tool` with the same id, for a harness that names a call before its input.
    ToolWhat {
        what: String,
    },
    /// Updates the `Tool` or `Ask` with the same id.
    ToolDone {
        failed: bool,
        output: String,
    },
    /// The agent asked the operator a question in its TUI.
    Ask {
        question: String,
    },
    Divider {
        text: String,
    },
    Error {
        text: String,
    },
}

impl ChatItem {
    pub fn new(id: impl Into<String>, body: Body) -> Self {
        ChatItem { id: id.into(), body }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub file: String,
    pub offset: u64,
}

/// What `pane_chat` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Answer {
    Page(Page),
    /// The pane's harness has no chat reader; it shows Terminal only.
    NoReader,
    /// The reader exists but the pane has written no transcript yet (no message so far).
    NoTranscript,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    pub cursor: Cursor,
    /// The view should drop what it holds: a new file, or the old one shrank.
    pub reset: bool,
    pub items: Vec<ChatItem>,
    /// When the transcript last changed, for "no update for N s".
    pub modified_ms: Option<u64>,
}

/// Text from a user record: fLeetor's framed messages, and whatever surrounds them typed.
pub fn split_frames(text: &str, id: &str) -> Vec<ChatItem> {
    const HEAD: &str = "[fleet · ";
    let mut starts: Vec<usize> = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find(HEAD) {
        let pos = at + i;
        if pos == 0 || text[..pos].ends_with("\n\n") {
            starts.push(pos);
        }
        at = pos + HEAD.len();
    }
    let mut out = Vec::new();
    let typed = text[..starts.first().copied().unwrap_or(text.len())].trim();
    if !typed.is_empty() {
        out.push(ChatItem::new(format!("{id}:t"), Body::Typed { text: typed.to_string() }));
    }
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(text.len());
        let chunk = &text[start + HEAD.len()..end];
        let Some(close) = chunk.find("] ").or_else(|| chunk.find(']')) else { continue };
        let label = &chunk[..close];
        let body = chunk[close + 1..].trim();
        let (from, to_all) = match label.strip_suffix(" → all") {
            Some(from) => (from, true),
            None => (label, false),
        };
        out.push(ChatItem::new(
            format!("{id}:f{n}"),
            Body::Fleet { from: from.to_string(), to_all, text: body.to_string() },
        ));
    }
    out
}

/// A call's target from its input alone: the command, else the path, else the pattern.
pub fn what_of(input: &serde_json::Value, cwd: &str) -> String {
    use crate::placement::harness::Action;
    let has = |keys: &[&str]| keys.iter().any(|k| input.get(*k).is_some());
    let as_name = if has(&["command"]) {
        "bash"
    } else if has(&["file_path", "filePath", "notebook_path", "path"]) {
        "read"
    } else if has(&["pattern"]) {
        "grep"
    } else {
        return String::new();
    };
    Action::of(0, as_name, input, cwd).what
}

pub fn clip(text: &str) -> String {
    match text.char_indices().nth(OUTPUT_CHARS) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text.to_string(),
    }
}

/// New complete lines of `file` since `from`, as chat items. `parse` gets each
/// line and an id prefix unique to that line.
pub fn read_page(
    file: &Path,
    from: Option<&Cursor>,
    parse: impl Fn(&str, &str) -> Vec<ChatItem>,
) -> Result<Page, String> {
    let name = file.display().to_string();
    let meta = std::fs::metadata(file).map_err(|e| format!("read {name}: {e}"))?;
    let len = meta.len();
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64);
    let resume = from.filter(|c| c.file == name && c.offset <= len).map(|c| c.offset);
    let reset = resume.is_none();
    let mut f = std::fs::File::open(file).map_err(|e| format!("open {name}: {e}"))?;
    let mut start = resume.unwrap_or_else(|| len.saturating_sub(FIRST_LOAD));
    let mut buf = Vec::new();
    f.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    f.take(MAX_READ).read_to_end(&mut buf).map_err(|e| e.to_string())?;
    if reset && start > 0 {
        // Begin at the first whole line.
        let skip = buf.iter().position(|&b| b == b'\n').map(|i| i + 1).unwrap_or(buf.len());
        buf.drain(..skip);
        start += skip as u64;
    }
    let complete = buf.iter().rposition(|&b| b == b'\n').map(|i| i + 1).unwrap_or(0);
    let mut items = Vec::new();
    let mut line_start = start;
    for line in buf[..complete].split(|&b| b == b'\n') {
        if !line.is_empty() {
            if let Ok(text) = std::str::from_utf8(line) {
                items.extend(parse(text, &format!("{line_start}")));
            }
        }
        line_start += line.len() as u64 + 1;
    }
    Ok(Page {
        cursor: Cursor { file: name, offset: start + complete as u64 },
        reset,
        items,
        modified_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framed_messages_split_from_typed_text() {
        let text =
            "keep going\n\n[fleet · orch] take #3\n\n[fleet · worker-2 → all] I have config.rs";
        let items = split_frames(text, "9");
        assert_eq!(
            items.iter().map(|i| i.body.clone()).collect::<Vec<_>>(),
            vec![
                Body::Typed { text: "keep going".into() },
                Body::Fleet { from: "orch".into(), to_all: false, text: "take #3".into() },
                Body::Fleet {
                    from: "worker-2".into(),
                    to_all: true,
                    text: "I have config.rs".into()
                },
            ]
        );
        assert_eq!(
            split_frames("see [fleet · orch] inline", "1").len(),
            1,
            "a header mid-line is text"
        );
        assert!(split_frames("   ", "1").is_empty());
    }

    #[test]
    fn the_tail_returns_whole_new_lines_and_resets_on_a_new_file() {
        let dir = std::env::temp_dir().join(format!("chat-tail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.jsonl");
        std::fs::write(&file, "a\nb\npartial").unwrap();
        let echo = |l: &str, id: &str| vec![ChatItem::new(id, Body::Assistant { text: l.into() })];
        let first = read_page(&file, None, echo).unwrap();
        assert!(first.reset);
        assert_eq!(first.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["0", "2"]);
        assert_eq!(first.cursor.offset, 4, "the partial line waits");

        std::fs::write(&file, "a\nb\npartial line\n").unwrap();
        let next = read_page(&file, Some(&first.cursor), echo).unwrap();
        assert!(!next.reset);
        assert_eq!(next.items.len(), 1);
        assert_eq!(next.items[0].body, Body::Assistant { text: "partial line".into() });

        std::fs::write(&file, "x\n").unwrap();
        assert!(
            read_page(&file, Some(&next.cursor), echo).unwrap().reset,
            "a shrunk file starts over"
        );
        let other = Cursor { file: "elsewhere".into(), offset: 0 };
        assert!(read_page(&file, Some(&other), echo).unwrap().reset);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clip_cuts_long_output() {
        let long = "x".repeat(OUTPUT_CHARS + 10);
        assert_eq!(clip(&long).chars().count(), OUTPUT_CHARS + 1);
        assert_eq!(clip("short"), "short");
    }
}
