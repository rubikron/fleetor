//! Attention over real ptys, no window, no tokens (WP-35, D-170).
//!
//! The threshold is not waited out: the clock handed to `fold` is moved instead.

use std::sync::Arc;
use std::time::{Duration, Instant};

use fleetor_core::pane::PaneId;
use fleetor_shell::attention::{fold, AttentionState, Observed, PaneSignals, QUIET_AFTER_MS};
use fleetor_shell::placement::harness::claude_code;
use fleetor_shell::pty::PaneRegistry;
use portable_pty::CommandBuilder;

fn registry() -> Arc<PaneRegistry> {
    let path = std::env::temp_dir().join(format!("wp35-attention-{}.json", std::process::id()));
    Arc::new(PaneRegistry::new(Arc::new(|_: &str, _: String| {}), path))
}

fn bash(script: &str) -> CommandBuilder {
    let mut cmd = CommandBuilder::new("bash");
    cmd.arg("-c");
    cmd.arg(script);
    cmd
}

fn observed(registry: &PaneRegistry, pane: PaneId) -> Option<Observed> {
    registry.observed().into_iter().find(|(p, _)| *p == pane).map(|(_, o)| o)
}

fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if ready() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("never saw: {what}");
}

fn state_at(observed: Observed, now_ms: u64) -> Option<AttentionState> {
    fold(&PaneSignals { now_ms, observed, transcript: None, permission: None }).map(|a| a.state)
}

#[test]
fn a_pane_goes_from_working_to_quiet_to_exited() {
    let registry = registry();
    let pane = PaneId::Worker(1);
    registry.spawn(pane, bash("echo ready; sleep 2"), claude_code().spec(), 24, 80).unwrap();

    wait_for("a paint", || observed(&registry, pane).is_some_and(|o| o.last_paint_ms.is_some()));
    let seen = observed(&registry, pane).unwrap();
    let painted = seen.last_paint_ms.unwrap();
    assert!(!seen.exited);
    assert_eq!(state_at(seen, painted + 1_000), Some(AttentionState::Working));
    assert_eq!(state_at(seen, painted + QUIET_AFTER_MS + 1), Some(AttentionState::Quiet));

    wait_for("the exit", || observed(&registry, pane).is_some_and(|o| o.exited));
    let gone = observed(&registry, pane).unwrap();
    assert_eq!(state_at(gone, painted + 1_000), Some(AttentionState::Exited));
    registry.kill_all();
}

#[test]
fn a_pane_that_has_painted_nothing_has_no_signal() {
    let registry = registry();
    let pane = PaneId::Worker(2);
    registry.spawn(pane, bash("sleep 3"), claude_code().spec(), 24, 80).unwrap();
    let seen = observed(&registry, pane).expect("the registry holds it");
    assert_eq!(seen.last_paint_ms, None);
    assert_eq!(state_at(seen, 1_000_000), None);
    registry.kill_all();
}

#[test]
fn an_operator_kill_leaves_no_entry_so_it_is_never_exited() {
    let registry = registry();
    let pane = PaneId::Worker(3);
    registry.spawn(pane, bash("echo ready; sleep 5"), claude_code().spec(), 24, 80).unwrap();
    wait_for("a paint", || observed(&registry, pane).is_some_and(|o| o.last_paint_ms.is_some()));
    registry.kill(pane).unwrap();
    assert!(observed(&registry, pane).is_none());
}
