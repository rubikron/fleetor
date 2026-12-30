//! **Attention only looks** (WP-35, D-170; D-110, Tier 1.4).
//!
//! `attention.rs`, the recorder `attention_record.rs` and the pop-up watcher `pop_ups.rs` may not spell any way to put bytes on a pty or to ask the hub
//! to deliver, and nothing on the message path may name it.

use std::path::{Path, PathBuf};

const ATTENTION: [&str; 3] =
    ["src-tauri/src/attention.rs", "src-tauri/src/attention_record.rs", "src-tauri/src/pop_ups.rs"];
const MESSAGE_PATH: [&str; 2] = ["src-tauri/src/deliver.rs", "crates/fleetor-server/src/hub.rs"];
const WRITE_NEEDLES: [&str; 9] = [
    "write_paste(",
    "write_command(",
    "type_framed(",
    "take_writer(",
    "write_all(",
    ".write(",
    "AppCommand::",
    "PaneWriter",
    ".handle(PaneId::",
];

fn read(rel: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("parent").to_path_buf();
    let file: PathBuf = root.join(rel);
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{} must exist: {e}", file.display()))
}

fn production(src: &str) -> &str {
    src.split("#[cfg(test)]").next().expect("split yields one")
}

#[test]
fn attention_spells_no_write() {
    for file in ATTENTION {
        let src = production(&read(file)).to_string();
        for needle in WRITE_NEEDLES {
            assert!(!src.contains(needle), "{file} spells `{needle}`: attention may not write");
        }
    }
}

#[test]
fn the_message_path_never_names_attention() {
    for file in MESSAGE_PATH {
        let src = read(file);
        assert!(!src.contains("attention"), "{file} names attention: it is UI-only");
    }
}

#[test]
fn the_roster_does_not_carry_attention() {
    let pane = read("crates/fleetor-core/src/pane.rs");
    assert!(!pane.contains("attention"), "PaneState and fleet roster stay untouched");
}
