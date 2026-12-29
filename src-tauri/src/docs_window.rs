//! A seat's documents in a window of their own (D-494). It mounts the document viewer
//! only, never a second `App` (D-073), and closing it leaves the fleet alone.

use fleetor_core::pane::PaneId;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

const PREFIX: &str = "docs-";
const OPEN: &str = "fleet://docs-windows";
const SHOW: &str = "fleet://docs-show";

/// Show `path` in `pane`'s documents window, opening it if there is none.
#[tauri::command(async)]
pub fn docs_window_open(
    app: AppHandle,
    pane: String,
    path: Option<String>,
    dark: bool,
) -> Result<(), String> {
    let pane = pane.parse::<PaneId>().map_err(|e| e.to_string())?;
    let label = format!("{PREFIX}{pane}");
    if let Some(window) = app.get_webview_window(&label) {
        app.emit_to(label.as_str(), SHOW, path).map_err(|e| e.to_string())?;
        let _ = window.unminimize();
        return window.set_focus().map_err(|e| e.to_string());
    }
    let page = page(pane, path.as_deref());
    let mut window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(page.into()))
        .title(format!("{pane} documents"))
        .inner_size(1000.0, 800.0)
        .min_inner_size(480.0, 320.0)
        .theme(Some(if dark { tauri::Theme::Dark } else { tauri::Theme::Light }));
    if let Some(store) = crate::webview_store() {
        window = window.data_store_identifier(store);
    }
    window.build().map_err(|e| e.to_string())?;
    announce(&app, None);
    Ok(())
}

/// The seats whose documents have a window.
#[tauri::command]
pub fn docs_windows(app: AppHandle) -> Vec<String> {
    open(&app, None)
}

fn open(app: &AppHandle, closed: Option<&str>) -> Vec<String> {
    app.webview_windows()
        .into_keys()
        .filter(|label| Some(label.as_str()) != closed)
        .filter_map(|label| label.strip_prefix(PREFIX).map(str::to_string))
        .collect()
}

fn announce(app: &AppHandle, closed: Option<&str>) {
    let _ = app.emit(OPEN, open(app, closed));
}

pub fn on_destroyed(app: &AppHandle, label: &str) {
    if label.starts_with(PREFIX) {
        announce(app, Some(label));
    }
}

/// The app is closing: a documents window must not keep it alive.
pub fn close_all(app: &AppHandle) {
    for (label, window) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = window.destroy();
        }
    }
}

/// `path` is a name an agent chose, so every byte but plain ones is escaped.
fn page(pane: PaneId, path: Option<&str>) -> String {
    let mut url = format!("index.html?docs={pane}");
    if let Some(path) = path {
        url.push_str("&path=");
        for byte in path.bytes() {
            if byte.is_ascii_alphanumeric() || b"-_.".contains(&byte) {
                url.push(byte as char);
            } else {
                url.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_cannot_add_to_the_address() {
        assert_eq!(page(PaneId::Orch, None), "index.html?docs=orch");
        assert_eq!(
            page(PaneId::Worker(2), Some("a b/é&docs=orch#x.md")),
            "index.html?docs=worker-2&path=a%20b%2F%C3%A9%26docs%3Dorch%23x.md"
        );
    }
}
