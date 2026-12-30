//! `fleet order` and the operator's order acts (WP-42, D-340–D-344).
//! The run log is the record; `order.md` is regenerated after every write.

use crate::hub::AppCommand;
use fleetor_core::event::FleetEvent;
use fleetor_core::needs_you::{Choice, Item, Kind, Link};
use fleetor_core::order::{
    self, AmendmentStatus, IntentFields, OrderBody, OrderStatus, OrderView, StandingOrder,
};
use fleetor_core::order_page;
use fleetor_core::pane::PaneId;
use fleetor_core::seats::SeatOptions;
use fleetor_core::standing_orders;
use fleetor_core::time::now_ms;
use fleetor_core::wire::{OpResult, OrderAction};
use fleetor_core::Store;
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
    /// Guards every write; holds the newest revision orch has read (D-503). A reopened
    /// run starts over, so orch reads the order once before it writes.
    write: Mutex<i64>,
}

/// What the log says that the folded order does not.
struct Log {
    view: OrderView,
    /// The newest draft or accepted amendment, when the operator wrote it.
    operator_wrote: Option<i64>,
}

impl OrderSide {
    pub(crate) fn serve(
        &self,
        store: &dyn Store,
        app: &mpsc::UnboundedSender<AppCommand>,
        from: PaneId,
        action: OrderAction,
        options: Option<&SeatOptions>,
    ) -> OpResult {
        let mut orch_read = self.write.lock().unwrap_or_else(|e| e.into_inner());
        match self.act(store, app, from, action, options, &mut orch_read) {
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
        options: Option<&SeatOptions>,
        orch_read: &mut i64,
    ) -> Result<OrderView, String> {
        let Log { view: current, operator_wrote } = self.log(store)?;
        if from == PaneId::Orch
            && matches!(action, OrderAction::Draft { .. } | OrderAction::Amend { .. })
            && operator_wrote.is_some_and(|at| at > *orch_read)
        {
            return Err(UNREAD_EDIT.into());
        }
        let event = match action {
            OrderAction::Show => {
                if from == PaneId::Orch {
                    *orch_read = current.revision;
                }
                return Ok(paged(current, from));
            }
            OrderAction::Edit { revision, text } => {
                let events = edit(&current, from, revision, &text)?;
                if let Some(FleetEvent::OrderDrafted { body, .. }) = events.first() {
                    workers_fit(body, options, false)?;
                }
                for (i, event) in events.iter().enumerate() {
                    append(store, event).map_err(|e| match i {
                        0 => e,
                        _ => format!(
                            "only the draft was recorded, not the purpose or end state: {e}"
                        ),
                    })?;
                }
                let view = if events.is_empty() { current } else { self.log(store)?.view };
                if !events.is_empty() {
                    self.write_file(&view);
                }
                return Ok(paged(view, from));
            }
            OrderAction::Draft { text } => {
                let event = draft(&current, from, &text)?;
                if let FleetEvent::OrderDrafted { body, .. } = &event {
                    workers_fit(body, options, true)?;
                }
                event
            }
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
            OrderAction::Approve { draft } => {
                let event = approve(&current, from, draft)?;
                workers_fit(&current.body, options, true)?;
                event
            }
            OrderAction::Shelve => {
                operator_only(from, "shelves the goal")?;
                if current.status == OrderStatus::Shelved {
                    return Err("the goal is already shelved".into());
                }
                FleetEvent::OrderShelved { from, at: now_ms() }
            }
        };
        append(store, &event)?;
        let view = self.log(store)?.view;
        for command in needs_you(&current, &event) {
            let _ = app.send(command);
        }
        self.write_file(&view);
        Ok(paged(view, from))
    }

    /// Does this act record or start workers? Only then is the app asked what can run.
    pub(crate) fn names_workers(&self, store: &dyn Store, action: &OrderAction) -> bool {
        let listed = |body: OrderBody| !body.workers.is_empty();
        match action {
            OrderAction::Draft { text } => order::parse_draft(text).is_ok_and(|d| listed(d.body)),
            OrderAction::Edit { text, .. } => {
                order_page::parse_page(text).is_ok_and(|p| listed(p.body))
            }
            OrderAction::Approve { .. } => self.log(store).is_ok_and(|log| listed(log.view.body)),
            _ => false,
        }
    }

    /// A reopened run's log already holds its order (D-441): write `order.md` at
    /// start rather than waiting for the next order act.
    pub(crate) fn write_existing(&self, store: &dyn Store) {
        let _guard = self.write.lock().unwrap_or_else(|e| e.into_inner());
        match self.log(store).map(|log| log.view) {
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

    fn log(&self, store: &dyn Store) -> Result<Log, String> {
        let log = store.events_since(0).map_err(|e| format!("the log could not be read: {e}"))?;
        let mut view = order::fold(log.iter().map(|(_, event)| event));
        let newest = log.iter().rev().find(|(_, event)| order::is_order_event(event));
        view.revision = newest.map_or(0, |(seq, _)| *seq);
        if let Some(standing) = self.paths.get().and_then(|p| p.standing.as_deref()) {
            view.standing_orders = standing_orders(standing);
        }
        Ok(Log { view, operator_wrote: operator_wrote(&log) })
    }
}

const UNREAD_EDIT: &str = "the operator edited the order after you last read it. Run \
     `fleet order show`, keep the operator's changes and send yours again";

fn append(store: &dyn Store, event: &FleetEvent) -> Result<(), String> {
    store
        .append_event(event)
        .map(|_| ())
        .map_err(|e| format!("the log could not be written to: {e}"))
}

/// The page goes to the operator alone; agents read `order.md`'s syntax.
fn paged(mut view: OrderView, from: PaneId) -> OrderView {
    if from == PaneId::Operator {
        view.page = order_page::to_page(&view.intent, &view.body);
    }
    view
}

/// Only an accepted amendment counts, and the operator's own is accepted as it is made.
fn operator_wrote(log: &[(i64, FleetEvent)]) -> Option<i64> {
    let newest = log.iter().rev().find_map(|(seq, event)| match event {
        FleetEvent::OrderDrafted { from, .. } => Some((*seq, *from)),
        FleetEvent::OrderAmended { from: PaneId::Operator, .. } => Some((*seq, PaneId::Operator)),
        FleetEvent::OrderAmendmentDecided { accepted: true, .. } => Some((*seq, PaneId::Orch)),
        _ => None,
    });
    newest.filter(|(_, from)| *from == PaneId::Operator).map(|(seq, _)| seq)
}

/// The operator's typed page (D-503): a draft before approval, their own amendment
/// after it, nothing when it means what is already recorded.
fn edit(
    current: &OrderView,
    from: PaneId,
    revision: i64,
    text: &str,
) -> Result<Vec<FleetEvent>, String> {
    operator_only(from, "edits the order's page")?;
    if current.status == OrderStatus::Shelved {
        return Err("the goal was shelved; its order is read-only".into());
    }
    if revision != current.revision {
        return Err("the order changed since this page was read".into());
    }
    if let Some(a) = current.amendments.iter().find(|a| a.status == AmendmentStatus::Pending) {
        return Err(format!("accept or reject amendment {} first", a.n));
    }
    let mut page = order_page::parse_page(text).map_err(|e| e.to_string())?;
    order_page::fits_order_file(text, &page.body).map_err(|e| e.to_string())?;
    page.body.suggested_end_state = current.body.suggested_end_state.clone();

    let body = (page.body != current.body).then_some(page.body);
    // A blank value clears the field, in the event as in the fold.
    let changed = |now: &Option<String>, next: Option<String>| {
        (*now != next).then(|| next.unwrap_or_default())
    };
    let purpose = changed(&current.intent.purpose, page.intent.purpose);
    let end_state = changed(&current.intent.end_state, page.intent.end_state);
    let intent = purpose.is_some() || end_state.is_some();
    if body.is_none() && !intent {
        return Ok(Vec::new());
    }
    let at = now_ms();
    if current.status == OrderStatus::Approved {
        if let Some(body) = &body {
            workers_are_set(current, body)?;
        }
        let note =
            change_note(&current.body, body.as_ref(), purpose.is_some(), end_state.is_some());
        return Ok(vec![FleetEvent::OrderAmended {
            n: next_amendment(current),
            from,
            at,
            seats: Vec::new(),
            note,
            body,
            intent: intent.then_some(IntentFields { purpose, end_state }),
        }]);
    }
    let drafted = body.map(|body| FleetEvent::OrderDrafted {
        draft: current.draft.unwrap_or(0) + 1,
        from,
        at,
        body,
    });
    let intent = intent.then_some(FleetEvent::OrderIntent { from, at, purpose, end_state });
    Ok(drafted.into_iter().chain(intent).collect())
}

/// Every worker the order lists can run here (D-507).
fn workers_fit(
    body: &OrderBody,
    options: Option<&SeatOptions>,
    starting: bool,
) -> Result<(), String> {
    if body.workers.is_empty() {
        return Ok(());
    }
    let options = options.ok_or("the order's workers could not be checked; try again")?;
    options.to_start(&body.workers, starting).map(|_| ())
}

/// The order's workers start once, at Approve.
fn workers_are_set(current: &OrderView, next: &OrderBody) -> Result<(), String> {
    if next.workers == current.body.workers {
        return Ok(());
    }
    Err("the order's workers were started when it was approved; orch adds more with \
         `fleet seat add`"
        .into())
}

/// "The operator changed the purpose, blocks and limits."
fn change_note(
    now: &OrderBody,
    next: Option<&OrderBody>,
    purpose: bool,
    end_state: bool,
) -> String {
    let next = next.unwrap_or(now);
    let parts: Vec<&str> = [
        ("purpose", purpose),
        ("end state", end_state),
        ("check", now.check != next.check),
        ("situation", now.situation != next.situation),
        ("assumptions", now.assumptions != next.assumptions),
        ("approach", now.approach != next.approach || now.options != next.options),
        ("blocks", now.blocks != next.blocks),
        ("workers", now.workers != next.workers),
        ("predicted result", now.predicted != next.predicted),
        ("limits", now.limits != next.limits),
        ("list of what needs you", now.triggers != next.triggers),
    ]
    .into_iter()
    .filter_map(|(name, changed)| changed.then_some(name))
    .collect();
    let (last, rest) = parts.split_last().expect("called with a change");
    if rest.is_empty() {
        format!("The operator changed the {last}.")
    } else {
        format!("The operator changed the {} and {last}.", rest.join(", "))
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
    workers_are_set(current, &parsed.body)?;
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

/// Active entries of S6's per-project store (D-404); a missing or unreadable file is none.
fn standing_orders(path: &Path) -> Vec<StandingOrder> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| standing_orders::parse(&text).ok())
        .map(|file| standing_orders::active(&file))
        .unwrap_or_default()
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
