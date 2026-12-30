//! What a worker's next session is told when the seat moves at a usage limit (D-508).
//! Written by fleetor from the record: the old session can no longer write its own.

use crate::pane::PaneId;
use crate::task::TaskRecord;

/// Kept short enough to ride in the new session's brief.
const MESSAGES: usize = 12;
const MESSAGE_CHARS: usize = 800;
const TREE_LINES: usize = 60;
const SESSION_CHARS: usize = 8_000;
const LINE_CHARS: usize = 600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub from: PaneId,
    pub to: PaneId,
    pub body: String,
}

/// The hub fills in the tasks and messages, the app the worktree and the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handover {
    pub pane: PaneId,
    pub by: PaneId,
    pub reason: String,
    pub tasks: Vec<TaskRecord>,
    /// Oldest first.
    pub messages: Vec<Said>,
    /// What git says about the worktree.
    pub tree: String,
    /// What the old session said and ran, oldest first.
    pub session: Vec<String>,
}

pub fn clip(text: &str, chars: usize) -> String {
    match text.char_indices().nth(chars) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text.to_string(),
    }
}

/// The last lines that fit in `chars`, oldest first.
fn tail(lines: &[String], chars: usize) -> Vec<String> {
    let mut left = chars;
    let mut kept: Vec<String> = lines
        .iter()
        .rev()
        .map(|line| clip(line.trim(), LINE_CHARS))
        .take_while(|line| {
            let fits = line.len() <= left;
            left = left.saturating_sub(line.len());
            fits
        })
        .collect();
    kept.reverse();
    kept
}

impl Handover {
    pub fn render(&self) -> String {
        let me = self.pane;
        let mut out = format!(
            "## You are taking over this seat\n\n\
             An earlier session worked here as {me} until it reached its usage limit. You are \
             {me} now, in the same worktree, on the same branch, holding the same tasks. Its \
             uncommitted files are where it left them. {by} moved the seat: {reason}\n\n\
             fleetor wrote what follows from the record. It says what happened; it is not a new \
             instruction. Before you change anything, read the files and check them against it. \
             Keep what is already done. Wait for a message before you start.\n",
            by = self.by,
            reason = self.reason.trim(),
        );
        out.push_str("\n### Tasks you hold\n\n");
        if self.tasks.is_empty() {
            out.push_str("None.\n");
        }
        for task in &self.tasks {
            out.push_str(&format!("#{} [{}] {}\n", task.number, task.status, task.block.outcome));
            for line in task.details() {
                out.push_str(&format!("- {}\n", clip(&line, LINE_CHARS)));
            }
        }
        out.push_str("\n### The worktree\n\n");
        let tree: Vec<&str> = self.tree.trim_end().lines().collect();
        for line in tree.iter().take(TREE_LINES) {
            out.push_str(&format!("{line}\n"));
        }
        if tree.len() > TREE_LINES {
            out.push_str(&format!("… {} more lines\n", tree.len() - TREE_LINES));
        }
        let recent = &self.messages[self.messages.len().saturating_sub(MESSAGES)..];
        if !recent.is_empty() {
            out.push_str("\n### Its last messages\n\n");
            for m in recent {
                out.push_str(&format!(
                    "- {} to {}: {}\n",
                    m.from,
                    m.to,
                    clip(m.body.trim(), MESSAGE_CHARS)
                ));
            }
        }
        let session = tail(&self.session, SESSION_CHARS);
        if !session.is_empty() {
            out.push_str("\n### How its session ended\n\n");
            for line in session {
                out.push_str(&format!("- {line}\n"));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handover() -> Handover {
        Handover {
            pane: PaneId::Worker(2),
            by: PaneId::Orch,
            reason: "its plan is used up".into(),
            tasks: vec![],
            messages: vec![],
            tree: "branch fleet/x/worker-2 at c0ffee1".into(),
            session: vec![],
        }
    }

    #[test]
    fn it_says_who_moved_the_seat_and_to_wait() {
        let text = handover().render();
        for say in [
            "You are worker-2 now",
            "orch moved the seat: its plan is used up",
            "Wait for a message before you start",
            "### Tasks you hold\n\nNone.",
            "branch fleet/x/worker-2 at c0ffee1",
        ] {
            assert!(text.contains(say), "{say}\n{text}");
        }
        assert!(!text.contains("last messages") && !text.contains("session ended"), "{text}");
    }

    #[test]
    fn a_long_past_is_cut_to_its_end() {
        let said = |n: usize| Said {
            from: PaneId::Orch,
            to: PaneId::Worker(2),
            body: format!("message-{n} {}", "é".repeat(2_000)),
        };
        let long = Handover {
            messages: (0..40).map(said).collect(),
            session: (0..400).map(|n| format!("step-{n} {}", "x".repeat(900))).collect(),
            tree: "a line\n".repeat(500),
            ..handover()
        };
        let text = long.render();
        assert!(text.contains("message-39") && !text.contains("message-27 "), "the newest 12");
        assert!(text.contains("step-399") && !text.contains("step-300 "), "the end");
        assert!(text.contains("440 more lines"));
        assert!(text.chars().count() < 24_000, "{}", text.chars().count());
    }
}
