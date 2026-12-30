//! A moved seat's handover (D-508): the parts only the app can read, and where it is kept.
//!
//! It lives in the seat's config dir and rides in the brief of every session the seat
//! starts after that, so a restart or a reopen still has it.

use std::path::{Path, PathBuf};

use fleetor_core::handover::{clip, Handover};

use crate::chat::{Body, ChatItem};
use crate::context_gauge::TranscriptSource;

const PREFIX: &str = "handover-";

/// Every handover kept in `config_dir`, oldest first.
pub fn all(config_dir: &Path) -> Vec<PathBuf> {
    let number = |path: &Path| -> Option<u32> {
        path.file_name()?.to_str()?.strip_prefix(PREFIX)?.strip_suffix(".md")?.parse().ok()
    };
    let mut found: Vec<(u32, PathBuf)> = std::fs::read_dir(config_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((number(&e.path())?, e.path())))
        .collect();
    found.sort();
    found.into_iter().map(|(_, path)| path).collect()
}

/// The handover the seat's current session started from.
pub fn latest(config_dir: &Path) -> Option<String> {
    std::fs::read_to_string(all(config_dir).pop()?).ok()
}

/// The brief a session in this seat starts with: its own, then the handover if it has one.
pub fn after_brief(brief: String, config_dir: &Path) -> String {
    match latest(config_dir) {
        Some(handover) => format!("{}\n\n{handover}", brief.trim_end()),
        None => brief,
    }
}

/// Fill in what the old session left and keep the result beside its transcripts.
pub fn write(mut handover: Handover, source: &TranscriptSource) -> Result<(), String> {
    handover.tree = tree(&source.cwd);
    handover.session = session(source);
    let next = all(&source.config_dir).len() + 1;
    let path = source.config_dir.join(format!("{PREFIX}{next}.md"));
    crate::safe_write::replace_private(&path, handover.render())
        .map_err(|e| format!("could not write {}'s handover: {e}", handover.pane))
}

fn tree(cwd: &Path) -> String {
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).current_dir(cwd).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    };
    let part = |title: &str, args: &[&str], none: &str| match git(args) {
        Some(text) if text.is_empty() => format!("{title}: {none}\n"),
        Some(text) => format!("{title}:\n{text}\n"),
        None => format!("{title}: git could not say\n"),
    };
    [
        part("Last commits", &["log", "--oneline", "-5"], "none"),
        part("Uncommitted files", &["status", "--short"], "none"),
        part("Uncommitted changes to tracked files", &["diff", "--stat", "HEAD"], "none"),
    ]
    .concat()
}

/// What the old session said and ran. A tool's output is left out: it can be large, and
/// this text becomes part of a brief.
fn session(source: &TranscriptSource) -> Vec<String> {
    let Some(file) = source.harness.chat_file(source) else { return Vec::new() };
    let cwd = source.cwd.display().to_string();
    let page =
        crate::chat::read_page(&file, None, |line, id| source.harness.chat_items(line, id, &cwd));
    page.map(|page| lines(&page.items)).unwrap_or_default()
}

fn lines(items: &[ChatItem]) -> Vec<String> {
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let named = |id: &str| {
        items.iter().find_map(|i| match &i.body {
            Body::ToolWhat { what } if i.id == id => Some(what.as_str()),
            _ => None,
        })
    };
    let failed = |id: &str| {
        items.iter().any(|i| i.id == id && matches!(i.body, Body::ToolDone { failed: true, .. }))
    };
    items
        .iter()
        .filter_map(|item| match &item.body {
            Body::Assistant { text } => Some(format!("said: {}", flat(text))),
            Body::Typed { text } => Some(format!("operator typed: {}", flat(text))),
            Body::Tool { name, what } => {
                let what = if what.is_empty() { named(&item.id).unwrap_or("") } else { what };
                let end = if failed(&item.id) { " (failed)" } else { "" };
                Some(format!("ran {name}: {}{end}", clip(&flat(what), 200)))
            }
            Body::Error { text } => Some(format!("error: {}", flat(text))),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_is_what_it_said_and_ran_without_tool_output() {
        let items = [
            ChatItem::new("1", Body::Assistant { text: "Now the\nfourth one.".into() }),
            ChatItem::new("2", Body::Tool { name: "Bash".into(), what: "cargo test".into() }),
            ChatItem::new("2", Body::ToolDone { failed: true, output: "SECRET".into() }),
            ChatItem::new("3", Body::Tool { name: "read".into(), what: String::new() }),
            ChatItem::new("3", Body::ToolWhat { what: "src/a.rs".into() }),
        ];
        assert_eq!(
            lines(&items),
            ["said: Now the fourth one.", "ran Bash: cargo test (failed)", "ran read: src/a.rs"]
        );
    }

    #[test]
    fn the_newest_handover_follows_the_brief() {
        let dir = std::env::temp_dir().join(format!("fleetor-handover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(after_brief("brief".into(), &dir), "brief");
        for n in 1..=10 {
            std::fs::write(dir.join(format!("handover-{n}.md")), format!("from move {n}")).unwrap();
        }
        assert_eq!(after_brief("brief\n".into(), &dir), "brief\n\nfrom move 10");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
