//! Text the operator typed that is not saved yet (D-502). A window says when it holds
//! some; closing that window, or the app, waits for it to be saved.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Manager, State, WebviewWindow, Window};

const MAIN: &str = "main";
/// How long a window that never answers can hold up a close.
const ANSWER: Duration = Duration::from_secs(3);
/// The page listens for this and saves; `ui/src/editor/pending.ts`.
const ASK: &str = "window.dispatchEvent(new Event('fleetor:closing'))";

#[derive(Default)]
pub struct Unsaved(Mutex<Ledger>);

#[derive(Default)]
struct Ledger {
    /// Windows holding unsaved text.
    holding: HashSet<String>,
    /// Closing window -> the windows asked to save, still to answer.
    waiting: HashMap<String, HashSet<String>>,
    /// Windows whose close was held once. A second close goes through.
    held: HashSet<String>,
}

impl Ledger {
    /// The windows to ask before `closing` may close; `None` lets it close now.
    fn hold(&mut self, closing: &str) -> Option<Vec<String>> {
        let ask: HashSet<String> =
            self.holding.iter().filter(|w| closing == MAIN || *w == closing).cloned().collect();
        if ask.is_empty() || !self.held.insert(closing.to_string()) {
            return None;
        }
        self.waiting.insert(closing.to_string(), ask.clone());
        Some(ask.into_iter().collect())
    }

    /// `window` says whether it still holds unsaved text. Returns the windows whose
    /// close can go on now.
    fn say(&mut self, window: &str, unsaved: bool) -> Vec<String> {
        if unsaved {
            self.holding.insert(window.to_string());
            // Asked and still holding: it could not save, so the close is off.
            self.waiting.retain(|_, asked| !asked.contains(window));
            return Vec::new();
        }
        self.holding.remove(window);
        let holding = &self.holding;
        self.held.retain(|w| if w == MAIN { !holding.is_empty() } else { holding.contains(w) });
        self.waiting.values_mut().for_each(|asked| {
            asked.remove(window);
        });
        let ready: Vec<String> =
            self.waiting.iter().filter(|(_, a)| a.is_empty()).map(|(w, _)| w.clone()).collect();
        ready.iter().for_each(|w| {
            self.waiting.remove(w);
        });
        ready
    }

    /// Nobody answered in time.
    fn give_up(&mut self, closing: &str) -> bool {
        self.waiting.remove(closing).is_some()
    }

    fn gone(&mut self, window: &str) {
        self.holding.remove(window);
        self.held.remove(window);
        self.waiting.remove(window);
    }
}

impl Unsaved {
    fn with<T>(&self, f: impl FnOnce(&mut Ledger) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// A window's unsaved text appeared, was saved, or could not be saved when asked.
#[tauri::command]
pub fn window_unsaved(window: WebviewWindow, state: State<'_, Unsaved>, unsaved: bool) {
    let ready = state.with(|l| l.say(window.label(), unsaved));
    for label in ready {
        close(window.app_handle(), &label);
    }
}

/// Should this close wait? If so the windows with unsaved text are asked to save, and
/// the close is repeated once they have.
pub fn hold_close(window: &Window) -> bool {
    let app = window.app_handle().clone();
    let closing = window.label().to_string();
    let Some(ask) = app.state::<Unsaved>().with(|l| l.hold(&closing)) else { return false };
    for label in ask {
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.eval(ASK);
        }
    }
    std::thread::spawn(move || {
        std::thread::sleep(ANSWER);
        if app.state::<Unsaved>().with(|l| l.give_up(&closing)) {
            close(&app, &closing);
        }
    });
    true
}

pub fn window_gone(window: &Window) {
    window.app_handle().state::<Unsaved>().with(|l| l.gone(window.label()));
}

fn close(app: &AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_close_waits_for_the_save_and_then_goes_on() {
        let mut l = Ledger::default();
        assert_eq!(l.hold("doc-1"), None, "nothing typed");
        l.say("doc-1", true);
        assert_eq!(l.hold("doc-2"), None, "another window's text is not its concern");
        assert_eq!(l.hold("doc-1"), Some(vec!["doc-1".into()]));
        assert_eq!(l.say("doc-1", false), ["doc-1"]);
        assert_eq!(l.hold("doc-1"), None);
    }

    #[test]
    fn the_app_waits_for_every_window() {
        let mut l = Ledger::default();
        l.say("doc-1", true);
        l.say(MAIN, true);
        assert_eq!(l.hold(MAIN).map(|a| a.len()), Some(2));
        assert!(l.say("doc-1", false).is_empty());
        assert_eq!(l.say(MAIN, false), [MAIN]);
    }

    #[test]
    fn text_that_cannot_be_saved_holds_the_first_close_only() {
        let mut l = Ledger::default();
        l.say("doc-1", true);
        assert!(l.hold(MAIN).is_some());
        assert!(l.say("doc-1", true).is_empty(), "it could not save");
        assert!(!l.give_up(MAIN), "the close is off, not late");
        assert_eq!(l.hold(MAIN), None, "asked again, it closes");

        l.say("doc-1", false);
        l.say("doc-1", true);
        assert!(l.hold(MAIN).is_some(), "new typing is asked about again");
        assert!(l.give_up(MAIN), "a window that never answers");
        assert_eq!(l.hold(MAIN), None);
    }

    #[test]
    fn a_closed_window_holds_nothing() {
        let mut l = Ledger::default();
        l.say("doc-1", true);
        l.gone("doc-1");
        assert_eq!(l.hold(MAIN), None);
    }
}
