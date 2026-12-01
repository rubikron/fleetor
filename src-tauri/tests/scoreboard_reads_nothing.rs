//! **The Scoreboard is read-only and sits off the message path** (WP-34, D-160;
//! Tier 1.4, D-110).
//!
//! Source-reading tier: which code may *spell* the Scoreboard. The behavioural half,
//! that a send is byte-identical after a read, is
//! `crates/fleetor-server/tests/scoreboard_send.rs`.

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("src-tauri has a parent").to_path_buf()
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("{rel} must exist to be checked: {e}"))
}

fn rust_files(dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![repo_root().join(dir)];
    while let Some(next) = stack.pop() {
        for entry in std::fs::read_dir(&next).unwrap_or_else(|e| panic!("{next:?}: {e}")).flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path.strip_prefix(repo_root()).unwrap().to_string_lossy().into_owned());
            }
        }
    }
    out.sort();
    out
}

/// The code a message passes through between `fleet send` and the pty.
fn message_path() -> Vec<String> {
    let mut files = rust_files("crates/fleetor-server/src");
    files.extend(rust_files("crates/fleetor-cli/src"));
    files.extend(rust_files("crates/fleetor-ipc/src"));
    files.push("src-tauri/src/deliver.rs".into());
    files.push("src-tauri/src/pty.rs".into());
    files
}

#[test]
fn nothing_on_the_message_path_names_the_scoreboard() {
    let files = message_path();
    assert!(files.len() >= 6, "the message path parsed as {files:?} — that cannot be right");
    for file in files {
        let text = read(&file);
        let code = text.split("#[cfg(test)]").next().unwrap_or(&text);
        assert!(
            !code.to_ascii_lowercase().contains("scoreboard"),
            "{file} names the Scoreboard. Nothing between `fleet send` and the pty may read it \
             or be shaped by it (Tier 1.4)."
        );
    }
}

/// The Scoreboard's reads never write: no store append, no delivery, no spawn.
#[test]
fn the_scoreboard_module_writes_nothing_and_starts_nothing() {
    let text = read("src-tauri/src/scoreboard.rs");
    let code = text.split("#[cfg(test)]").next().unwrap();
    for needle in
        ["append_event", "AppCommand", "spawn", "pty_write", "std::fs::write", "Command::new"]
    {
        assert!(!code.contains(needle), "scoreboard.rs spells `{needle}`; it only reads");
    }
}

/// The live read goes through the stores' read path and never through the hub or the
/// app channel, so opening the view cannot start or wake anything (D-110).
#[test]
fn the_live_read_uses_only_the_stores_read_path() {
    let text = read("src-tauri/src/fleet.rs");
    let body = text
        .split("fn scoreboard_snapshot(")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("fleet.rs no longer has scoreboard_snapshot, which this test reads");
    assert!(body.contains("events_since"), "{body}");
    for needle in [".app.", "hub", "append_event", "AppCommand", "launch(", "spawn"] {
        assert!(!body.contains(needle), "scoreboard_snapshot spells `{needle}`:\n{body}");
    }
}
