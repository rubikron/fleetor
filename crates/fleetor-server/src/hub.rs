//! The routing hub — the server side of the fleet socket.
//!
//! One [`Hub`] serves every `fleet` CLI invocation in the fleet. It does exactly
//! two things: it decides *where* a message goes, and it writes down what
//! happened to it. It does not own the terminals — the app does, behind
//! [`AppCommand`] — and it does not hold anything.
//!
//! **There is no queue here.** Phase 5 removed the mail table, the turn boundary,
//! the ask/reply waiters and the lead event long-poll along with the headless
//! fleet that needed them. A live `claude` TUI is always writable, so a message
//! has nowhere to wait: it is typed into the target terminal, and whether that
//! worked is the answer the sender gets.
//!
//! **Persist-then-emit, after the ack.** `deliver` asks the app first and logs
//! second, so the feed records the real outcome and never an intention. That
//! ordering is the whole reason the app seam is request/response rather than
//! fire-and-forget.
//!
//! **Three arms do not follow that pattern, and they are the interesting ones.**
//! [`Hub::task`] (WP-05) never asks the app anything: `fleet task` only appends
//! to and replays the log. A board that reached a terminal would be a dispatcher,
//! and a delivery that read the board would be the `Assign` op D-030 deleted.
//! Neither happens, in either direction. [`Hub::record`] (WP-07) is the second:
//! a message to the human, who has no pty to ask about. [`Hub::handoff`]
//! (WP-13) is the third: `orch` declaring the goal met, which is a claim written
//! down and nothing else — nothing in this file or below it reads one back. All
//! three answer `OpResult::Recorded` — *entered the log, nothing was typed
//! anywhere* — which is the one word `accepted` must never be stretched to
//! cover (Tier 1.5).

use crate::order::{OrderPaths, OrderSide};
use anyhow::{Context, Result};
use fleetor_core::command::Command;
use fleetor_core::event::FleetEvent;
use fleetor_core::handoff::Handoff;
use fleetor_core::handover::{Handover, Said};
use fleetor_core::message::Message;
use fleetor_core::needs_you::{self, Choice, Item, Link};
use fleetor_core::pane::{PaneEntry, PaneId, PaneState};
use fleetor_core::seats::{SeatOptions, SeatPick};
use fleetor_core::task::{self, ChainEntry, Kind, TaskBlock, TaskRecord, TaskStatus};
use fleetor_core::wire::{
    Hello, Op, OpResult, OrderAction, Request, Response, SeatAction, TaskAction,
};
use fleetor_core::{ids, Store};
use fleetor_ipc::{Conn, Transport};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::{mpsc, oneshot};

/// What the hub asks the fleet app to do on its behalf. The hub routes,
/// something else owns the machinery — but **request/response** rather than
/// fire-and-forget, because `fleet send 3` needs a real yes/no and only the pty
/// registry knows whether pane 3 is alive.
#[derive(Debug)]
pub enum AppCommand {
    /// Type `text` into `to`'s terminal. Answer with whether the bytes were
    /// queued to a live pty.
    Deliver { to: PaneId, text: String, ack: oneshot::Sender<DeliveryResult> },
    /// Type an already-allowlisted slash command into `to`'s terminal (D-045).
    ///
    /// A variant of its own rather than a flag on `Deliver`, for two reasons that
    /// are both correctness rather than taste: `Deliver`'s batch-and-join
    /// contract (D-039) must stay exactly as it is, and a command that got joined
    /// into a batch would no longer have its `/` in column 0 — which is the whole
    /// difference between a command and a sentence about one.
    Command { to: PaneId, command: String, ack: oneshot::Sender<DeliveryResult> },
    /// Every pane the app currently holds, with its state.
    Roster { ack: oneshot::Sender<Vec<PaneEntry>> },
    /// Append one worker per pick to the running fleet, all or none (D-507); with no
    /// picks the app chooses one. Panes spawn when the UI mounts them, like any seat.
    AddSeats { picks: Vec<SeatPick>, ack: oneshot::Sender<Result<Vec<AddedSeat>, String>> },
    /// What a worker can run here, and what the workers run now.
    SeatOptions { ack: oneshot::Sender<SeatOptions> },
    /// Stop a live worker seat's process and keep the seat (D-335). Answers with
    /// where its work sits, `<branch> @ <commit>`, for the claims it releases.
    SuspendSeat { pane: PaneId, ack: oneshot::Sender<Result<String, String>> },
    /// Let a suspended seat spawn again; the pane comes up when the UI mounts it.
    ResumeSeat { pane: PaneId, ack: oneshot::Sender<Result<(), String>> },
    /// Go on with a worker at its limit as `to` (D-508): the app finishes and keeps the
    /// handover, stops the old process, and the pane comes up when the UI mounts it.
    /// Answers with what the seat ran before.
    MoveSeat {
        pane: PaneId,
        to: SeatPick,
        handover: Box<Handover>,
        ack: oneshot::Sender<Result<SeatPick, String>>,
    },
    /// Merge `pane`'s branch into the fleet's integration branch (D-512). Answers with the
    /// new commit, or why nothing changed.
    Merge { pane: PaneId, message: String, ack: oneshot::Sender<Result<String, String>> },
    /// Is this worker at a usage limit, as far as its harness says?
    AtLimit { pane: PaneId, ack: oneshot::Sender<bool> },
    /// Raise a needs-you item from a verb handler (D-380); the app logs it.
    RaiseNeedsYou { item: fleetor_core::needs_you::Item },
    /// The condition behind an open item went away without the operator.
    WithdrawNeedsYou { key: String },
    /// The operator's pick on an open item (D-369); the app runs its handler.
    ResolveNeedsYou { key: String, choice: String, ack: oneshot::Sender<Result<(), String>> },
}

/// The seat the app appended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedSeat {
    pub pane: PaneId,
    pub harness: String,
    pub model: Option<String>,
}

/// The app's answer to an [`AppCommand::Deliver`]. `accepted` means the pane was
/// live and the bytes went to its pty — deliberately not "delivered", because
/// nothing on this side of the pty knows whether the model read them (L3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryResult {
    pub accepted: bool,
    pub detail: Option<String>,
}

impl DeliveryResult {
    pub fn accepted() -> Self {
        Self { accepted: true, detail: None }
    }

    pub fn rejected(detail: impl Into<String>) -> Self {
        Self { accepted: false, detail: Some(detail.into()) }
    }
}

/// Each of these becomes a sentence on the sending model's stderr, so each says
/// what to do about it rather than only what went wrong.
const APP_GONE: &str = "the fleet app is not accepting commands — its window may have closed";
const APP_DROPPED: &str =
    "the fleet app took the message but never answered — treat it as not delivered";

struct HubState {
    /// Who last got a message *through* to each pane — the target `fleet reply`
    /// resolves to. Only successful deliveries land here: replying to a pane that
    /// never actually heard from you is not a reply.
    last_inbound_from: Mutex<HashMap<PaneId, PaneId>>,
    /// Seats suspended in this run (D-335): sends are refused, broadcasts skip them.
    suspended: Mutex<HashSet<PaneId>>,
}

impl HubState {
    fn new() -> Arc<Self> {
        Arc::new(HubState {
            last_inbound_from: Mutex::new(HashMap::new()),
            suspended: Mutex::new(HashSet::new()),
        })
    }
}

/// The routing hub. Cheap to clone (everything shared behind `Arc`).
pub struct Hub {
    state: Arc<HubState>,
    store: Arc<dyn Store>,
    app: mpsc::UnboundedSender<AppCommand>,
    tasks: Option<TaskSide>,
    peers: OnceLock<PeerCheck>,
    order: OrderSide,
}

/// Which pane a connecting process belongs to, by what the kernel says about it.
pub trait PeerIdentity: Send + Sync {
    fn pane_of(&self, pid: i32) -> Option<PaneId>;
}

struct PeerCheck {
    identity: Arc<dyn PeerIdentity>,
    allow_unverified_operator: bool,
}

/// The run and lineage every chain entry this hub writes is stamped with.
#[derive(Debug, Clone)]
pub struct TaskContext {
    pub run: String,
    pub lineage: String,
}

/// The target's task store (D-100). Written only by [`Hub::task`].
struct TaskSide {
    store: Arc<dyn Store>,
    ctx: TaskContext,
    /// Held across read-then-append, so a number is assigned once.
    write: Mutex<()>,
}

const NO_TASK_STORE: &str = "this fleet has no task store attached, so `fleet task` cannot \
                             record or read anything — tell the operator";

impl Hub {
    /// A hub whose pane ops are served by the fleet app holding the pty registry.
    /// There is no other kind — a hub with nowhere to deliver could only ever
    /// refuse, and pretending otherwise is what a `None` app would have bought.
    pub fn new(store: Arc<dyn Store>, app: mpsc::UnboundedSender<AppCommand>) -> Arc<Hub> {
        Arc::new(Hub {
            state: HubState::new(),
            store,
            app,
            tasks: None,
            peers: OnceLock::new(),
            order: OrderSide::default(),
        })
    }

    /// A hub that also serves `fleet task` from the target's task store.
    pub fn with_tasks(
        store: Arc<dyn Store>,
        app: mpsc::UnboundedSender<AppCommand>,
        tasks: Arc<dyn Store>,
        ctx: TaskContext,
    ) -> Arc<Hub> {
        Arc::new(Hub {
            state: HubState::new(),
            store,
            app,
            tasks: Some(TaskSide { store: tasks, ctx, write: Mutex::new(()) }),
            peers: OnceLock::new(),
            order: OrderSide::default(),
        })
    }

    /// Bind each socket connection to the pane its process belongs to (#94):
    /// `Hello.pane` becomes a claim checked against `identity`.
    pub fn verify_peers(
        self: Arc<Self>,
        identity: Arc<dyn PeerIdentity>,
        allow_unverified_operator: bool,
    ) -> Arc<Self> {
        let _ = self.peers.set(PeerCheck { identity, allow_unverified_operator });
        self
    }

    /// Seats a reopened run ended with suspended (D-335).
    pub fn with_suspended(self: Arc<Self>, panes: impl IntoIterator<Item = PaneId>) -> Arc<Self> {
        self.suspended().extend(panes);
        self
    }

    /// Where `order.md` is regenerated and standing orders are read (WP-42).
    pub fn with_order(self: Arc<Self>, paths: OrderPaths) -> Arc<Self> {
        let _ = self.order.paths.set(paths);
        self.order.write_existing(self.store.as_ref());
        self
    }

    /// `Some(reason)` when this connection may not speak as `claimed`.
    fn refusal(&self, claimed: PaneId, peer: Option<i32>) -> Option<String> {
        let check = self.peers.get()?;
        match peer.and_then(|pid| check.identity.pane_of(pid)) {
            Some(real) if real == claimed => None,
            Some(real) => {
                Some(format!("refused: this connection belongs to {real}, not {claimed} (#94)"))
            }
            None if claimed == PaneId::Operator && check.allow_unverified_operator => None,
            None => Some("refused: this process is not inside a fleet pane (#94)".into()),
        }
    }

    /// Bind the transport, then serve until cancelled.
    pub async fn run(self: Arc<Self>, transport: Arc<dyn Transport>) -> Result<()> {
        let listener = transport.bind().await.context("binding hub socket")?;
        self.serve(listener).await
    }

    /// Serve an already-bound listener until the task is cancelled. Each
    /// connection gets its own task; a connection error drops that client only,
    /// never the hub. (Taking a bound listener lets a caller connect without
    /// racing the bind.)
    pub async fn serve(self: Arc<Self>, listener: fleetor_ipc::Listener) -> Result<()> {
        loop {
            let conn = match listener.accept().await {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("hub: accept failed: {e}");
                    continue;
                }
            };
            let hub = self.clone();
            tokio::spawn(async move {
                if let Err(e) = hub.serve_conn(conn).await {
                    eprintln!("hub: connection ended: {e}");
                }
            });
        }
    }

    /// One connection: read the `Hello`, then loop request→response.
    async fn serve_conn(self: Arc<Self>, mut conn: Conn) -> Result<()> {
        let hello: Hello = match conn.read_json().await? {
            Some(h) => h,
            None => return Ok(()), // client hung up before saying hello
        };
        let refusal = self.refusal(hello.pane, conn.peer_pid());
        while let Some(req) = conn.read_json::<Request>().await? {
            let id = req.id.clone();
            let result = match &refusal {
                Some(message) => OpResult::Error { message: message.clone() },
                None => self.handle(hello.pane, req.op).await,
            };
            conn.write_json(&Response::new(id, result)).await?;
        }
        Ok(())
    }

    /// Serve one op as if it had arrived over the socket.
    ///
    /// Public because the operator has no socket to dial (WP-07): the UI's
    /// composer calls this directly with `from: PaneId::Operator`, which is how
    /// "operator → pane rides the existing path unmodified" is true by
    /// construction rather than by a second implementation that resembles it.
    /// The CLI reaches the identical function through [`Hub::serve_conn`].
    ///
    pub async fn handle(&self, from: PaneId, op: Op) -> OpResult {
        match op {
            Op::Send { to, text } => self.send(from, to, text).await,
            Op::Broadcast { text } => self.broadcast(from, text).await,
            Op::Reply { text } => self.reply(from, text).await,
            Op::Cmd { to, command, why } => self.cmd(from, to, command, why).await,
            Op::Task { action } => self.task_and_tell(from, action).await,
            Op::Handoff { built, evidence, open, goal } => {
                self.handoff(from, built, evidence, open, goal)
            }
            Op::Order { action } => self.order(from, action).await,
            Op::Merge { task } => self.merge(from, task).await,
            Op::Roster => self.roster().await,
            Op::Resolve { key, choice } => self.resolve(from, key, choice).await,
            Op::Seat { action: SeatAction::Add { seats, reason, asked_by } } => {
                self.add_seats(from, seats, reason, asked_by).await
            }
            Op::Seat { action: SeatAction::Options } => match self.seat_options().await {
                Ok(options) => OpResult::SeatOptions { options },
                Err(message) => OpResult::Error { message },
            },
            Op::Seat { action: SeatAction::Suspend { pane, reason } } => {
                self.suspend_seat(from, pane, reason).await
            }
            Op::Seat { action: SeatAction::Resume { pane } } => self.resume_seat(from, pane).await,
            Op::Seat { action: SeatAction::Limit { pane } } => self.seat_limit(pane).await,
            Op::Seat { action: SeatAction::Move { pane, to, reason } } => {
                self.move_seat(from, pane, to, reason).await
            }
        }
    }

    /// The operator's pick on a needs-you item; the app logs it and runs its handler.
    async fn resolve(&self, from: PaneId, key: String, choice: String) -> OpResult {
        if from != PaneId::Operator {
            return OpResult::Error {
                message: "only the operator answers a needs-you item".into(),
            };
        }
        let (ack, rx) = oneshot::channel();
        let command = AppCommand::ResolveNeedsYou { key: key.clone(), choice, ack };
        if self.app.send(command).is_err() {
            return OpResult::Error { message: APP_GONE.to_string() };
        }
        match rx.await {
            Ok(Ok(())) => OpResult::Recorded { record_id: key },
            Ok(Err(message)) => OpResult::Error { message },
            Err(_) => OpResult::Error { message: APP_DROPPED.to_string() },
        }
    }

    /// The order's acts. Approve also starts the workers it lists (D-507).
    async fn order(&self, from: PaneId, action: OrderAction) -> OpResult {
        let options = match self.order.names_workers(self.store.as_ref(), &action) {
            true => self.seat_options().await,
            false => Err(String::new()),
        };
        let approving = matches!(action, OrderAction::Approve { .. });
        let result =
            self.order.serve(self.store.as_ref(), &self.app, from, action, options.as_ref().ok());
        let (true, OpResult::Order { order }, Ok(options)) = (approving, &result, options) else {
            return result;
        };
        let new = options.to_start(&order.body.workers, false).unwrap_or_default();
        if new.is_empty() {
            return result;
        }
        match self.start_seats(new.iter().map(|w| w.run.clone()).collect()).await {
            Ok(added) => {
                for (seat, planned) in added.into_iter().zip(new) {
                    let why = planned.why.clone().unwrap_or_else(|| "listed in the order".into());
                    self.log_seat(from, None, why, seat);
                }
                result
            }
            Err(why) => OpResult::Error {
                message: format!("the order is approved, but its workers did not start: {why}"),
            },
        }
    }

    async fn seat_options(&self) -> Result<SeatOptions, String> {
        let (ack, rx) = oneshot::channel();
        self.app.send(AppCommand::SeatOptions { ack }).map_err(|_| APP_GONE.to_string())?;
        rx.await.map_err(|_| APP_DROPPED.to_string())
    }

    async fn start_seats(&self, picks: Vec<SeatPick>) -> Result<Vec<AddedSeat>, String> {
        let (ack, rx) = oneshot::channel();
        self.app.send(AppCommand::AddSeats { picks, ack }).map_err(|_| APP_GONE.to_string())?;
        rx.await.map_err(|_| APP_DROPPED.to_string())?
    }

    fn log_seat(&self, by: PaneId, asked_by: Option<PaneId>, reason: String, seat: AddedSeat) {
        self.emit(FleetEvent::SeatAdded {
            pane: seat.pane,
            requested_by: by,
            asked_by,
            reason,
            harness: seat.harness,
            model: seat.model,
        });
    }

    /// `fleet seat add`: orch's alone. Logged after the app holds the seats.
    async fn add_seats(
        &self,
        from: PaneId,
        picks: Vec<SeatPick>,
        reason: String,
        asked_by: Option<PaneId>,
    ) -> OpResult {
        let error = |message: String| OpResult::Error { message };
        if from != PaneId::Orch {
            return error(format!(
                "only orch adds a seat, and you are {from} — ask orch for a teammate: `fleet \
                 send orch \"<what you need help with and why>\"`"
            ));
        }
        let reason = reason.trim().to_string();
        if reason.is_empty() {
            return error("a seat needs --reason \"<why the fleet needs another worker>\"".into());
        }
        if asked_by.is_some_and(|p| !matches!(p, PaneId::Worker(_))) {
            return error("--asked-by names the worker who asked, like `--asked-by 2`".into());
        }
        let added = match self.start_seats(picks).await {
            Ok(added) if !added.is_empty() => added,
            Ok(_) => return error("the app added no worker".into()),
            Err(why) => return error(why),
        };
        let item = seat_item(&added, asked_by, &reason);
        let panes: Vec<String> = added.iter().map(|s| s.pane.to_string()).collect();
        for seat in added {
            self.log_seat(from, asked_by, reason.clone(), seat);
        }
        let _ = self.app.send(AppCommand::RaiseNeedsYou { item });
        OpResult::Recorded { record_id: panes.join(" ") }
    }

    /// `fleet seat suspend`: orch's or the operator's (D-335). The app stops the
    /// process; the seat's open claims are released with the reason.
    async fn suspend_seat(&self, from: PaneId, pane: PaneId, reason: String) -> OpResult {
        let error = |message: String| OpResult::Error { message };
        if let Err(why) = seat_changer(from, pane, "suspends") {
            return error(why);
        }
        let reason = reason.trim().to_string();
        if reason.is_empty() {
            return error(format!("a suspend needs --reason \"<why {pane} stops now>\""));
        }
        if self.suspended().contains(&pane) {
            return error(format!("{pane} is already suspended"));
        }
        let (ack, rx) = oneshot::channel();
        if self.app.send(AppCommand::SuspendSeat { pane, ack }).is_err() {
            return error(APP_GONE.to_string());
        }
        let place = match rx.await {
            Ok(Ok(place)) => place,
            Ok(Err(why)) => return error(why),
            Err(_) => return error(APP_DROPPED.to_string()),
        };
        self.suspended().insert(pane);
        let why = format!("{pane} suspended by {from}: {reason}");
        if let Some(side) = &self.tasks {
            side.release_claims(from, pane, &why, &place);
        }
        self.emit(FleetEvent::SeatSuspended { pane, by: from, reason });
        OpResult::Recorded { record_id: pane.to_string() }
    }

    /// `fleet seat resume`: the seat may spawn again, on its session. Nothing is
    /// typed into it, so it acts only on the next message (D-110).
    async fn resume_seat(&self, from: PaneId, pane: PaneId) -> OpResult {
        let error = |message: String| OpResult::Error { message };
        if let Err(why) = seat_changer(from, pane, "resumes") {
            return error(why);
        }
        if !self.suspended().contains(&pane) {
            return error(format!("{pane} is not suspended"));
        }
        let (ack, rx) = oneshot::channel();
        if self.app.send(AppCommand::ResumeSeat { pane, ack }).is_err() {
            return error(APP_GONE.to_string());
        }
        match rx.await {
            Ok(Ok(())) => {
                self.suspended().remove(&pane);
                self.emit(FleetEvent::SeatResumed { pane, by: from });
                OpResult::Recorded { record_id: pane.to_string() }
            }
            Ok(Err(why)) => error(why),
            Err(_) => error(APP_DROPPED.to_string()),
        }
    }

    /// `fleet seat move`: orch's or the operator's (D-508). The seat keeps its claims.
    /// Nothing is typed into the new session, so it acts only on the next message (D-110).
    async fn move_seat(
        &self,
        from: PaneId,
        pane: PaneId,
        to: SeatPick,
        reason: String,
    ) -> OpResult {
        let error = |message: String| OpResult::Error { message };
        if let Err(why) = seat_changer(from, pane, "moves") {
            return error(why);
        }
        let reason = reason.trim().to_string();
        if reason.is_empty() {
            return error(format!("a move needs --reason \"<why {pane} goes on as {to}>\""));
        }
        if self.suspended().contains(&pane) {
            let slot = pane.to_string().replace("worker-", "");
            return error(format!("{pane} is suspended — `fleet seat resume {slot}` first"));
        }
        let handover = Box::new(Handover {
            pane,
            by: from,
            reason: reason.clone(),
            tasks: self.tasks.as_ref().map(|side| side.held(pane)).unwrap_or_default(),
            messages: self.said(pane),
            tree: String::new(),
            session: Vec::new(),
        });
        let (ack, rx) = oneshot::channel();
        let command = AppCommand::MoveSeat { pane, to: to.clone(), handover, ack };
        if self.app.send(command).is_err() {
            return error(APP_GONE.to_string());
        }
        let was = match rx.await {
            Ok(Ok(was)) => was,
            Ok(Err(why)) => return error(why),
            Err(_) => return error(APP_DROPPED.to_string()),
        };
        if from == PaneId::Orch {
            let item = moved_item(pane, &was, &to, &reason);
            let _ = self.app.send(AppCommand::RaiseNeedsYou { item });
        }
        self.emit(FleetEvent::SeatMoved { pane, by: from, reason, from: was, to });
        OpResult::Recorded { record_id: pane.to_string() }
    }

    /// `fleet merge` (D-512): anyone's finished work reaches the fleet without waiting for
    /// orch, which hears of each merge a worker makes.
    async fn merge(&self, from: PaneId, task: u64) -> OpResult {
        let error = |message: String| OpResult::Error { message };
        let Some(record) = self.tasks.as_ref().and_then(|side| side.record(task)) else {
            return error(format!("there is no task {task} on the board"));
        };
        let pane = match (from, &record.owner) {
            (PaneId::Worker(_), _) => from,
            (_, Some(owner)) if matches!(owner.pane, PaneId::Worker(_)) => owner.pane,
            _ => return error(format!("no worker has taken {task} up, so it has no branch")),
        };
        let what = record.block.outcome.trim();
        let (ack, rx) = oneshot::channel();
        let message = format!("task {task}: {what}\n\n{pane}, merged by {from}");
        if self.app.send(AppCommand::Merge { pane, message, ack }).is_err() {
            return error(APP_GONE.to_string());
        }
        let commit = match rx.await {
            Ok(Ok(commit)) => commit,
            Ok(Err(why)) => return error(why),
            Err(_) => return error(APP_DROPPED.to_string()),
        };
        let text = format!("merged {pane} as {commit}");
        let tags = vec!["integrated".to_string()];
        self.task(from, TaskAction::Comment { task, text, tags });
        if from != PaneId::Orch {
            self.tell_orch(from, format!("[board] merged {task} {what} as {commit}")).await;
        }
        OpResult::Recorded { record_id: commit }
    }

    pub(crate) fn known_task(&self, task: u64) -> Result<(), String> {
        match self.tasks.as_ref().and_then(|side| side.record(task)) {
            Some(_) => Ok(()),
            None => Err(format!("there is no task {task} on the board")),
        }
    }

    /// Every message `pane` sent or was sent in this run, oldest first.
    fn said(&self, pane: PaneId) -> Vec<Said> {
        let log = self.store.events_since(0).unwrap_or_default();
        log.into_iter()
            .filter_map(|(_, event)| match event {
                FleetEvent::Message { from, to, body, accepted: true, .. }
                    if from == pane || to == pane =>
                {
                    Some(Said { from, to, body })
                }
                _ => None,
            })
            .collect()
    }

    /// Asked by `fleet send` after a message went out (D-508), never by the message path.
    async fn seat_limit(&self, pane: PaneId) -> OpResult {
        let (ack, rx) = oneshot::channel();
        let sent = self.app.send(AppCommand::AtLimit { pane, ack }).is_ok();
        OpResult::SeatLimit { at_limit: sent && rx.await.unwrap_or(false) }
    }

    fn suspended(&self) -> std::sync::MutexGuard<'_, HashSet<PaneId>> {
        self.state.suspended.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `fleet handoff --built "…" --evidence "…"` — `orch` declaring the whole
    /// goal met (WP-13).
    ///
    /// **Read the signature, as with [`Hub::task`] and [`Hub::record`]: not
    /// `async`, never touches `self.app`.** That is the whole of what makes this
    /// a report rather than an event the fleet reacts to. Nothing here reaches a
    /// terminal, and **nothing on the message path reads a handoff back** — no
    /// delivery, no send, no verb behaves differently once one is in the log.
    ///
    /// A failed append fails the op, for the reason a task post's does: the log
    /// *is* the deliverable here, so telling `orch` its handoff landed when
    /// nothing was written would be a record of a moment that does not exist.
    fn handoff(
        &self,
        from: PaneId,
        built: String,
        evidence: Vec<String>,
        open: Vec<String>,
        goal: Option<u64>,
    ) -> OpResult {
        let handoff = match Handoff::new(&built, &evidence, &open) {
            Ok(handoff) => handoff,
            Err(message) => return OpResult::Error { message },
        };
        // Settled before anything is written, so a handoff naming a goal that
        // cannot be closed records nothing.
        let closing = match goal.map(|goal| self.closing(goal, &handoff)).transpose() {
            Ok(closing) => closing,
            Err(message) => return OpResult::Error { message },
        };
        let record_id = ids::new_id("handoff");
        match self.store.append_event(&handoff.into_event(&record_id, from)) {
            Ok(_) => {
                if let (Some((goal, entry)), Some(side)) = (closing, &self.tasks) {
                    if let Err(message) = side.append(goal, from, entry) {
                        return OpResult::Error { message };
                    }
                }
                OpResult::Recorded { record_id }
            }
            Err(e) => OpResult::Error {
                message: format!(
                    "the log could not be written to, and the log is the only place a \
                     handoff exists — nothing was recorded: {e}"
                ),
            },
        }
    }

    /// The chain entry a handoff puts on the goal it closes, listing that
    /// goal's tasks still open.
    fn closing(&self, goal: u64, handoff: &Handoff) -> Result<(u64, ChainEntry), String> {
        let side = self.tasks.as_ref().ok_or_else(|| NO_TASK_STORE.to_string())?;
        let board = side.board()?;
        if find(&board, goal)?.block.kind != Kind::Goal {
            return Err(format!(
                "#{goal} is a task, and --goal names the goal this handoff closes — `fleet \
                 task list` shows the goals"
            ));
        }
        let open_tasks = board
            .iter()
            .filter(|r| r.block.parent == Some(goal))
            .filter(|r| matches!(r.status, TaskStatus::Planned | TaskStatus::InProgress))
            .map(|r| r.number)
            .collect();
        let entry = ChainEntry::Handoff {
            built: handoff.built.clone(),
            evidence: handoff.evidence.clone(),
            open: handoff.open.clone(),
            open_tasks,
        };
        Ok((goal, entry))
    }

    /// `fleet task …` — goals and tasks in the target's task store (D-100).
    ///
    /// Not `async`: task operations wait on the app for nothing. The one thing
    /// they tell it is a needs-you change, after the append (D-330). A failed
    /// append fails the op, because the store is the deliverable.
    /// A board change, then one line to orch when a worker made it (D-501). Workers
    /// are told nothing: they read the board. The line is no reply target, or it
    /// would redirect orch's next `fleet reply` away from whoever asked it something.
    async fn task_and_tell(&self, from: PaneId, action: TaskAction) -> OpResult {
        let told = matches!(from, PaneId::Worker(_)).then(|| action.clone());
        let result = self.task(from, action);
        let (Some(action), OpResult::Recorded { record_id }) = (told, &result) else {
            return result;
        };
        let record = record_id.parse().ok().and_then(|n| self.tasks.as_ref()?.record(n));
        if let Some(text) = record.and_then(|record| board_update(&action, &record)) {
            self.tell_orch(from, text).await;
        }
        result
    }

    /// One line to orch that nobody typed: a worker's board change (D-501), or a plan limit
    /// (D-513). Logged like a message, never a reply target. Answers whether it arrived.
    pub async fn tell_orch(&self, from: PaneId, text: String) -> bool {
        let msg = Message::direct(from, PaneId::Orch, text);
        let outcome = self.ask_app(PaneId::Orch, msg.framed()).await;
        let accepted = outcome.accepted;
        self.emit(msg.into_event(accepted, outcome.detail));
        accepted
    }

    fn task(&self, from: PaneId, action: TaskAction) -> OpResult {
        let Some(side) = &self.tasks else {
            return OpResult::Error { message: NO_TASK_STORE.to_string() };
        };
        let notice = side.notice(from, &action);
        match side.serve(from, action) {
            Ok(result) => {
                if let Some(command) = notice {
                    let _ = self.app.send(command);
                }
                result
            }
            Err(message) => OpResult::Error { message },
        }
    }

    /// `fleet cmd <pane|self> "<slash command>" --why "<reason>"` (D-045).
    ///
    /// The parallel arm to [`Hub::send`], and deliberately not a branch inside
    /// it. Three things differ, and each is a thing a message must never do:
    ///
    ///  - **It may target the sender.** `fleet cmd self "/compact …"` is the
    ///    ordinary use. The self-send guard in `send` above is untouched — a pane
    ///    messaging itself is still nonsense, a pane compacting itself is not.
    ///  - **It is refused at accept time against a constant.** `Command::new`
    ///    checks the allowlist and the `why` and answers with a sentence for the
    ///    sender's stderr. That refusal happens *before* anything enters the
    ///    delivery path, which is the class of refusal D-034 keeps. After it,
    ///    nothing delays, drops or alters the command.
    ///  - **It is delivered unframed.** No `[fleet · …]`, because the `/` has to
    ///    be the first character in the input box.
    ///
    /// A refused command is an error to its sender and **not** a log entry, for
    /// the same reason a refused self-send is not: nothing happened to a pane.
    /// A command that was accepted and then failed at the pty *is* logged, with
    /// `accepted: false` — that one is a fact about a terminal.
    async fn cmd(&self, from: PaneId, to: PaneId, command: String, why: String) -> OpResult {
        // Refused at accept time, next to the allowlist check and for the same
        // reason: nothing enters the delivery path. There is no terminal to put
        // a `/` in column 0 of, and the alternative — letting it through to be
        // refused by the registry as "operator is not running" — would describe
        // the human as a crashed pane.
        if !to.has_pty() {
            return OpResult::Error {
                message: format!("{to} has no terminal — there is nothing to run a command in"),
            };
        }
        let cmd = match Command::new(from, to, command, why) {
            Ok(cmd) => cmd,
            Err(message) => return OpResult::Error { message },
        };

        let outcome = self.ask_app_command(to, cmd.keystrokes().to_string()).await;
        let msg_id = cmd.id.clone();
        let mut accepted = outcome.accepted;
        let mut detail = outcome.detail.clone();
        let keep = cmd.carry_forward().map(Command::carry_forward_text);
        // Log after the write, like every other outcome (Tier 1.6). A command is
        // never a reply target: `fleet reply` answers whoever *said* something,
        // and nobody said anything here.
        self.emit(cmd.into_event(accepted, detail.clone()));
        // D-152: what to keep follows one bare `/compact` as an ordinary message
        // from the sender, so a harness whose `/compact` takes no argument still
        // compacts, and every harness reads what to keep after it.
        if let (true, Some(text)) = (accepted, keep) {
            let msg = Message::direct(from, to, text);
            let second = self.ask_app(to, msg.framed()).await;
            if !second.accepted {
                accepted = false;
                detail = Some(format!(
                    "compacted, but what to keep was not delivered: {}",
                    second.detail.as_deref().unwrap_or("rejected")
                ));
            }
            // Part of the command, so not a reply target (see `log_message`).
            self.emit(msg.into_event(second.accepted, second.detail.clone()));
        }
        OpResult::Delivered { msg_id, accepted, detail }
    }

    /// `fleet send <pane> "<text>"`.
    async fn send(&self, from: PaneId, to: PaneId, text: String) -> OpResult {
        if from == to {
            return OpResult::Error { message: format!("{from} cannot message itself") };
        }
        self.deliver(Message::direct(from, to, text)).await
    }

    /// `fleet broadcast "<text>"` — one gesture, N−1 legs sharing a `group` id.
    ///
    /// Targets come from the **app's** roster, not from config: a fan-out should
    /// reach the panes that exist, not the panes someone once declared.
    async fn broadcast(&self, from: PaneId, text: String) -> OpResult {
        let targets: Vec<PaneId> = match self.app_roster().await {
            Ok(panes) => {
                let suspended = self.suspended().clone();
                panes
                    .into_iter()
                    .map(|e| e.pane)
                    .filter(|p| *p != from && !suspended.contains(p))
                    .collect()
            }
            Err(e) => return e,
        };
        if targets.is_empty() {
            return OpResult::Error { message: "there is nobody else in the fleet".to_string() };
        }

        let group = ids::new_id("grp");
        let mut failures: Vec<String> = Vec::new();
        for to in targets {
            let msg = Message::in_group(from, to, text.clone(), group.clone());
            let outcome = self.ask_app(to, msg.framed()).await;
            if !outcome.accepted {
                failures.push(format!("{to}: {}", outcome.detail.as_deref().unwrap_or("rejected")));
            }
            self.log_message(msg, &outcome);
        }
        // Accepted means *every* leg landed. Anything weaker exits the `fleet`
        // CLI zero, and the brief has taught the model that zero means the bytes
        // reached a terminal — so a partial fan-out would read as a full one and
        // the panes that missed it would never be followed up.
        OpResult::Delivered {
            msg_id: group,
            accepted: failures.is_empty(),
            detail: (!failures.is_empty()).then(|| failures.join("; ")),
        }
    }

    /// `fleet reply "<text>"` — to whoever last got through to this pane.
    async fn reply(&self, from: PaneId, text: String) -> OpResult {
        let last = self.last_inbound().get(&from).copied();
        let Some(to) = last else {
            return OpResult::Error {
                message: format!(
                    "nobody has messaged {from} yet — there is nothing to reply to; \
                     name a pane with `fleet send <pane> \"…\"`"
                ),
            };
        };
        self.deliver(Message::direct(from, to, text)).await
    }

    /// `fleet roster` — asks the app, because only the pty registry knows which
    /// panes are actually running right now, then puts the human at the top of
    /// the answer (WP-07).
    ///
    /// **The operator joins here and nowhere else.** This is the *listing* — who
    /// a pane can address — and it is a strictly different question from
    /// [`Hub::app_roster`]'s, which is *which terminals exist*. Only the second
    /// one may reach [`Hub::broadcast`]: a fan-out leg for the operator would
    /// be asked of a pty that does not exist, come back refused, and make every
    /// `fleet broadcast` in the fleet report a partial failure. The human is
    /// addressed by name, not swept up in a fan-out — which is also the only
    /// reading consistent with "the inbox is a surface, not a system."
    async fn roster(&self) -> OpResult {
        match self.app_roster().await {
            Ok(panes) => OpResult::Roster {
                panes: std::iter::once(PaneEntry::new(PaneId::Operator, PaneState::Present))
                    .chain(panes)
                    .collect(),
            },
            Err(e) => e,
        }
    }

    /// The one place the fleet's membership is read from. There is deliberately no
    /// second answer derived from config: a pane the app is running must be
    /// reachable even if config disagrees, and a config entry the app never
    /// spawned must not look reachable.
    async fn app_roster(&self) -> Result<Vec<PaneEntry>, OpResult> {
        let (ack, rx) = oneshot::channel();
        if self.app.send(AppCommand::Roster { ack }).is_err() {
            return Err(OpResult::Error { message: APP_GONE.to_string() });
        }
        match rx.await {
            Ok(panes) => Ok(panes),
            Err(_) => Err(OpResult::Error { message: APP_DROPPED.to_string() }),
        }
    }

    /// Ask the app to type one message into its target, then log what actually
    /// happened.
    ///
    /// **One addressee never gets that far, and it is the whole of WP-07's
    /// diff to the message path.** The operator has no terminal, so there is
    /// nothing to ask the app and no `accepted` to report; the message is
    /// recorded and that is the outcome. Everything below this branch — the
    /// framing, the ack, the ordering, the reply target, the log entry — is
    /// byte-for-byte what it was for pane↔pane traffic, and
    /// `crates/fleetor-server/tests/pane_messaging.rs` pins that a pane→pane
    /// send is unchanged in the presence of the new name.
    async fn deliver(&self, msg: Message) -> OpResult {
        if !msg.to.has_pty() {
            return self.record(msg);
        }
        if self.suspended().contains(&msg.to) {
            let (to, slot) = (msg.to, msg.to.to_string().replace("worker-", ""));
            return OpResult::Error {
                message: format!("{to} is suspended — `fleet seat resume {slot}` first"),
            };
        }
        let outcome = self.ask_app(msg.to, msg.framed()).await;
        let msg_id = msg.id.clone();
        let accepted = outcome.accepted;
        let detail = outcome.detail.clone();
        self.log_message(msg, &outcome);
        OpResult::Delivered { msg_id, accepted, detail }
    }

    /// A message to the human: append it, and answer `recorded` (WP-07).
    ///
    /// Not `async`, and it never touches `self.app` — the same signature-level
    /// tell [`Hub::task`] carries, for the same reason. Nothing here reaches a
    /// terminal.
    ///
    /// Two things it deliberately does keep from the pane path:
    ///
    ///  - **It sets the reply target.** `last_inbound_from[operator]` is what
    ///    the composer's *Reply* option resolves to, so a worker's question
    ///    makes the human's next message go back to that worker without them
    ///    having to notice which one asked.
    ///  - **It refuses a self-send identically.** That guard is in
    ///    [`Hub::send`] and needs no operator case: `from == to` is `from ==
    ///    to` whoever they are.
    ///
    /// And one it does not: **a failed append fails the op.** For a pane
    /// message the store records something that already happened at a pty, so
    /// a logging failure is printed and the send still succeeds. Here the log
    /// *is* the delivery — the inbox is a view of it — so an append that
    /// failed means the human will never see the message, and telling the
    /// sender it landed would be the lie L3 is about. Same asymmetry, same
    /// reason, as a task post.
    fn record(&self, msg: Message) -> OpResult {
        let record_id = msg.id.clone();
        let (from, to) = (msg.from, msg.to);
        match self.store.append_event(&msg.into_recorded_event()) {
            Ok(_) => {
                self.last_inbound().insert(to, from);
                OpResult::Recorded { record_id }
            }
            Err(e) => OpResult::Error {
                message: format!(
                    "the log could not be written to, and the log is the only place \
                     a message to {to} exists — nothing was recorded: {e}"
                ),
            },
        }
    }

    fn log_message(&self, msg: Message, outcome: &DeliveryResult) {
        // A broadcast leg must not become the recipient's reply target. It was
        // not addressed to them — the brief tells them not to answer it — and
        // letting it overwrite `last_inbound_from` silently redirects their next
        // `fleet reply`, which the brief calls their usual move, to a pane that
        // never spoke to them. That is the one failure where a message arrives
        // somewhere it was never meant to go.
        if outcome.accepted && !msg.is_broadcast() {
            self.last_inbound().insert(msg.to, msg.from);
        }
        self.emit(msg.into_event(outcome.accepted, outcome.detail.clone()));
    }

    /// One `Deliver` round-trip. Every failure mode answers with a sentence the
    /// `fleet` CLI can print to stderr for the model to read and act on.
    async fn ask_app(&self, to: PaneId, text: String) -> DeliveryResult {
        let (ack, rx) = oneshot::channel();
        if self.app.send(AppCommand::Deliver { to, text, ack }).is_err() {
            return DeliveryResult::rejected(APP_GONE);
        }
        // No deadline. The round trip is a HashMap lookup and a pty write; a
        // ceiling here could only ever turn a slow delivery into a *reported
        // failure for a message that still arrives* — the command is already in
        // the channel when a timer would fire, so the timeout cannot cancel it.
        // Duplicate sends and a log that lies are worse than waiting (D-034).
        match rx.await {
            Ok(result) => result,
            Err(_) => DeliveryResult::rejected(APP_DROPPED),
        }
    }

    /// [`Hub::ask_app`]'s sibling for commands.
    ///
    /// Six duplicated lines rather than a shared helper taking a closure,
    /// on purpose: the whole argument of D-045 is that the command path is
    /// *parallel* to the message path rather than a mode of it, and the message
    /// path's diff for this package has to be empty. A shared helper would put
    /// the two back in one piece of code that has to reason about which it is
    /// serving — which is the drift this package exists to avoid.
    async fn ask_app_command(&self, to: PaneId, command: String) -> DeliveryResult {
        let (ack, rx) = oneshot::channel();
        if self.app.send(AppCommand::Command { to, command, ack }).is_err() {
            return DeliveryResult::rejected(APP_GONE);
        }
        // No deadline, for the same reason `ask_app` has none (D-034).
        match rx.await {
            Ok(result) => result,
            Err(_) => DeliveryResult::rejected(APP_DROPPED),
        }
    }

    fn last_inbound(&self) -> std::sync::MutexGuard<'_, HashMap<PaneId, PaneId>> {
        self.state.last_inbound_from.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Append to the log. A store failure is reported to stderr and nowhere else:
    /// the message itself has already been delivered or refused, and failing the
    /// caller's send over a logging problem would make it resend something that
    /// already arrived.
    fn emit(&self, event: FleetEvent) {
        if let Err(e) = self.store.append_event(&event) {
            eprintln!("hub: could not append {}: {e}", event.kind());
        }
    }
}

impl TaskSide {
    /// The needs-you change `action` makes once written (D-330): a release whose
    /// kill criterion tripped raises `kill:<task>`; taking that task up again
    /// withdraws it.
    fn notice(&self, from: PaneId, action: &TaskAction) -> Option<AppCommand> {
        let task = match action {
            TaskAction::Release { task, why, killed: true, .. } => {
                return Some(AppCommand::RaiseNeedsYou { item: kill_item(from, *task, why) });
            }
            TaskAction::Take { task, .. } => *task,
            TaskAction::Update { task, status: TaskStatus::InProgress, .. } => *task,
            _ => return None,
        };
        let board = self.board().ok()?;
        let killed =
            find(&board, task).ok()?.chain.iter().rev().find_map(|line| match &line.entry {
                ChainEntry::Released { killed, .. } => Some(*killed),
                ChainEntry::TakenUp { .. } => Some(false),
                _ => None,
            })?;
        killed.then(|| AppCommand::WithdrawNeedsYou { key: format!("kill:{task}") })
    }

    fn serve(&self, from: PaneId, action: TaskAction) -> Result<OpResult, String> {
        match action {
            TaskAction::Post {
                goal,
                outcome,
                technical,
                vision,
                instructions,
                parent,
                converges_on,
                kill,
            } => {
                let block = TaskBlock::new(
                    if goal { Kind::Goal } else { Kind::Task },
                    &outcome,
                    &technical,
                    &vision,
                    instructions.as_deref(),
                    parent,
                    converges_on,
                    kill.as_deref(),
                )?;
                let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
                let board = self.board()?;
                if let Some(parent) = block.parent {
                    a_goal(&board, parent)?;
                }
                let number = board.iter().map(|record| record.number).max().unwrap_or(0) + 1;
                self.append(number, from, ChainEntry::Opened { block })
            }
            TaskAction::Update { task, status, note } => {
                let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
                let board = self.board()?;
                find(&board, task)?.may_set(from, status)?;
                self.append(task, from, ChainEntry::status(status, note.as_deref()))
            }
            TaskAction::Take { task, files, approach, out } => {
                let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
                find(&self.board()?, task)?.may_set(from, TaskStatus::InProgress)?;
                let entry = ChainEntry::take(&files, approach.as_deref(), out.as_deref());
                self.append(task, from, entry)
            }
            TaskAction::Comment { task, text, tags } => {
                let entry = ChainEntry::comment(&text, &tags)?;
                find(&self.board()?, task)?;
                self.append(task, from, entry)
            }
            TaskAction::Edit { task, outcome, technical, vision, parent } => {
                let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
                let board = self.board()?;
                let record = find(&board, task)?;
                let mut entries = Vec::new();
                let text = outcome.is_some() || !technical.is_empty() || !vision.is_empty();
                if text || parent.is_none() {
                    entries = record.edits(from, outcome.as_deref(), &technical, &vision)?;
                }
                if let Some(goal) = parent {
                    let entry = record.attach(from, goal)?;
                    a_goal(&board, goal)?;
                    entries.push(entry);
                }
                let mut result = Err(String::new());
                for entry in entries {
                    result = Ok(self.append(task, from, entry)?);
                }
                result
            }
            TaskAction::Release { task, why, done, left, place, here, killed } => {
                let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
                let board = self.board()?;
                let record = find(&board, task)?;
                let on_behalf_of = record.release_for(from, &self.ctx.lineage)?;
                let place = place
                    .or(here.filter(|_| record.owned_by(from, &self.ctx.lineage)))
                    .or_else(|| record.receipt_place());
                let Some(place) = place else {
                    return Err(format!(
                        "where #{task}'s work sits could not be worked out — you are not its \
                         owner standing in its checkout, and it has no receipt. Add --where \"<branch> @ <commit>\" \
                         (`fleet task show {task}` and `git branch -a` help find it)"
                    ));
                };
                let entry = ChainEntry::release(&why, &done, &left, &place, on_behalf_of, killed)?;
                self.append(task, from, entry)
            }
            TaskAction::Flag { task, reason } => {
                let entry = ChainEntry::flag(&reason)?;
                find(&self.board()?, task)?;
                self.append(task, from, entry)
            }
            TaskAction::Remove { task, reason } => {
                let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
                let entry = find(&self.board()?, task)?.remove(from, &reason)?;
                self.append(task, from, entry)
            }
            TaskAction::Restore { task, reason } => {
                let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
                let entry = find(&self.board()?, task)?.restore(from, reason.as_deref())?;
                self.append(task, from, entry)
            }
            TaskAction::Receipt {
                task,
                check,
                status,
                branch,
                commit,
                uncommitted,
                accepted,
                tail,
            } => {
                if find(&self.board()?, task)?.block.kind == Kind::Goal {
                    return Err(format!(
                        "#{task} is a goal, and a receipt belongs on the task that was checked"
                    ));
                }
                let entry = ChainEntry::Receipt {
                    check,
                    status,
                    branch,
                    commit,
                    uncommitted,
                    accepted,
                    tail,
                };
                self.append(task, from, entry)
            }
            TaskAction::Show { task } => {
                let board = self.board()?;
                Ok(self.reply(vec![find(&board, task)?.clone()]))
            }
            TaskAction::List => Ok(self.reply(self.board()?)),
        }
    }

    fn record(&self, number: u64) -> Option<TaskRecord> {
        find(&self.board().ok()?, number).ok().cloned()
    }

    fn reply(&self, tasks: Vec<TaskRecord>) -> OpResult {
        OpResult::Board { tasks, lineage: Some(self.ctx.lineage.clone()) }
    }

    /// Hand back every open task `pane` holds, as a release by `from` (D-335).
    /// A release that cannot be written is left for orch to see on the board.
    fn release_claims(&self, from: PaneId, pane: PaneId, why: &str, place: &str) {
        let _writing = self.write.lock().unwrap_or_else(|e| e.into_inner());
        for record in self.held(pane) {
            let done = "see the chain and the branch at --where";
            let left = "the task's outcome, from where the branch stops";
            let place = record.receipt_place().unwrap_or_else(|| place.to_string());
            let entry = ChainEntry::release(why, done, left, &place, Some(pane), false);
            if let Ok(entry) = entry {
                let _ = self.append(record.number, from, entry);
            }
        }
    }

    /// The open tasks `pane` holds.
    fn held(&self, pane: PaneId) -> Vec<TaskRecord> {
        let mut board = self.board().unwrap_or_default();
        board.retain(|r| {
            r.block.kind != Kind::Goal
                && matches!(r.status, TaskStatus::Planned | TaskStatus::InProgress)
                && r.owned_by(pane, &self.ctx.lineage)
        });
        board
    }

    fn board(&self) -> Result<Vec<TaskRecord>, String> {
        let log = self
            .store
            .events_since(0)
            .map_err(|e| format!("the task store could not be read: {e}"))?;
        Ok(task::board(log.iter().map(|(_, event)| event)))
    }

    fn append(&self, number: u64, from: PaneId, entry: ChainEntry) -> Result<OpResult, String> {
        let event = entry.into_event(number, from, &self.ctx.run, &self.ctx.lineage);
        self.store
            .append_event(&event)
            .map(|_| OpResult::Recorded { record_id: number.to_string() })
            .map_err(|e| {
                format!("the task store could not be written to, so nothing was recorded: {e}")
            })
    }
}

/// What orch is told when a worker changes the board. Comments change neither
/// status nor owner, and `fleet done` sends its own line.
fn board_update(action: &TaskAction, record: &TaskRecord) -> Option<String> {
    let task = format!("{} {}", record.number, record.block.outcome.trim());
    let with = |what: String, why: Option<&str>| match why.map(str::trim) {
        Some(why) if !why.is_empty() => format!("{what} — {why}"),
        _ => what,
    };
    let text = match action {
        TaskAction::Take { files, approach, out, .. } => {
            let mut text = format!("claimed {task}");
            if let Some(approach) = approach {
                text.push_str(&format!("\napproach: {}", approach.trim()));
            }
            if !files.is_empty() {
                text.push_str(&format!("\nfiles: {}", files.join(", ")));
            }
            if let Some(out) = out {
                text.push_str(&format!(" · not touching: {}", out.trim()));
            }
            text
        }
        TaskAction::Post { .. } => match record.block.parent {
            Some(goal) => format!("posted {task} (under {goal})"),
            None => format!("posted {task}"),
        },
        TaskAction::Update { status: TaskStatus::InProgress, note, .. } => {
            with(format!("claimed {task}"), note.as_deref())
        }
        TaskAction::Update { status, note, .. } => {
            with(format!("marked {status}: {task}"), note.as_deref())
        }
        TaskAction::Edit { .. } => format!("edited {task}"),
        TaskAction::Flag { reason, .. } => {
            with(format!("flagged as not worth doing: {task}"), Some(reason))
        }
        TaskAction::Remove { reason, .. } => with(format!("removed {task}"), Some(reason)),
        TaskAction::Restore { reason, .. } => with(format!("restored {task}"), reason.as_deref()),
        TaskAction::Release { why, left, killed, .. } => {
            let kill = if *killed { " (its kill criterion tripped)" } else { "" };
            format!("released {task}{kill} — {} · left: {}", why.trim(), left.trim())
        }
        TaskAction::Comment { .. }
        | TaskAction::Receipt { .. }
        | TaskAction::Show { .. }
        | TaskAction::List => return None,
    };
    Some(format!("[board] {text}"))
}

fn kill_item(from: PaneId, task: u64, why: &str) -> Item {
    let why = why.trim();
    Item {
        key: format!("kill:{task}"),
        kind: needs_you::Kind::Trigger,
        seat: Some(from),
        text: format!("{from} dropped task {task}: its kill criterion tripped — {why}"),
        ask: None,
        choices: vec![
            Choice {
                id: "replan".into(),
                label: "Ask orch to re-plan".into(),
                draft: Some(format!(
                    "Task {task} hit its kill criterion ({why}). How do we re-plan it?"
                )),
            },
            Choice { id: "ok".into(), label: "Got it".into(), draft: None },
        ],
        link: Some(Link::Task { number: task }),
        raised_ms: 0,
    }
}

/// Who may suspend or resume `pane`: orch or the operator, and only a worker seat.
fn seat_changer(from: PaneId, pane: PaneId, verb: &str) -> Result<(), String> {
    if !matches!(from, PaneId::Orch | PaneId::Operator) {
        return Err(format!(
            "only orch or the operator {verb} a seat, and you are {from} — tell orch: `fleet \
             send orch \"<why>\"`"
        ));
    }
    if !matches!(pane, PaneId::Worker(_)) {
        return Err(format!("{pane} is not a worker seat; name one like `3`"));
    }
    Ok(())
}

/// One item for the whole batch, keyed by its first worker.
fn seat_item(added: &[AddedSeat], asked_by: Option<PaneId>, reason: &str) -> Item {
    let names: Vec<String> = added
        .iter()
        .map(|s| {
            let model = s.model.as_deref().map(|m| format!(" · {m}")).unwrap_or_default();
            format!("{} ({}{model})", s.pane, s.harness)
        })
        .collect();
    let names = match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    };
    let asked = asked_by.map(|p| format!(", asked by {p}")).unwrap_or_default();
    let first = added[0].pane;
    Item {
        key: format!("seat:{first}"),
        kind: needs_you::Kind::Trigger,
        seat: Some(first),
        text: format!("orch added {names}{asked}: {reason}"),
        ask: None,
        choices: Vec::new(),
        link: Some(Link::Terminal { seat: first }),
        raised_ms: 0,
    }
}

fn moved_item(pane: PaneId, was: &SeatPick, to: &SeatPick, reason: &str) -> Item {
    let name = |run: &SeatPick| match &run.model {
        Some(model) => format!("{} · {model}", run.harness),
        None => run.harness.clone(),
    };
    Item {
        key: format!("moved:{pane}"),
        kind: needs_you::Kind::Trigger,
        seat: Some(pane),
        text: format!("orch moved {pane} from {} to {}: {reason}", name(was), name(to)),
        ask: None,
        choices: Vec::new(),
        link: Some(Link::Handover { seat: pane }),
        raised_ms: 0,
    }
}

/// `--parent` names a goal that exists.
fn a_goal(board: &[TaskRecord], number: u64) -> Result<(), String> {
    if find(board, number)?.block.kind != Kind::Goal {
        return Err(format!(
            "#{number} is a task, and --parent names the goal a task serves — `fleet task list` \
             shows the goals"
        ));
    }
    Ok(())
}

fn find(board: &[TaskRecord], number: u64) -> Result<&TaskRecord, String> {
    board
        .iter()
        .find(|record| record.number == number)
        .ok_or_else(|| format!("there is no #{number} — `fleet task list` shows the numbers"))
}
