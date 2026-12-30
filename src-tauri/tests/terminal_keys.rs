//! **The Mac's text keys reach a seat's terminal** (D-517). The bytes were typed into
//! Claude Code 2.1.358, codex 0.167.0 and opencode 2.2.5, which all read them the same.

const PROBE: &str = "src-tauri/tests/terminal_keys_probe/render.tsx";

#[allow(dead_code)] // this probe prints values, no markup
#[path = "common/render.rs"]
mod render;

#[test]
fn words_lines_and_new_lines_are_typed_as_every_harness_reads_them() {
    let Some(keys) = render::probe(PROBE, &[PROBE, "ui/src/ui/terminalKeys.ts"], "terminal keys")
    else {
        return;
    };
    let want = serde_json::json!({
        "wordLeft": "\u{1b}b",
        "wordRight": "\u{1b}f",
        "lineStart": "\u{1}",
        "lineEnd": "\u{5}",
        "newLine": "\u{1b}\r",
        "left": [null, null, null, null, null, null],
    });
    assert_eq!(keys, want, "`left` is what the terminal handles itself");
}
