//! Which pane a socket peer belongs to (#94, D-235): the pane whose process the
//! peer descends from, found by walking parent pids from the pid the kernel
//! reports for the connection.

use std::sync::Arc;

use fleetor_core::pane::PaneId;
use fleetor_server::PeerIdentity;

use crate::pty::PaneRegistry;

const MAX_DEPTH: usize = 64;

pub struct PaneAncestry {
    registry: Arc<PaneRegistry>,
}

impl PaneAncestry {
    pub fn new(registry: Arc<PaneRegistry>) -> Self {
        Self { registry }
    }
}

impl PeerIdentity for PaneAncestry {
    fn pane_of(&self, pid: i32) -> Option<PaneId> {
        resolve(&self.registry.pane_pids(), pid, parent_of)
    }
}

/// The pane whose pid is `pid` or one of its ancestors, nearest first.
pub fn resolve(
    panes: &[(PaneId, i32)],
    pid: i32,
    parent: impl Fn(i32) -> Option<i32>,
) -> Option<PaneId> {
    let mut at = pid;
    for _ in 0..MAX_DEPTH {
        if at <= 1 {
            return None;
        }
        if let Some((pane, _)) = panes.iter().find(|(_, p)| *p == at) {
            return Some(*pane);
        }
        at = parent(at)?;
    }
    None
}

#[cfg(target_os = "macos")]
pub fn parent_of(pid: i32) -> Option<i32> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let got = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            &mut info as *mut _ as *mut libc::c_void,
            size,
        )
    };
    (got == size).then_some(info.pbi_ppid as i32)
}

#[cfg(not(target_os = "macos"))]
pub fn parent_of(_: i32) -> Option<i32> {
    None
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};

    /// `outer` runs `inner` as a child that prints its own pid then sleeps.
    fn tree(outer: &mut Command) -> (Child, i32) {
        let mut child = outer.stdout(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let grandchild = line.trim().parse().unwrap();
        (child, grandchild)
    }

    const PRINT_PID_AND_SLEEP: &str = "sleep 30 & echo $!; wait";

    #[test]
    fn a_grandchild_resolves_to_the_pane_of_its_ancestor() {
        let (mut child, grandchild) =
            tree(Command::new("sh").args(["-c", &format!("sh -c '{PRINT_PID_AND_SLEEP}'")]));
        let panes = [(PaneId::Worker(2), child.id() as i32), (PaneId::Orch, 999_999)];
        assert_eq!(resolve(&panes, grandchild, parent_of), Some(PaneId::Worker(2)));
        let _ = child.kill();
        let _ = child.wait();
        unsafe { libc::kill(grandchild, libc::SIGKILL) };
    }

    #[test]
    fn an_unrelated_pid_resolves_to_none() {
        let panes = [(PaneId::Worker(2), 999_999)];
        assert_eq!(resolve(&panes, std::process::id() as i32, parent_of), None);
    }

    #[test]
    fn a_sandboxed_descendant_still_resolves() {
        let (mut child, grandchild) = tree(Command::new("sandbox-exec").args([
            "-p",
            "(version 1)(allow default)",
            "sh",
            "-c",
            PRINT_PID_AND_SLEEP,
        ]));
        let panes = [(PaneId::Worker(1), child.id() as i32)];
        assert_eq!(resolve(&panes, grandchild, parent_of), Some(PaneId::Worker(1)));
        let _ = child.kill();
        let _ = child.wait();
        unsafe { libc::kill(grandchild, libc::SIGKILL) };
    }

    #[test]
    fn a_walk_that_never_reaches_a_pane_stops() {
        assert_eq!(resolve(&[(PaneId::Orch, 5)], 100, |pid| Some(pid + 1)), None);
        assert_eq!(resolve(&[(PaneId::Orch, 1)], 100, |_| Some(1)), None);
    }
}
