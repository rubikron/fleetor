//! `fleet order` and the operator's order acts (WP-42, D-340–D-344).
//! The run log is the record; `order.md` is regenerated after every write.

use crate::hub::AppCommand;
use fleetor_core::event::FleetEvent;
use fleetor_core::needs_you::{Choice, Item, Kind, Link};
use fleetor_core::order::{
    self, AmendmentStatus, IntentFields, OrderStatus, OrderView, StandingOrder,
};
use fleetor_core::pane::PaneId;
use fleetor_core::time::now_ms;
use fleetor_core::wire::{OpResult, OrderAction};
use fleetor_core::Store;
use serde::Deserialize;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tokio::sync::mpsc;

/// Where the generated order and the project's standing orders live.
#[derive(Debug, Clone)]
pub struct OrderPaths {
    pub file: PathBuf,
    pub standing: Option<PathBuf>,
}

/// Serialises read-check-append so two acts never validate against the same state.
#[derive(Default)]
pub(crate) struct OrderSide {
    pub(crate) paths: OnceLock<OrderPaths>,
    write: Mutex<()>,
}

impl OrderSide {
    pub(crate) fn serve(
        &self,
        store: &dyn Store,
        app: &mpsc::UnboundedSender<AppCommand>,
        from: PaneId,
        action: OrderAction,
    ) -> OpResult {
        let _guard = self.write.lock().unwrap_or_else(|e| e.into_inner());
        match self.act(store, app, from, action) {
            Ok(order) => OpResult::Order { order: Box::new(order) },
            Err(message) => OpResult::Error { message },
        }
    }

    fn act(
        &self,
        store: &dyn Store,
        app: &mpsc::UnboundedSender<AppCommand>,
        from: PaneId,
        action: OrderAction,
    ) -> Result<OrderView, String> {
        let current = self.view(store)?;
        let event = match action {
            OrderAction::Show => return Ok(current),
            OrderAction::Draft { text } => draft(&current, from, &text)?,
            OrderAction::Intent { purpose, end_state } => {
                operator_only(from, "edits the intent")?;
                match current.status {
                    OrderStatus::None | OrderStatus::Drafting => {
                        FleetEvent::OrderIntent { from, at: now_ms(), purpose, end_state }
                    }
                    // D-342: after approval, the operator's edit is their own amendment.
                    OrderStatus::Approved => FleetEvent::OrderAmended {
                        n: next_amendment(&current),
                        from,
                        at: now_ms(),
                        seats: Vec::new(),
                        note: "The operator changed the intent.".into(),
                        body: None,
                        intent: Some(IntentFields { purpose, end_state }),
                    },
                    OrderStatus::Shelved => return Err("the goal was shelved".into()),
                }
            }
            OrderAction::Amend { seats, note, text } => amend(&current, from, seats, note, &text)?,
            OrderAction::Decide { n, accept } => {
                operator_only(from, "decides an amendment")?;
                let pending =
                    current.amendments.iter().find(|a| a.status == AmendmentStatus::Pending);
                match pending {
                    Some(a) if a.n == n => {}
                    Some(a) => {
                        return Err(format!("amendment {n} is not pending; amendment {} is", a.n))
                    }
                    None => return Err(format!("amendment {n} is not pending")),
                }
                FleetEvent::OrderAmendmentDecided { n, from, at: now_ms(), accepted: accept }
            }
            OrderAction::Approve { draft } => approve(&current, from, draft)?,
            OrderAction::Shelve => {
                operator_only(from, "shelves the goal")?;
                if current.status == OrderStatus::Shelved {
                    return Err("the goal is already shelved".into());
                }
                FleetEvent::OrderShelved { from, at: now_ms() }
            }
        };
        store.append_event(&event).map_err(|e| {
            format!("the log could not be written to, so nothing was recorded: {e}")
        })?;
        let view = self.view(store)?;
        for command in needs_you(&current, &event) {
            let _ = app.send(command);
        }
        self.write_file(&view);
        Ok(view)
    }

    /// A reopened run's log already holds its order (D-441): write `order.md` at
    /// start rather than waiting for the next order act.
    pub(crate) fn write_existing(&self, store: &dyn Store) {
        let _guard = self.write.lock().unwrap_or_else(|e| e.into_inner());
        match self.view(store) {
            Ok(view) if view.status != OrderStatus::None => self.write_file(&view),
            Ok(_) => {}
            Err(e) => eprintln!("hub: order.md not written: {e}"),
        }
    }

    fn write_file(&self, view: &OrderView) {
        if let Some(paths) = self.paths.get() {
            if let Err(e) = write_private(&paths.file, &order::render(view)) {
                eprintln!("hub: order.md not written: {e}");
            }
        }
    }

    fn view(&self, store: &dyn Store) -> Result<OrderView, String> {
        let log = store.events_since(0).map_err(|e| format!("the log could not be read: {e}"))?;
        let mut view = order::fold(log.iter().map(|(_, event)| event));
        if let Some(standing) = self.paths.get().and_then(|p| p.standing.as_deref()) {
            view.standing_orders = standing_orders(standing);
        }
        Ok(view)
    }
}

/// An orch amendment waits on the operator as a needs-you item (D-342, D-348);
/// it is withdrawn when superseded, decided in the panel, or the goal is shelved.
fn needs_you(before: &OrderView, event: &FleetEvent) -> Vec<AppCommand> {
    let pending = before.amendments.iter().find(|a| a.status == AmendmentStatus::Pending);
    let withdraw = |n: u64| AppCommand::WithdrawNeedsYou { key: format!("amend:{n}") };
    match event {
        FleetEvent::OrderAmended { n, from: PaneId::Orch, note, .. } => {
            let mut out: Vec<_> = pending.map(|a| withdraw(a.n)).into_iter().collect();
            out.push(AppCommand::RaiseNeedsYou { item: amendment_item(*n, note) });
            out
        }
        FleetEvent::OrderAmended { .. } => Vec::new(),
        FleetEvent::OrderAmendmentDecided { n, .. } => vec![withdraw(*n)],
        FleetEvent::OrderShelved { .. } => pending.map(|a| withdraw(a.n)).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn amendment_item(n: u64, note: &str) -> Item {
    let choice = |id: &str, label: &str, draft: String| Choice {
        id: id.into(),
        label: label.into(),
        draft: Some(draft),
    };
    Item {
        key: format!("amend:{n}"),
        kind: Kind::Prompt,
        seat: Some(PaneId::Orch),
        text: format!("Amendment {n}: {note}"),
        ask: Some("Accept this change to the approved order?".into()),
        choices: vec![
            choice(
                "accept",
                "Accept",
                format!("Amendment {n} accepted. `fleet order show` has the updated order."),
            ),
            choice(
                "reject",
                "Reject",
                format!("Amendment {n} rejected. The order stands as it was."),
            ),
        ],
        link: Some(Link::Order { section: None }),
        raised_ms: 0,
    }
}

fn draft(current: &OrderView, from: PaneId, text: &str) -> Result<FleetEvent, String> {
    if !matches!(from, PaneId::Orch | PaneId::Operator) {
        return Err("only orch drafts the order — message orch with what should change".into());
    }
    match current.status {
        OrderStatus::Approved => {
            return Err("the order is approved; changes now go through an amendment".into())
        }
        OrderStatus::Shelved => {
            return Err("the goal was shelved; there is nothing to draft".into())
        }
        _ => {}
    }
    let parsed = order::parse_draft(text)?;
    if let Some(claimed) = &parsed.intent {
        refuse_intent_change(&current.intent, claimed)?;
    }
    Ok(FleetEvent::OrderDrafted {
        draft: current.draft.unwrap_or(0) + 1,
        from,
        at: now_ms(),
        body: parsed.body,
    })
}

/// The intent is the operator's (D-341): a draft may repeat it, never change it.
fn refuse_intent_change(current: &IntentFields, claimed: &IntentFields) -> Result<(), String> {
    for (name, now, said) in [
        ("purpose", &current.purpose, &claimed.purpose),
        ("end_state", &current.end_state, &claimed.end_state),
    ] {
        if let Some(said) = said {
            if now.as_deref().map(str::trim) != Some(said.trim()) {
                return Err(format!(
                    "intent.{name} is the operator's to write. Remove it from [intent], or \
                     propose it with [suggest] end_state = \"…\" and ask the operator"
                ));
            }
        }
    }
    Ok(())
}

fn amend(
    current: &OrderView,
    from: PaneId,
    seats: Vec<PaneId>,
    note: String,
    text: &str,
) -> Result<FleetEvent, String> {
    if from != PaneId::Orch {
        return Err("only orch amends the order — message orch with what should change".into());
    }
    if current.status != OrderStatus::Approved {
        return Err("only an approved order is amended; before approval, redraft it".into());
    }
    if seats.is_empty() || note.trim().is_empty() {
        return Err("an amendment names the seats it affects (--seats) and why (--note)".into());
    }
    let parsed = order::parse_draft(text)?;
    if let Some(claimed) = &parsed.intent {
        refuse_intent_change(&current.intent, claimed)?;
    }
    if parsed.body == current.body {
        return Err("the amendment changes nothing in the order".into());
    }
    Ok(FleetEvent::OrderAmended {
        n: next_amendment(current),
        from,
        at: now_ms(),
        seats,
        note: note.trim().to_string(),
        body: Some(parsed.body),
        intent: None,
    })
}

fn next_amendment(current: &OrderView) -> u64 {
    current.amendments.iter().map(|a| a.n).max().unwrap_or(0) + 1
}

fn approve(current: &OrderView, from: PaneId, asked: Option<u64>) -> Result<FleetEvent, String> {
    operator_only(from, "approves the order")?;
    if current.status != OrderStatus::Drafting {
        return Err(match current.status {
            OrderStatus::None => "no draft to approve yet".into(),
            other => format!("the order is already {}", word(other)),
        });
    }
    let latest = current.draft.unwrap_or(0);
    if let Some(asked) = asked {
        if asked != latest {
            return Err(format!(
                "draft {asked} is not the latest (latest is {latest}); read it first"
            ));
        }
    }
    let missing: Vec<&str> = [
        ("purpose", current.intent.purpose.is_none()),
        ("end state", current.intent.end_state.is_none()),
        ("check", current.body.check.is_none()),
    ]
    .into_iter()
    .filter_map(|(name, absent)| absent.then_some(name))
    .collect();
    if !missing.is_empty() {
        return Err(format!("set the {} before approving", missing.join(", ")));
    }
    Ok(FleetEvent::OrderApproved { draft: latest, from, at: now_ms() })
}

fn operator_only(from: PaneId, what: &str) -> Result<(), String> {
    if from == PaneId::Operator {
        Ok(())
    } else {
        Err(format!("only the operator {what}"))
    }
}

fn word(status: OrderStatus) -> &'static str {
    match status {
        OrderStatus::None => "not started",
        OrderStatus::Drafting => "a draft",
        OrderStatus::Approved => "approved",
        OrderStatus::Shelved => "shelved",
    }
}

#[derive(Deserialize)]
struct StandingFile {
    #[serde(default)]
    orders: Vec<StandingEntry>,
}

#[derive(Deserialize)]
struct StandingEntry {
    text: String,
    #[serde(default)]
    check: Option<String>,
    #[serde(default)]
    from_run: Option<String>,
    #[serde(default)]
    retired_at: Option<i64>,
}

/// Active entries of S6's per-project store; a missing or unreadable file is none.
fn standing_orders(path: &Path) -> Vec<StandingOrder> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let Ok(file) = serde_json::from_str::<StandingFile>(&text) else { return Vec::new() };
    file.orders
        .into_iter()
        .filter(|o| o.retired_at.is_none())
        .map(|o| StandingOrder { text: o.text, check: o.check, from_run: o.from_run })
        .collect()
}

/// 0600 (D-244), through an exclusive temp and a rename so a planted link at
/// the target is replaced, never written through (as `safe_write` does).
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("md.{}.{}.tmp", std::process::id(), now_ms()));
    let mut file =
        std::fs::OpenOptions::new().append(true).create_new(true).mode(0o600).open(&tmp)?;
    let written = std::io::copy(&mut text.as_bytes(), &mut file).and_then(|_| file.sync_all());
    drop(file);
    let installed = written.and_then(|()| std::fs::rename(&tmp, path));
    if installed.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    installed
}
