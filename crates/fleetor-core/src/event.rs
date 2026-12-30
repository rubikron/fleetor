//! The append-only event log's payloads (BUILDING §4).
//!
//! Three variants. Phase 5 deleted the other ten along with the headless fleet
//! that emitted them — worker states, ticket moves, tool activity, reports, gate
//! results, review verdicts, mail routing. None of them describe a fleet of live
//! terminals, and keeping them "in case" would have left the log able to
//! describe a supervisor that no longer exists, which is how a ticket system
//! grows back.
//!
//! What is left is what the TUI fleet actually does: it messages, it moves panes
//! through a lifecycle, and it tells the operator when something is wrong.
//!
//! Three have been added back since, and the warning above is the standard each
//! had to clear. [`FleetEvent::Command`] (D-045) is something done *to* a
//! terminal rather than said to it. [`FleetEvent::Task`] (WP-05) is the deleted
//! `TicketMoved`'s nearest neighbour and the one to read carefully: it is a
//! **claim an agent wrote down**, not a state a supervisor moved. Nothing reads
//! it back to permit, order or refuse anything — the day something does, the
//! ticket system is back. [`FleetEvent::Handoff`] (WP-13) is the newest and is
//! held to exactly that test: `orch` saying the goal is met is a claim in the
//! log, and no delivery, spawn or verb behaves differently once one exists.

use crate::legacy_task::TaskChange;
use crate::order::OrderBody;
use crate::pane::{PaneId, PaneState};
use crate::task::ChainEntry;
use serde::{Deserialize, Serialize};

/// One entry in the append-only event log. `#[serde(tag = "type")]` gives each
/// variant a stable discriminator that also becomes the `kind` column in the DB.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum FleetEvent {
    /// One pane→pane message, **body included** — the append-only message log the
    /// feed replays, and the reason there is no mail queue any more.
    ///
    /// `accepted` means the target pane was live and the bytes were queued to its
    /// pty. It is deliberately not called `delivered`: nothing here knows whether
    /// the model at the other end read them, and a UI that claims otherwise is the
    /// worst failure mode this product has (L3). `group` is set on every leg of a
    /// broadcast fan-out so the feed can collapse them back into one row.
    Message {
        id: String,
        from: PaneId,
        to: PaneId,
        body: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group: Option<String>,
        accepted: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    /// One `fleet cmd` — an allowed slash command run in a pane's terminal, with
    /// the sender's reason for it (D-045).
    ///
    /// A variant of its own rather than a marked [`FleetEvent::Message`], because
    /// commands are not messages: nothing about one was framed, attributed or
    /// delivered the way a message is, and a UI that rendered it in the message
    /// record would be claiming a pane said something it never said.
    ///
    /// `why` is never empty — it is the reasoning chain the log exists to keep,
    /// so a later pass can study *when and why* the fleet decided to clear or
    /// compact rather than only that it did.
    ///
    /// `accepted` carries the same meaning it does on a message and no more: the
    /// pane was live and the bytes were queued to its pty. Whether the command
    /// actually ran is not observable from outside the TUI — it may have been
    /// queued behind a turn, or landed after unsubmitted text and been swallowed
    /// as prose (`docs/notes/command-channel-notes.md` §3–4). Nothing may render this
    /// as "executed".
    Command {
        id: String,
        from: PaneId,
        to: PaneId,
        command: String,
        why: String,
        accepted: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    /// **Legacy, read-only (D-100).** The pre-D-100 run-log task event; nothing
    /// writes it, and it stays so archived runs decode.
    ///
    /// One claim about a task block — the blackboard's whole storage (WP-05).
    ///
    /// `task` is the block's id; a post and every later update share it, which is
    /// how [`task::board`](crate::task::board) folds the log back into the board
    /// without a `tasks` table. `from` and `at` are what make each entry a claim
    /// *somebody made at a time*, rather than a state something asserted (Tier
    /// 1.6). `at` is on the payload, unlike a message's, because the board is
    /// read by replay in two places — the CLI and the UI — and only one of them
    /// ever sees the DB row's `ts` column.
    ///
    /// **Nothing consults this to decide anything.** Assignment travels as an
    /// ordinary `fleet send`; no delivery, ordering or permission anywhere reads
    /// task state. That sentence is the difference between a blackboard and the
    /// ticket system D-030 deleted — see `task.rs`'s module doc for the full
    /// tripwire list.
    Task { task: String, from: PaneId, at: i64, change: TaskChange },
    /// One entry in a task's chain (D-100). Lives in the target's task store,
    /// never in a run log. `task` is the per-target number.
    Chain { task: u64, from: PaneId, at: i64, run: String, lineage: String, entry: ChainEntry },
    /// `orch` declaring the whole goal met (WP-13) — what the fleet built, how
    /// anyone could check it, and what is still open.
    ///
    /// The third variant to clear the bar this module's header sets, and it
    /// clears it the same way [`FleetEvent::Task`] does: **nothing reads it back
    /// to permit, order or refuse anything.** It is a claim `orch` wrote down,
    /// not a state the fleet entered — no delivery, no spawn and no other verb
    /// behaves differently before or after one, and the day one does, what grew
    /// back is a delivery path that knows whether the mission is over.
    ///
    /// A variant of its own rather than a [`FleetEvent::Message`] to the
    /// operator, for the reason [`FleetEvent::Command`] is not one either: a
    /// message is something a pane *said* to an addressee, and rendering this as
    /// one would put words in `orch`'s mouth in the message record. It is also
    /// the reason there is no `accepted` field — nothing was written to a pty,
    /// so there is no such fact to carry (Tier 1.5).
    Handoff {
        id: String,
        from: PaneId,
        /// What the fleet built, in the operator's own terms.
        built: String,
        /// How anyone could check it. Never empty — `Handoff::new` refuses that.
        evidence: Vec<String>,
        /// What is unfinished or uncertain. Empty means nothing was named.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        open: Vec<String>,
    },
    /// `orch`'s claim of what the order should be (WP-42). The hub numbers it.
    OrderDrafted { draft: u64, from: PaneId, at: i64, body: OrderBody },
    /// The operator's intent; a `None` field is left as it was.
    OrderIntent {
        from: PaneId,
        at: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        purpose: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end_state: Option<String>,
    },
    /// The operator approving one numbered draft. No message path reads it.
    OrderApproved { draft: u64, from: PaneId, at: i64 },
    /// The operator setting the order aside.
    OrderShelved { from: PaneId, at: i64 },
    /// A numbered change to the approved order (D-342). Orch's wait for the
    /// operator; the operator's own apply at once. A newer one withdraws a pending one.
    OrderAmended {
        n: u64,
        from: PaneId,
        at: i64,
        seats: Vec<PaneId>,
        note: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        body: Option<crate::order::OrderBody>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        intent: Option<crate::order::IntentFields>,
    },
    /// The operator's Accept or Reject of a pending amendment.
    OrderAmendmentDecided { n: u64, from: PaneId, at: i64, accepted: bool },
    /// Orch asked the operator something (D-516). `n` is from the one series asks and
    /// pop-ups share, and an ask keeps it for good.
    AskOpened {
        n: u64,
        at: i64,
        question: String,
        /// The line of the order it touches.
        order: String,
        /// The tasks waiting on it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        holds: Vec<u64>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recommend: Option<String>,
    },
    /// The operator answered ask `n`. `accepted: false`: orch's pane refused the
    /// message, `detail` says why, and the ask is as it was.
    AskAnswered {
        n: u64,
        at: i64,
        answer: String,
        accepted: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    /// Ask `n` is settled: orch wrote what was settled, or the operator marked it done.
    AskDone {
        n: u64,
        at: i64,
        by: PaneId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        settled: Option<String>,
    },
    /// The operator chose not to answer ask `n`: the order stands.
    AskDismissed { n: u64, at: i64 },
    /// A worker tried to ask the operator and was told to ask the fleet (D-515).
    AskRefused { from: PaneId, at: i64, text: String },
    /// A harness dialog or permission request opened on a seat's screen (D-516). Never
    /// the screen's text or a keystroke: only the dialog's known name and what it asks for.
    PopUpOpened {
        n: u64,
        at: i64,
        pane: PaneId,
        harness: String,
        dialog: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<String>,
    },
    /// Pop-up `n` left the screen. `subject` only when it became known after opening.
    PopUpClosed {
        n: u64,
        at: i64,
        pane: PaneId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<String>,
    },
    /// A harness's plan usage, whenever its reading changes (D-516).
    PlanUsage(crate::plan::PlanUsage),
    /// A pane moved through its lifecycle (spawning → live → dead).
    ///
    /// **`harness` and `model` are carried on the spawn** (WP-25, M24). A run's
    /// `manifest.json` records which vendor ran in each seat and what model it was
    /// pointed at, and a live feed that could not say the same would be poorer
    /// than the archive of itself — an operator watching a mixed fleet come up
    /// would have to wait for the run to end to learn what came up. They are
    /// `Option` because they are facts about a placement: a transition that is not
    /// a spawn has none, and a pane that died carries no new answer.
    ///
    /// `model` is `None` on an attended seat even at spawn, which is the same
    /// honest absence [`crate::pane::PaneEntry`] keeps elsewhere — the operator's
    /// own pane runs their login, and the model that account defaults to is not a
    /// name this side of the pty knows (M2).
    ///
    /// **`mark` rides beside `harness` for the interface's sake** (#50, C56). It is
    /// the harness's own monogram, carried here rather than looked up because the
    /// lookup — `harness::by_name`, which is what a manifest reader uses — exists
    /// only on this side of the wire. An interface that had to derive a mark from
    /// the name would be deriving it with a branch, and a branch written for the
    /// registered harnesses is a third harness rendered as nothing. It travels with
    /// the name and is absent exactly when the name is.
    PaneState {
        pane: PaneId,
        from: PaneState,
        to: PaneState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harness: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mark: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
    },
    /// orch added a worker seat mid-run (D-247), written once the app holds it.
    /// The pane spawns like any other; nothing reads this back to act.
    SeatAdded {
        pane: PaneId,
        requested_by: PaneId,
        /// The worker whose request led to it, when orch named one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asked_by: Option<PaneId>,
        reason: String,
        harness: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
    },
    /// A worker seat's process was stopped; its seat stays (D-335).
    SeatSuspended { pane: PaneId, by: PaneId, reason: String },
    /// A suspended seat was let back up; it acts on its next message (D-335).
    SeatResumed { pane: PaneId, by: PaneId },
    /// A worker at its usage limit went on as another harness or model, in the same
    /// seat and worktree (D-508). Its new spawn follows as a `PaneState`.
    SeatMoved {
        pane: PaneId,
        by: PaneId,
        reason: String,
        from: crate::seats::SeatPick,
        to: crate::seats::SeatPick,
    },
    /// Free-form operational note. The honest-failure channel: a target that
    /// could not be read, a `fleet` binary that is not there, a socket that would
    /// not bind. Everything that would otherwise leave the shell looking fine
    /// while something the operator cares about is broken.
    Notice { level: NoticeLevel, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoticeLevel {
    Info,
    Warn,
    Error,
}

impl FleetEvent {
    /// The stable discriminator (the `type` tag), for the DB `kind` column and
    /// log lines. Derived from the serialized form so it can never drift.
    pub fn kind(&self) -> &'static str {
        match self {
            FleetEvent::Message { .. } => "message",
            FleetEvent::Command { .. } => "command",
            FleetEvent::Task { .. } => "task",
            FleetEvent::Chain { .. } => "chain",
            FleetEvent::Handoff { .. } => "handoff",
            FleetEvent::OrderDrafted { .. } => "order-drafted",
            FleetEvent::OrderIntent { .. } => "order-intent",
            FleetEvent::OrderApproved { .. } => "order-approved",
            FleetEvent::OrderShelved { .. } => "order-shelved",
            FleetEvent::OrderAmended { .. } => "order-amended",
            FleetEvent::OrderAmendmentDecided { .. } => "order-amendment-decided",
            FleetEvent::AskOpened { .. } => "ask-opened",
            FleetEvent::AskAnswered { .. } => "ask-answered",
            FleetEvent::AskDone { .. } => "ask-done",
            FleetEvent::AskDismissed { .. } => "ask-dismissed",
            FleetEvent::AskRefused { .. } => "ask-refused",
            FleetEvent::PopUpOpened { .. } => "pop-up-opened",
            FleetEvent::PopUpClosed { .. } => "pop-up-closed",
            FleetEvent::PlanUsage(_) => "plan-usage",
            FleetEvent::PaneState { .. } => "pane-state",
            FleetEvent::SeatAdded { .. } => "seat-added",
            FleetEvent::SeatSuspended { .. } => "seat-suspended",
            FleetEvent::SeatResumed { .. } => "seat-resumed",
            FleetEvent::SeatMoved { .. } => "seat-moved",
            FleetEvent::Notice { .. } => "notice",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `kind()` is the DB's `kind` column, so it must equal the serialized `type`
    /// tag for every variant.
    #[test]
    fn kind_matches_the_serialized_type_tag() {
        let events = [
            FleetEvent::SeatSuspended {
                pane: PaneId::Worker(3),
                by: PaneId::Orch,
                reason: "its block closed".into(),
            },
            FleetEvent::SeatResumed { pane: PaneId::Worker(3), by: PaneId::Operator },
            FleetEvent::SeatMoved {
                pane: PaneId::Worker(3),
                by: PaneId::Orch,
                reason: "its plan is used up".into(),
                from: "codex/gpt-5".parse().unwrap(),
                to: "claude-code".parse().unwrap(),
            },
            FleetEvent::SeatAdded {
                pane: PaneId::Worker(5),
                requested_by: PaneId::Orch,
                asked_by: Some(PaneId::Worker(2)),
                reason: "two parsers to write".into(),
                harness: "codex".into(),
                model: None,
            },
            FleetEvent::Message {
                id: "msg-1".into(),
                from: PaneId::Orch,
                to: PaneId::Worker(2),
                body: "take the parser".into(),
                group: None,
                accepted: true,
                detail: None,
            },
            FleetEvent::Command {
                id: "cmd-1".into(),
                from: PaneId::Worker(2),
                to: PaneId::Worker(2),
                command: "/compact keep the parser".into(),
                why: "finished the task block".into(),
                accepted: true,
                detail: None,
            },
            FleetEvent::Task {
                task: "task-1-0".into(),
                from: PaneId::Orch,
                at: 1_730_413_200_123,
                change: crate::legacy_task::TaskChange::Updated {
                    status: Some(crate::legacy_task::TaskStatus::Claimed),
                    note: Some("starting now".into()),
                },
            },
            crate::task::ChainEntry::status(crate::task::TaskStatus::Done, None).into_event(
                14,
                PaneId::Worker(2),
                "run-1",
                "lin-1",
            ),
            FleetEvent::Handoff {
                id: "handoff-1".into(),
                from: PaneId::Orch,
                built: "the parser accepts nested groups".into(),
                evidence: vec!["cargo test -p parser".into()],
                open: vec!["the error messages are still the tokenizer's".into()],
            },
            FleetEvent::OrderDrafted {
                draft: 1,
                from: PaneId::Orch,
                at: 1,
                body: OrderBody::default(),
            },
            FleetEvent::OrderIntent {
                from: PaneId::Operator,
                at: 2,
                purpose: Some("export reports".into()),
                end_state: None,
            },
            FleetEvent::OrderApproved { draft: 1, from: PaneId::Operator, at: 3 },
            FleetEvent::OrderShelved { from: PaneId::Operator, at: 4 },
            FleetEvent::OrderAmended {
                n: 1,
                from: PaneId::Orch,
                at: 5,
                seats: vec![PaneId::Worker(2)],
                note: "split block 2".into(),
                body: None,
                intent: None,
            },
            FleetEvent::OrderAmendmentDecided {
                n: 1,
                from: PaneId::Operator,
                at: 6,
                accepted: true,
            },
            FleetEvent::AskOpened {
                n: 1,
                at: 7,
                question: "keep the old invoices?".into(),
                order: "every invoice exports".into(),
                holds: vec![9],
                options: vec!["leave them out".into()],
                recommend: Some("leave them out".into()),
            },
            FleetEvent::AskAnswered {
                n: 1,
                at: 8,
                answer: "leave them out".into(),
                accepted: true,
                detail: None,
            },
            FleetEvent::AskDone { n: 1, at: 9, by: PaneId::Orch, settled: Some("out".into()) },
            FleetEvent::AskDismissed { n: 1, at: 9 },
            FleetEvent::AskRefused { from: PaneId::Worker(2), at: 9, text: "which one?".into() },
            FleetEvent::PopUpOpened {
                n: 2,
                at: 10,
                pane: PaneId::Worker(2),
                harness: "claude-code".into(),
                dialog: "permission".into(),
                subject: Some("Bash · git push".into()),
            },
            FleetEvent::PopUpClosed { n: 2, at: 11, pane: PaneId::Worker(2), subject: None },
            FleetEvent::PlanUsage(crate::plan::PlanUsage {
                harness: "codex".into(),
                plan: Some("pro".into()),
                windows: vec![crate::plan::PlanWindow {
                    label: "5 h".into(),
                    used_percent: 42.0,
                    resets_at_ms: Some(12),
                }],
                reached: false,
            }),
            FleetEvent::PaneState {
                pane: PaneId::Worker(2),
                from: PaneState::Spawning,
                to: PaneState::Live,
                harness: None,
                mark: None,
                model: None,
            },
            FleetEvent::Notice { level: NoticeLevel::Warn, text: "no fleet binary".into() },
        ];
        for event in events {
            let json: serde_json::Value = serde_json::to_value(&event).unwrap();
            assert_eq!(json["type"].as_str().unwrap(), event.kind());
        }
    }

    /// Panes cross the wire as bare strings, and the body survives the round-trip.
    #[test]
    fn a_message_event_round_trips_with_bare_pane_strings() {
        let event = FleetEvent::Message {
            id: "msg-1".into(),
            from: PaneId::Worker(1),
            to: PaneId::Worker(3),
            body: "I own src/api".into(),
            group: Some("grp-7".into()),
            accepted: false,
            detail: Some("pane is not live".into()),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains(r#""from":"worker-1""#), "{json}");
        assert!(json.contains(r#""to":"worker-3""#), "{json}");
        assert_eq!(serde_json::from_str::<FleetEvent>(&json).unwrap(), event);
    }

    /// A handoff is its own kind, carries no `accepted` field, and keeps every
    /// line of its evidence. The absent field is the load-bearing part: nothing
    /// was written to a pty, so there is no such fact to record, and a `false`
    /// there would read in the feed as a delivery that failed.
    #[test]
    fn a_handoff_event_is_its_own_kind_and_claims_nothing_about_a_pty() {
        let event = FleetEvent::Handoff {
            id: "handoff-1".into(),
            from: PaneId::Orch,
            built: "the parser accepts nested groups".into(),
            evidence: vec!["cargo test -p parser".into(), "fleet/integration @ a1b2c3d".into()],
            open: vec![],
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains(r#""type":"handoff""#), "{json}");
        assert!(json.contains(r#""from":"orch""#), "{json}");
        assert!(!json.contains("accepted"), "no pty was written to, so nothing claims one: {json}");
        assert!(!json.contains("open"), "an empty `open` is omitted rather than rendered: {json}");
        assert!(json.contains("fleet/integration"), "every line of evidence survives: {json}");
        assert_eq!(serde_json::from_str::<FleetEvent>(&json).unwrap(), event);
    }

    /// A command is its own kind on the wire and in the DB, so the UI can render
    /// it distinctly rather than as a message row — and the `why` survives, since
    /// an event that dropped it would keep the effect and lose the reasoning.
    #[test]
    fn a_command_event_is_its_own_kind_and_keeps_its_why() {
        let event = FleetEvent::Command {
            id: "cmd-1".into(),
            from: PaneId::Orch,
            to: PaneId::Worker(2),
            command: "/clear".into(),
            why: "the task changed completely".into(),
            accepted: true,
            detail: None,
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains(r#""type":"command""#), "{json}");
        assert!(json.contains(r#""why":"the task changed completely""#), "{json}");
        assert_eq!(serde_json::from_str::<FleetEvent>(&json).unwrap(), event);
    }
}
