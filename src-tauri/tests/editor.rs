//! The Markdown editor's text and saves (D-502): an edit leaves every other byte alone,
//! and neither side's text is lost when both changed. Skips loudly without `esbuild`
//! or `node`.

const PROBE: &str = "src-tauri/tests/editor_probe/render.tsx";

#[allow(dead_code)] // this probe prints values, no markup
#[path = "common/render.rs"]
mod render;

#[test]
fn an_edit_changes_what_was_typed_and_a_save_never_drops_a_side() {
    let required =
        [PROBE, "ui/src/editor/eol.ts", "ui/src/editor/lineDiff.ts", "ui/src/editor/liveDoc.ts"];
    let Some(all) = render::probe(PROBE, &required, "Markdown editor") else { return };
    assert_eq!(
        all,
        serde_json::json!({
            "bytes": [],
            "diffs": [],
            "twoEdits": 2,
            "untouched": 0,
            "typedWhileSaving": [true, "one two", "one two", false],
            "idle": ["theirs", 1, false],
            "conflict": [false, "theirs 2", "mine", "theirs 2"],
            "stillTyping": [false, "theirs 2"],
            "keptMine": ["mine, more", false, null],
            "tookTheirs": ["theirs 3", "theirs 3", false],
            "failed": [false, "kept", "disk full"],
            "recovered": [true, "kept", null],
            "byHand": [false, "kept", true, "by hand"],
        })
    );
}
