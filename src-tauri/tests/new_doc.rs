//! Which document opens by itself (D-493): the newest one written since the seat was
//! last looked at. Skips loudly without `esbuild` or `node`.

const PROBE: &str = "src-tauri/tests/new_doc_probe/render.tsx";

#[allow(dead_code)] // this probe prints values, no markup
#[path = "common/render.rs"]
mod render;

#[test]
fn only_a_file_just_written_opens() {
    let Some(all) = render::probe(PROBE, &[PROBE, "ui/src/viewer/useDocs.ts"], "new document")
    else {
        return;
    };
    assert_eq!(
        all,
        serde_json::json!({
            "edited": null,
            "written": "plan.md",
            "newest": "b.md",
            "ignored": null,
            "checkout": null,
        })
    );
}
