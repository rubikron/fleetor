//! `fleet ask`, the operator's acts on an ask, and the pop-up record (D-516).
//! The run log is the record; every number is read from it.

use crate::hub::Hub;
use fleetor_core::ask::{self, AskState};
use fleetor_core::event::FleetEvent;
use fleetor_core::message::Message;
use fleetor_core::pane::PaneId;
use fleetor_core::time::now_ms;
use fleetor_core::wire::{AskAction, OpResult};
use fleetor_core::Store;
use std::sync::Mutex;

/// Held across read-then-append, so a number is given once and an ask closes once.
#[derive(Default)]
pub(crate) struct AskSide {
    write: Mutex<()>,
}

impl AskSide {
    /// Append what `event` makes of the next number.
    fn next(
        &self,
        store: &dyn Store,
        event: impl FnOnce(u64) -> FleetEvent,
    ) -> Result<u64, String> {
        let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
        let n = ask::last_number(&store.events_since(0).map_err(unread)?) + 1;
        store.append_event(&event(n)).map_err(unwritten)?;
        Ok(n)
    }

    /// Append `event` to ask `n`, unless it is closed.
    fn on_live(&self, store: &dyn Store, n: u64, event: FleetEvent) -> Result<(), String> {
        let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
        live(store, n)?;
        store.append_event(&event).map_err(unwritten).map(|_| ())
    }
}

fn unread(e: impl std::fmt::Display) -> String {
    format!("the log could not be read: {e}")
}

fn unwritten(e: impl std::fmt::Display) -> String {
    format!("the log could not be written to, so nothing was recorded: {e}")
}

fn live(store: &dyn Store, n: u64) -> Result<(), String> {
    match ask::state(&store.events_since(0).map_err(unread)?, n) {
        None => Err(format!("there is no ask #{n}")),
        Some(AskState::Done) => Err(format!("ask #{n} is already done")),
        Some(AskState::Dismissed) => Err(format!("the operator dismissed ask #{n}")),
        Some(_) => Ok(()),
    }
}

fn some(text: Option<String>) -> Option<String> {
    text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

impl Hub {
    pub(crate) async fn ask(&self, from: PaneId, action: AskAction) -> OpResult {
        self.act(from, action).await.unwrap_or_else(|message| OpResult::Error { message })
    }

    async fn act(&self, from: PaneId, action: AskAction) -> Result<OpResult, String> {
        let store = self.store.as_ref();
        let recorded = |n: u64| OpResult::Recorded { record_id: format!("ask #{n}") };
        let operator_only = |what: &str| match from {
            PaneId::Operator => Ok(()),
            _ => Err(format!("only the operator {what} an ask")),
        };
        match action {
            AskAction::Open { question, .. } if matches!(from, PaneId::Worker(_)) => {
                Err(self.refuse_ask(from, question))
            }
            AskAction::Open { question, order, holds, options, recommend } => {
                if from != PaneId::Orch {
                    return Err("only orch asks the operator".into());
                }
                let (question, order) = (some(Some(question)), some(Some(order)));
                let question = question.ok_or("say what you are asking")?;
                let order = order.ok_or("--order names the line of the order it touches")?;
                for task in &holds {
                    self.known_task(*task)?;
                }
                let options = options.into_iter().filter_map(|o| some(Some(o))).collect();
                let recommend = some(recommend);
                let at = now_ms();
                let opened =
                    |n| FleetEvent::AskOpened { n, at, question, order, holds, options, recommend };
                self.asks.next(store, opened).map(recorded)
            }
            AskAction::Answer { n, text } => {
                operator_only("answers")?;
                let answer = some(Some(text)).ok_or("write something first")?;
                live(store, n)?;
                let said = self.tell_asker(format!("Responded to ask #{n}: {answer}")).await?;
                let OpResult::Delivered { accepted, detail, .. } = &said else { return Ok(said) };
                self.emit(FleetEvent::AskAnswered {
                    n,
                    at: now_ms(),
                    answer,
                    accepted: *accepted,
                    detail: detail.clone(),
                });
                Ok(said)
            }
            AskAction::Dismiss { n } => {
                operator_only("dismisses")?;
                live(store, n)?;
                let text = format!("Dismissed ask #{n}. The order stands as it is.");
                let said = self.tell_asker(text).await?;
                if matches!(said, OpResult::Delivered { accepted: true, .. }) {
                    let event = FleetEvent::AskDismissed { n, at: now_ms() };
                    self.asks.on_live(store, n, event)?;
                }
                Ok(said)
            }
            AskAction::Done { n, settled } => {
                if matches!(from, PaneId::Worker(_)) {
                    return Err("only orch or the operator closes an ask".into());
                }
                let settled = some(settled);
                if from == PaneId::Orch && settled.is_none() {
                    return Err(format!("say what was settled: `fleet ask done {n} \"…\"`"));
                }
                let event = FleetEvent::AskDone { n, at: now_ms(), by: from, settled };
                self.asks.on_live(store, n, event)?;
                Ok(recorded(n))
            }
        }
    }

    /// The operator's words to orch, on the path every message takes.
    async fn tell_asker(&self, text: String) -> Result<OpResult, String> {
        match self.deliver(Message::direct(PaneId::Operator, PaneId::Orch, text)).await {
            OpResult::Error { message } => Err(message),
            said => Ok(said),
        }
    }

    /// Log a worker's ask and say who to ask instead (D-515).
    pub(crate) fn refuse_ask(&self, from: PaneId, text: String) -> String {
        self.emit(FleetEvent::AskRefused { from, at: now_ms(), text });
        crate::hub::ASK_THE_FLEET.to_string()
    }

    /// Number and log a dialog that opened on `pane`'s screen.
    pub fn pop_up_opened(
        &self,
        pane: PaneId,
        harness: String,
        dialog: String,
        subject: Option<String>,
    ) -> Result<u64, String> {
        let at = now_ms();
        self.asks.next(self.store.as_ref(), |n| FleetEvent::PopUpOpened {
            n,
            at,
            pane,
            harness,
            dialog,
            subject,
        })
    }

    pub fn pop_up_closed(&self, n: u64, pane: PaneId, subject: Option<String>) {
        self.emit(FleetEvent::PopUpClosed { n, at: now_ms(), pane, subject });
    }

    /// Close what a run that stopped without closing it left open: those screens are gone.
    pub fn close_left_pop_ups(&self) {
        let log = self.store.events_since(0).unwrap_or_default();
        for (n, pane) in ask::open_pop_ups(&log) {
            self.pop_up_closed(n, pane, None);
        }
    }
}
