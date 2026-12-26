//! A harness dialog on screen refuses messages and commands, never keystrokes (D-485).
//! A real pty draws the dialog's words; no harness and no tokens.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD, Engine};
use fleetor_core::pane::PaneId;
use fleetor_shell::placement::harness::claude_code;
use fleetor_shell::pty::{out_channel, Emit, PaneRegistry};
use portable_pty::CommandBuilder;

const PATIENCE: Duration = Duration::from_secs(10);
const PANE: PaneId = PaneId::Worker(1);

/// Claude Code's tool permission dialog, as `dialogs::DIALOGS` knows it.
const DIALOG: &str = "Do you want to proceed?\r\n ❯ 1. Yes\r\n   2. No, and tell Claude what to do differently (esc)";

#[derive(Default)]
struct Out(Mutex<HashMap<String, String>>);

impl Out {
    fn emitter(self: &Arc<Self>) -> Emit {
        let sink = self.clone();
        Arc::new(move |channel: &str, payload: String| {
            let bytes = STANDARD.decode(&payload).unwrap_or_default();
            sink.0
                .lock()
                .unwrap()
                .entry(channel.to_string())
                .or_default()
                .push_str(&String::from_utf8_lossy(&bytes));
        })
    }

    fn wait_for(&self, needle: &str) {
        let channel = out_channel(PANE);
        let deadline = Instant::now() + PATIENCE;
        while Instant::now() < deadline {
            if self.0.lock().unwrap().get(&channel).is_some_and(|t| t.contains(needle)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the pane never printed {needle:?}");
    }
}

fn scratch_registry_path() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fleetor-dialogs-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("panes.pids")
}

/// Draws the dialog, then clears the screen when it reads a line, as a TUI does once answered.
fn pane_with_dialog() -> (Arc<PaneRegistry>, Arc<Out>) {
    let out = Arc::new(Out::default());
    let registry = Arc::new(PaneRegistry::new(out.emitter(), scratch_registry_path()));
    let mut cmd = CommandBuilder::new("bash");
    cmd.arg("-c");
    cmd.arg(format!(
        "stty -echo; printf '%b' '{}'; IFS= read -r _; printf '\\033[2J\\033[H> answered\\n'; while IFS= read -r l; do echo \"got: $l\"; done",
        DIALOG.replace('\'', "")
    ));
    registry.spawn(PANE, cmd, claude_code().spec(), 24, 100).unwrap();
    out.wait_for("tell Claude");
    // The coalescer feeds the screen after its window; give it one.
    std::thread::sleep(Duration::from_millis(100));
    (registry, out)
}

#[test]
fn an_open_dialog_refuses_a_message_and_names_itself() {
    let (registry, _out) = pane_with_dialog();
    assert_eq!(registry.dialog(PANE), Some("permission"));
    let refused = registry.write_paste(PANE, "hello").expect_err("a dialog is open");
    assert!(refused.contains("has a dialog open (permission)"), "{refused}");
    let refused = registry.write_command(PANE, "/compact").expect_err("a dialog is open");
    assert!(refused.contains("the operator answers it"), "{refused}");
    registry.kill_all();
}

#[test]
fn the_operators_keystrokes_answer_it_and_messages_land_again() {
    let (registry, out) = pane_with_dialog();
    registry.write(PANE, b"1\r").expect("keystrokes are never refused");
    out.wait_for("answered");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(registry.dialog(PANE), None);
    registry.write_paste(PANE, "after").expect("the dialog is closed");
    registry.kill_all();
}
