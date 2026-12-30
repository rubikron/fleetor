//! Every harness dialog and permission request, numbered when it opens and logged again
//! when it leaves the screen (D-516).
//!
//! It only looks (D-110). What it logs is the dialog's name from [`crate::dialogs`] and
//! what a permission asks for, never the screen's text or a keystroke.

use std::collections::HashMap;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

use fleetor_core::pane::PaneId;
use fleetor_server::Hub;

use crate::context_gauge::GaugeSources;
use crate::pty::PaneRegistry;

pub const LOOK_MS: u64 = 500;

/// Looks in a row without the dialog before it counts as closed: one can fall mid-repaint.
const GONE_AFTER: u8 = 2;

/// The dialogs the hook's marker is about; under any other it is an older request.
const PERMISSIONS: [&str; 2] = ["permission", "fetch permission"];

/// What one look at a seat found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pub harness: &'static str,
    /// The dialog on screen.
    pub dialog: Option<&'static str>,
    /// What a permission request asks for, when the harness's own hook says.
    pub subject: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Closed { n: u64, subject: Option<String> },
    Opened { harness: &'static str, dialog: String, subject: Option<String> },
}

struct Open {
    /// `None` until the log gave it a number.
    n: Option<u64>,
    dialog: Option<&'static str>,
    subject: Option<String>,
    logged_subject: bool,
    missed: u8,
}

/// One seat's pop-up. A seat shows one at a time.
#[derive(Default)]
pub struct Seat {
    open: Option<Open>,
    /// A subject whose dialog has left the screen. The hook's marker outlives the dialog
    /// until the tool finishes, so alone it opens nothing again.
    spent: Option<String>,
}

impl Seat {
    pub fn look(&mut self, seen: Seen) -> Vec<Step> {
        if self.spent != seen.subject {
            self.spent = None;
        }
        let fresh = match seen.dialog {
            Some(name) => seen.subject.clone().filter(|_| PERMISSIONS.contains(&name)),
            None => seen.subject.clone().filter(|_| self.spent.is_none()),
        };
        let mut steps = Vec::new();
        if let Some(open) = &mut self.open {
            let on_screen = match open.dialog {
                Some(name) => seen.dialog == Some(name),
                None => seen.dialog.is_some() || fresh.is_some(),
            };
            let same_subject = match (&open.subject, &fresh) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            };
            if on_screen && same_subject {
                open.missed = 0;
                open.dialog = open.dialog.or(seen.dialog);
                open.subject = open.subject.take().or(fresh);
                return steps;
            }
            let replaced = seen.dialog.is_some() || !same_subject;
            open.missed += 1;
            if !replaced && open.missed < GONE_AFTER {
                return steps;
            }
            steps.extend(self.close());
            if !replaced {
                self.spent = seen.subject;
                return steps;
            }
        }
        if seen.dialog.is_none() && fresh.is_none() {
            return steps;
        }
        steps.push(Step::Opened {
            harness: seen.harness,
            dialog: seen.dialog.unwrap_or("permission").to_string(),
            subject: fresh.clone(),
        });
        self.open = Some(Open {
            n: None,
            dialog: seen.dialog,
            logged_subject: fresh.is_some(),
            subject: fresh,
            missed: 0,
        });
        steps
    }

    /// The number the log gave the pop-up [`Step::Opened`] named; `None` when it could not.
    pub fn numbered(&mut self, n: Option<u64>) {
        if let Some(open) = &mut self.open {
            open.n = n;
        }
    }

    pub fn close(&mut self) -> Option<Step> {
        let open = self.open.take()?;
        let subject = open.subject.filter(|_| !open.logged_subject);
        Some(Step::Closed { n: open.n?, subject })
    }
}

/// Looks for as long as it lives; dropping it closes what is still open.
pub struct Watcher {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Watcher {
    pub fn start(hub: Arc<Hub>, registry: Arc<PaneRegistry>, gauges: Arc<GaugeSources>) -> Self {
        let (stop, rx) = mpsc::channel::<()>();
        hub.close_left_pop_ups();
        let thread = std::thread::spawn(move || {
            let mut seats: HashMap<PaneId, Seat> = HashMap::new();
            while let Err(RecvTimeoutError::Timeout) =
                rx.recv_timeout(Duration::from_millis(LOOK_MS))
            {
                let mut seen: HashMap<PaneId, Seen> =
                    seats.keys().map(|pane| (*pane, Seen::default())).collect();
                for (pane, observed) in registry.observed() {
                    let looked = match observed.exited {
                        true => Seen::default(),
                        false => Seen {
                            harness: observed.harness,
                            dialog: observed.dialog,
                            subject: gauges.permission(pane),
                        },
                    };
                    seen.insert(pane, looked);
                }
                for (pane, seen) in seen {
                    let seat = seats.entry(pane).or_default();
                    for step in seat.look(seen) {
                        log(&hub, pane, seat, step);
                    }
                }
            }
            for (pane, mut seat) in seats {
                if let Some(step) = seat.close() {
                    log(&hub, pane, &mut seat, step);
                }
            }
        });
        Self { stop: Some(stop), thread: Some(thread) }
    }
}

fn log(hub: &Hub, pane: PaneId, seat: &mut Seat, step: Step) {
    match step {
        Step::Closed { n, subject } => hub.pop_up_closed(n, pane, subject),
        Step::Opened { harness, dialog, subject } => {
            let n = hub.pop_up_opened(pane, harness.to_string(), dialog, subject);
            if let Err(e) = &n {
                eprintln!("pop-ups: {pane}'s dialog was not logged: {e}");
            }
            seat.numbered(n.ok());
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(dialog: Option<&'static str>, subject: Option<&str>) -> Seen {
        Seen { harness: "claude-code", dialog, subject: subject.map(str::to_string) }
    }

    fn opened(dialog: &str, subject: Option<&str>) -> Step {
        Step::Opened {
            harness: "claude-code",
            dialog: dialog.into(),
            subject: subject.map(str::to_string),
        }
    }

    fn closed(n: u64) -> Step {
        Step::Closed { n, subject: None }
    }

    #[test]
    fn a_dialog_opens_once_and_closes_when_it_has_left_the_screen() {
        let mut seat = Seat::default();
        assert_eq!(seat.look(seen(Some("folder trust"), None)), [opened("folder trust", None)]);
        seat.numbered(Some(4));
        assert!(seat.look(seen(Some("folder trust"), None)).is_empty());
        assert!(seat.look(seen(None, None)).is_empty(), "one look can fall mid-repaint");
        assert!(seat.look(seen(Some("folder trust"), None)).is_empty());
        assert!(seat.look(seen(None, None)).is_empty());
        assert_eq!(seat.look(seen(None, None)), [closed(4)]);
        assert!(seat.look(seen(None, None)).is_empty());
    }

    /// The hook's marker comes first, the screen follows, and the marker stays while the
    /// allowed command runs.
    #[test]
    fn a_permission_is_one_pop_up_from_marker_to_answer() {
        let push = Some("Bash · git push");
        let mut seat = Seat::default();
        assert_eq!(seat.look(seen(None, push)), [opened("permission", push)]);
        seat.numbered(Some(1));
        assert!(seat.look(seen(Some("permission"), push)).is_empty());
        assert!(seat.look(seen(None, push)).is_empty());
        assert_eq!(seat.look(seen(None, push)), [closed(1)]);
        assert!(seat.look(seen(None, push)).is_empty(), "the marker alone opens nothing again");
        assert_eq!(seat.look(seen(Some("permission"), push)), [opened("permission", push)]);
    }

    #[test]
    fn a_different_dialog_or_subject_is_the_next_pop_up() {
        let mut seat = Seat::default();
        seat.look(seen(Some("permission"), Some("Bash · ls")));
        seat.numbered(Some(1));
        let next = Some("Edit · src/a.rs");
        assert_eq!(
            seat.look(seen(Some("permission"), next)),
            [closed(1), opened("permission", next)]
        );
        seat.numbered(Some(2));
        assert_eq!(seat.look(seen(Some("survey"), None)), [closed(2), opened("survey", None)]);
    }

    #[test]
    fn a_subject_learned_late_is_on_the_close() {
        let mut seat = Seat::default();
        seat.look(seen(Some("permission"), None));
        seat.numbered(Some(1));
        seat.look(seen(Some("permission"), Some("Bash · ls")));
        let want = Step::Closed { n: 1, subject: Some("Bash · ls".into()) };
        assert_eq!(seat.close(), Some(want));
    }
}
