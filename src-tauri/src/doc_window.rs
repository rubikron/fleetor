//! One document in a window of its own (D-494). It mounts the document alone, never a
//! second `App` (D-073), and closing it leaves the fleet alone.

use std::hash::{DefaultHasher, Hash, Hasher};

use fleetor_core::pane::PaneId;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const PREFIX: &str = "doc-";
/// Each new window opens this far down and right of the last, in logical px.
const CASCADE: f64 = 32.0;

/// Show `pane`'s `path` in its own window, or bring that window forward.
#[tauri::command(async)]
pub fn doc_window_open(
    app: AppHandle,
    pane: String,
    path: String,
    dark: bool,
) -> Result<(), String> {
    let pane = pane.parse::<PaneId>().map_err(|e| e.to_string())?;
    let label = label(pane, &path);
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.unminimize();
        return window.set_focus().map_err(|e| e.to_string());
    }
    let page = page(pane, &path);
    let mut window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(page.into()))
        .title(format!("{path} ({pane})"))
        .inner_size(1000.0, 800.0)
        .min_inner_size(480.0, 320.0)
        .theme(Some(if dark { tauri::Theme::Dark } else { tauri::Theme::Light }));
    if let Some((x, y)) = next_position(&app) {
        window = window.position(x, y);
    }
    if let Some(store) = crate::webview_store() {
        window = window.data_store_identifier(store);
    }
    window.build().map_err(|e| e.to_string())?;
    Ok(())
}

/// The app is closing: a document's window must not keep it alive.
pub fn close_all(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = window.destroy();
        }
    }
}

fn next_position(app: &AppHandle) -> Option<(f64, f64)> {
    let main = app.get_webview_window("main")?;
    let at = main.outer_position().ok()?.to_logical::<f64>(main.scale_factor().ok()?);
    let open = app.webview_windows().keys().filter(|l| l.starts_with(PREFIX)).count();
    let step = CASCADE * (open % 10 + 1) as f64;
    Some((at.x + step, at.y + step))
}

/// A window label takes few characters, so the path goes in as a hash.
fn label(pane: PaneId, path: &str) -> String {
    let mut hash = DefaultHasher::new();
    path.hash(&mut hash);
    format!("{PREFIX}{pane}-{:016x}", hash.finish())
}

/// `path` is a name an agent chose, so every byte but plain ones is escaped.
fn page(pane: PaneId, path: &str) -> String {
    let mut url = format!("index.html?doc-of={pane}&path=");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_cannot_add_to_the_address() {
        assert_eq!(
            page(PaneId::Worker(2), "a b/é&doc-of=orch#x.md"),
            "index.html?doc-of=worker-2&path=a%20b%2F%C3%A9%26doc-of%3Dorch%23x.md"
        );
    }

    #[test]
    fn each_file_of_each_seat_has_its_own_window() {
        let one = label(PaneId::Orch, "docs/a.html");
        assert_eq!(one, label(PaneId::Orch, "docs/a.html"));
        assert_ne!(one, label(PaneId::Orch, "docs/b.html"));
        assert_ne!(one, label(PaneId::Worker(1), "docs/a.html"));
        assert!(one.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'), "{one}");
    }
}
