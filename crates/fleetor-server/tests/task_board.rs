//! Goals and tasks over a real socket, against a dummy task store (D-100).
//!
//! Two pins: a task operation types into nobody but orch, and only when a worker
//! changed the board (D-501; a needs-you change is a note, D-330), and a `fleet
//! send` is byte-identical whether the task store is empty or full.

use fleetor_core::event::FleetEvent;
use fleetor_core::pane::{PaneEntry, PaneId, PaneState};
use fleetor_core::task::{ChainEntry, Field, Kind, TaskRecord, TaskStatus};
use fleetor_core::wire::{Hello, Op, OpResult, SeatAction, TaskAction};
use fleetor_core::Store;
use fleetor_db::SqliteStore;
use fleetor_ipc::{Client, Transport, UnixTransport};
use fleetor_server::{AppCommand, BroadcastStore, DeliveryResult, Hub, TaskContext};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

const SLOTS: [fleetor_core::pane::Slot; 3] = [1, 2, 3];

type Writes = Arc<Mutex<Vec<(PaneId, String)>>>;
/// How many `AppCommand`s of any kind the app was asked to serve. The board must
/// not move this number.
type Asks = Arc<AtomicUsize>;
/// Needs-you changes, raised key or `-key` for a withdrawal, in order.
type Notes = Arc<Mutex<Vec<String>>>;

fn spawn_app(roster: Vec<PaneEntry>) -> (mpsc::UnboundedSender<AppCommand>, Writes, Asks, Notes) {
    let (tx, mut rx) = mpsc::unbounded_channel::<AppCommand>();
    let writes: Writes = Arc::new(Mutex::new(Vec::new()));
    let asks: Asks = Arc::new(AtomicUsize::new(0));
    let notes: Notes = Arc::new(Mutex::new(Vec::new()));
    let (sink, counter, noted) = (writes.clone(), asks.clone(), notes.clone());
    tokio::spawn(async move {
        let states: HashMap<PaneId, PaneState> = roster.iter().map(|e| (e.pane, e.state)).collect();
        while let Some(cmd) = rx.recv().await {
            match &cmd {
                AppCommand::RaiseNeedsYou { item } => {
                    noted.lock().unwrap().push(item.key.clone());
                    continue;
                }
                AppCommand::WithdrawNeedsYou { key } => {
                    noted.lock().unwrap().push(format!("-{key}"));
                    continue;
                }
                _ => {}
            }
            counter.fetch_add(1, Ordering::Relaxed);
            let accept = |to: &PaneId, bytes: String| match states.get(to) {
                Some(state) if state.accepts_input() => {
                    sink.lock().unwrap().push((*to, bytes));
                    DeliveryResult::accepted()
                }
                Some(_) => DeliveryResult::rejected(format!("pane {to} is dead")),
                None => DeliveryResult::rejected(format!("no pane {to} is running")),
            };
            match cmd {
                AppCommand::Deliver { to, text, ack } => {
                    let _ = ack.send(accept(&to, text));
                }
                AppCommand::Command { to, command, ack } => {
                    let _ = ack.send(accept(&to, command));
                }
                AppCommand::Roster { ack } => {
                    let _ = ack.send(roster.clone());
                }
                AppCommand::SuspendSeat { pane, ack } => {
                    let _ = ack.send(Ok(format!("fleet/x/{pane} @ c0ffee1")));
                }
                AppCommand::ResumeSeat { ack, .. } => {
                    let _ = ack.send(Ok(()));
                }
                AppCommand::MoveSeat { to, handover, ack, .. } => {
                    let _ = ack.send(match to.harness.as_str() {
                        "cursor" => Err("cursor is not a harness logged in here".into()),
                        _ => Ok("codex/gpt-5".parse().unwrap()),
                    });
                    noted.lock().unwrap().push(handover.render());
                }
                AppCommand::Merge { pane, message, ack } => {
                    noted.lock().unwrap().push(format!("merge {pane}: {message}"));
                    let _ = ack.send(match pane {
                        PaneId::Worker(3) => Err("fleet/x/worker-3 conflicts in a.rs".into()),
                        _ => Ok("c0ffee1".into()),
                    });
                }
                AppCommand::AtLimit { pane, ack } => {
                    let _ = ack.send(pane == PaneId::Worker(2));
                }
                _ => {}
            }
        }
    });
    (tx, writes, asks, notes)
}

struct Fleet {
    transport: Arc<UnixTransport>,
    hub: Arc<Hub>,
    /// The run log.
    store: Arc<SqliteStore>,
    /// The dummy `tasks.db`, wrapped the way the app will wrap it.
    tasks: Arc<BroadcastStore>,
    writes: Writes,
    asks: Asks,
    notes: Notes,
}

fn tempdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fleetor-task-{}-{}",
        std::process::id(),
        fleetor_core::ids::new_id("t")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A hub for `run` in `lineage` over the `tasks.db` in `dir`.
async fn start_hub_at(dir: &std::path::Path, run: &str, lineage: &str) -> Fleet {
    let roster: Vec<PaneEntry> =
        PaneId::roster(&SLOTS).into_iter().map(|p| PaneEntry::new(p, PaneState::Live)).collect();
    let transport = Arc::new(UnixTransport::new(dir.join(format!("{run}.sock"))));
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let tasks =
        Arc::new(BroadcastStore::new(Arc::new(SqliteStore::open(&dir.join("tasks.db")).unwrap())));
    let (app, writes, asks, notes) = spawn_app(roster);
    let hub = Hub::with_tasks(
        store.clone(),
        app,
        tasks.clone(),
        TaskContext { run: run.into(), lineage: lineage.into() },
    );
    let listener = transport.bind().await.unwrap();
    tokio::spawn(hub.clone().serve(listener));
    Fleet { transport, hub, store, tasks, writes, asks, notes }
}

async fn start_hub() -> Fleet {
    start_hub_at(&tempdir(), "run-1", "lin-1").await
}

async fn pane(fleet: &Fleet, pane: PaneId) -> Client {
    Client::connect(&*fleet.transport, Hello::for_pane(pane)).await.unwrap()
}

fn open_goal(outcome: &str) -> Op {
    Op::Task {
        action: TaskAction::Post {
            goal: true,
            outcome: outcome.into(),
            technical: vec![],
            vision: vec!["the parser is the product".into()],
            instructions: None,
            parent: None,
            converges_on: None,
            kill: None,
        },
    }
}

fn open_task(outcome: &str, parent: Option<u64>) -> Op {
    Op::Task {
        action: TaskAction::Post {
            goal: false,
            outcome: outcome.into(),
            technical: vec!["cargo test -p parser".into()],
            vision: vec!["one grammar".into()],
            instructions: None,
            parent,
            converges_on: None,
            kill: None,
        },
    }
}

fn set(task: u64, status: TaskStatus) -> Op {
    Op::Task { action: TaskAction::Update { task, status, note: None } }
}

fn number(result: OpResult) -> u64 {
    match result {
        OpResult::Recorded { record_id } => record_id.parse().expect("a task number"),
        other => panic!("expected a recorded entry, got {other:?}"),
    }
}

fn refusal(result: OpResult) -> String {
    match result {
        OpResult::Error { message } => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn records(result: OpResult) -> Vec<TaskRecord> {
    match result {
        OpResult::Board { tasks, .. } => tasks,
        other => panic!("expected records, got {other:?}"),
    }
}

async fn list(client: &mut Client) -> Vec<TaskRecord> {
    records(client.call(Op::Task { action: TaskAction::List }).await.unwrap())
}

fn chain_len(fleet: &Fleet) -> usize {
    fleet.tasks.events_since(0).unwrap().len()
}

/// **The delivery-independence pin.** The same send, before and after ten
/// tasks exist (one of them the recipient's own, marked done), is the same
/// bytes at the pty and the same row in the run log, and the task operations
/// in between type only a worker's `[board]` lines, only into orch.
#[tokio::test]
async fn a_send_is_byte_identical_whether_the_task_store_is_empty_or_full() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;
    let send = || Op::Send { to: PaneId::Worker(2), text: "take the parser".into() };

    let before = orch.call(send()).await.unwrap();
    assert_eq!(fleet.asks.load(Ordering::Relaxed), 1, "one send is one ask");

    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let mut numbers = Vec::new();
    for n in 0..10 {
        numbers
            .push(number(orch.call(open_task(&format!("slice {n}"), Some(goal))).await.unwrap()));
    }
    worker.call(set(numbers[3], TaskStatus::InProgress)).await.unwrap();
    worker.call(set(numbers[3], TaskStatus::Done)).await.unwrap();
    worker.call(Op::Task { action: TaskAction::Show { task: numbers[3] } }).await.unwrap();
    assert_eq!(list(&mut orch).await.len(), 11);
    assert_eq!(fleet.asks.load(Ordering::Relaxed), 3, "one ask for each of the worker's changes");

    let after = orch.call(send()).await.unwrap();
    assert_eq!(fleet.asks.load(Ordering::Relaxed), 4, "still one ask per send");

    let bytes = fleet.writes.lock().unwrap().clone();
    let (board, sends): (Vec<_>, Vec<_>) = bytes.iter().partition(|(to, _)| *to == PaneId::Orch);
    assert_eq!((board.len(), sends.len()), (2, 2), "{bytes:?}");
    assert_eq!(sends[0], sends[1]);

    let (
        OpResult::Delivered { accepted: a, detail: da, .. },
        OpResult::Delivered { accepted: b, detail: db, .. },
    ) = (&before, &after)
    else {
        panic!("expected two deliveries, got {before:?} / {after:?}")
    };
    assert_eq!((a, da), (b, db));

    let log = fleet.store.events_since(0).unwrap();
    let messages: Vec<_> = log
        .iter()
        .filter_map(|(_, e)| match e {
            FleetEvent::Message { from, to, body, accepted, .. } => {
                Some((from, to, body, accepted))
            }
            _ => None,
        })
        .collect();
    assert_eq!(messages.len(), 4, "two sends and orch's two `[board]` lines");
    assert_eq!(messages[0], messages[3]);
    assert_eq!(log.len(), 4, "no task entry reached the run log: {log:?}");
}

/// The thin path: the operator opens a goal, orch opens a task under it, a
/// worker takes it up and marks it done, and `show` reads the chain back.
#[tokio::test]
async fn a_goal_is_split_taken_up_and_done_and_the_chain_says_who() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;

    let goal = number(fleet.hub.handle(PaneId::Operator, open_goal("one grammar")).await);
    let task = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
    assert_eq!((goal, task), (1, 2), "numbers count up per target");

    assert_eq!(number(worker.call(set(task, TaskStatus::InProgress)).await.unwrap()), task);
    worker
        .call(Op::Task {
            action: TaskAction::Update {
                task,
                status: TaskStatus::Done,
                note: Some("cargo test passes".into()),
            },
        })
        .await
        .unwrap();

    let shown = records(orch.call(Op::Task { action: TaskAction::Show { task } }).await.unwrap());
    assert_eq!(shown.len(), 1);
    let record = &shown[0];
    assert_eq!(record.number, task);
    assert_eq!(record.creator, PaneId::Orch);
    assert_eq!(record.block.parent, Some(goal));
    assert_eq!(record.status, TaskStatus::Done);
    let owner = record.owner.as_ref().expect("taking it up made worker-2 the owner");
    assert_eq!(
        (owner.pane, owner.run.as_str(), owner.lineage.as_str()),
        (PaneId::Worker(2), "run-1", "lin-1")
    );

    let said: Vec<(PaneId, &ChainEntry)> =
        record.chain.iter().map(|l| (l.from, &l.entry)).collect();
    assert!(matches!(said[0], (PaneId::Orch, ChainEntry::Opened { .. })), "{said:?}");
    assert!(matches!(said[1], (PaneId::Worker(2), ChainEntry::TakenUp { .. })), "{said:?}");
    assert!(
        matches!(said[2], (PaneId::Worker(2), ChainEntry::Status { status: TaskStatus::Done, note: Some(n) }) if n == "cargo test passes"),
        "{said:?}"
    );
    assert!(record.chain.iter().all(|l| l.run == "run-1" && l.lineage == "lin-1" && l.at > 0));

    let all = list(&mut worker).await;
    assert_eq!(all[0].block.kind, Kind::Goal);
    assert_eq!(all[0].creator, PaneId::Operator);
}

/// The board refuses only what breaks its own shape or the operator's records
/// (D-323), names what to do instead, and writes nothing when it refuses.
#[tokio::test]
async fn refusals_are_only_integrity_and_the_operators_records() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut owner = pane(&fleet, PaneId::Worker(2)).await;
    let mut peer = pane(&fleet, PaneId::Worker(3)).await;

    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let task = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
    let theirs = number(fleet.hub.handle(PaneId::Operator, open_task("ship the docs", None)).await);
    owner.call(set(task, TaskStatus::InProgress)).await.unwrap();
    let written = chain_len(&fleet);

    let why = refusal(orch.call(open_task("under a task", Some(task))).await.unwrap());
    assert!(why.contains(&format!("#{task} is a task")), "{why}");
    let why = refusal(orch.call(open_task("under nothing", Some(99))).await.unwrap());
    assert!(why.contains("there is no #99"), "{why}");
    let why = refusal(orch.call(set(goal, TaskStatus::Done)).await.unwrap());
    assert!(why.contains("is a goal"), "{why}");
    let why = refusal(orch.call(set(theirs, TaskStatus::Dropped)).await.unwrap());
    assert!(why.contains("opened by the operator"), "{why}");
    let why = refusal(owner.call(set(99, TaskStatus::InProgress)).await.unwrap());
    assert!(why.contains("there is no #99") && why.contains("fleet task list"), "{why}");
    assert_eq!(chain_len(&fleet), written, "a refusal writes nothing");

    // Everything else is recorded, with who did it.
    number(peer.call(open_goal("my own vision")).await.unwrap());
    number(orch.call(open_task("serves no goal yet", None)).await.unwrap());
    peer.call(set(task, TaskStatus::Done)).await.unwrap();
    owner.call(set(task, TaskStatus::Dropped)).await.unwrap();
    peer.call(set(theirs, TaskStatus::InProgress)).await.unwrap();
    let record = list(&mut orch).await.into_iter().find(|r| r.number == task).unwrap();
    assert_eq!(record.status, TaskStatus::Dropped);
    assert_eq!(record.chain.last().unwrap().from, PaneId::Worker(2));
}

fn take(task: u64, files: &[&str]) -> Op {
    Op::Task {
        action: TaskAction::Take {
            task,
            files: files.iter().map(|f| f.to_string()).collect(),
            approach: Some("one rule".into()),
            out: None,
        },
    }
}

/// D-501: a worker's change to the board reaches orch as one line and no other seat;
/// orch's own changes, reads and comments send nothing; and an update never becomes
/// who orch is replying to.
#[tokio::test]
async fn a_workers_board_change_tells_orch_and_nobody_else() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut two = pane(&fleet, PaneId::Worker(2)).await;
    let mut three = pane(&fleet, PaneId::Worker(3)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let task = number(orch.call(open_task("lexer", Some(goal))).await.unwrap());
    assert!(fleet.writes.lock().unwrap().is_empty(), "orch's own changes send nothing");

    let ask = Op::Send { to: PaneId::Orch, text: "which grammar?".into() };
    three.call(ask).await.unwrap();
    two.call(take(task, &["src/lexer/"])).await.unwrap();
    two.call(comment(task, "halfway")).await.unwrap();
    list(&mut two).await;
    refusal(two.call(take(goal, &["src/"])).await.unwrap());
    let done = TaskAction::Update { task, status: TaskStatus::Done, note: Some("38 pass".into()) };
    two.call(Op::Task { action: done }).await.unwrap();
    let posted = number(two.call(open_task("parser", Some(goal))).await.unwrap());

    let sent = fleet.writes.lock().unwrap().clone();
    assert!(sent.iter().all(|(to, _)| *to == PaneId::Orch), "{sent:?}");
    let lines: Vec<&str> = sent.iter().skip(1).map(|(_, text)| text.as_str()).collect();
    assert_eq!(
        lines,
        [
            format!(
                "[fleet · worker-2] [board] claimed {task} lexer\napproach: one rule\nfiles: src/lexer/"
            ),
            format!("[fleet · worker-2] [board] marked done: {task} lexer — 38 pass"),
            format!("[fleet · worker-2] [board] posted {posted} parser (under {goal})"),
        ]
    );

    orch.call(Op::Reply { text: "the old one".into() }).await.unwrap();
    let last = fleet.writes.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last.0, PaneId::Worker(3), "the reply goes to who asked, not who last claimed");
}

/// The board is written first: a claim stands when orch cannot be told.
#[tokio::test]
async fn a_claim_stands_when_orch_cannot_be_reached() {
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let tasks = Arc::new(BroadcastStore::new(Arc::new(SqliteStore::open_in_memory().unwrap())));
    let (app, gone) = mpsc::unbounded_channel();
    drop(gone);
    let context = TaskContext { run: "run-1".into(), lineage: "lin-1".into() };
    let hub = Hub::with_tasks(store.clone(), app, tasks, context);
    let task = number(hub.handle(PaneId::Orch, open_task("lexer", None)).await);
    assert_eq!(number(hub.handle(PaneId::Worker(2), take(task, &["src/"])).await), task);
    let board = records(hub.handle(PaneId::Orch, Op::Task { action: TaskAction::List }).await);
    assert_eq!(board[0].owner.as_ref().unwrap().pane, PaneId::Worker(2));
    let log = store.events_since(0).unwrap();
    assert!(
        matches!(&log[0].1, FleetEvent::Message { to: PaneId::Orch, accepted: false, .. }),
        "the line that did not land is on the record: {log:?}"
    );
}

/// A claim declares its files; overlap is read from the board, never sent.
#[tokio::test]
async fn a_claim_declares_files_and_a_tagged_comment_keeps_its_tags() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut two = pane(&fleet, PaneId::Worker(2)).await;
    let mut three = pane(&fleet, PaneId::Worker(3)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let a = number(orch.call(open_task("lexer", Some(goal))).await.unwrap());

    let why = refusal(two.call(take(goal, &["src/"])).await.unwrap());
    assert!(why.contains("is a goal"), "{why}");
    two.call(take(a, &["./src/lexer/"])).await.unwrap();
    let tagged = Op::Task {
        action: TaskAction::Comment {
            task: a,
            text: "ready to integrate".into(),
            tags: vec!["Integrate".into()],
        },
    };
    two.call(tagged).await.unwrap();

    let board = list(&mut three).await;
    let record = board.iter().find(|r| r.number == a).unwrap();
    assert_eq!(record.owner.as_ref().map(|o| o.pane), Some(PaneId::Worker(2)));
    assert_eq!(record.declared_files(), &["src/lexer".to_string()][..]);
    let found = fleetor_core::task::overlaps(
        &board,
        PaneId::Worker(3),
        "lin-1",
        &["src/lexer/mod.rs".into()],
    );
    assert_eq!(found.len(), 1);
    assert_eq!(fleetor_core::task::tags(&board)[0].0, "integrate");
}

fn comment(task: u64, text: &str) -> Op {
    Op::Task { action: TaskAction::Comment { task, text: text.into(), tags: vec![] } }
}

fn edit_outcome(task: u64, outcome: &str) -> Op {
    Op::Task {
        action: TaskAction::Edit {
            task,
            outcome: Some(outcome.into()),
            technical: vec![],
            vision: vec![],
            parent: None,
        },
    }
}

#[tokio::test]
async fn anyone_may_comment_and_nothing_else_changes() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut peer = pane(&fleet, PaneId::Worker(3)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let task = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());

    assert_eq!(number(peer.call(comment(task, "the tokenizer leaks")).await.unwrap()), task);
    number(fleet.hub.handle(PaneId::Operator, comment(goal, "keep it small")).await);

    let all = list(&mut orch).await;
    assert_eq!(all[1].status, TaskStatus::Planned);
    assert_eq!(all[1].owner, None);
    let last = all[1].chain.last().unwrap();
    assert_eq!(
        (last.from, &last.entry),
        (
            PaneId::Worker(3),
            &ChainEntry::Commented { text: "the tokenizer leaks".into(), tags: vec![] }
        )
    );
    assert_eq!(all[0].chain.last().unwrap().from, PaneId::Operator);

    let written = chain_len(&fleet);
    assert!(refusal(peer.call(comment(task, "  ")).await.unwrap()).contains("needs text"));
    assert!(refusal(peer.call(comment(99, "hello")).await.unwrap()).contains("there is no #99"));
    assert_eq!(chain_len(&fleet), written);
}

/// Editing follows who created the task, keeps the whole old and new text in
/// the chain, and refuses an edit that changes nothing.
#[tokio::test]
async fn an_edit_is_anyones_but_on_the_operators_and_keeps_the_old_text() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;
    let mut peer = pane(&fleet, PaneId::Worker(3)).await;

    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let orchs = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
    let workers = number(worker.call(open_task("the tokenizer leaks", None)).await.unwrap());
    let operators =
        number(fleet.hub.handle(PaneId::Operator, open_task("ship the docs", None)).await);
    let written = chain_len(&fleet);

    let why = refusal(orch.call(edit_outcome(operators, "orch's wording")).await.unwrap());
    assert!(
        why.contains("opened by the operator")
            && why.contains(&format!("fleet task comment {operators}")),
        "{why}"
    );
    let why = refusal(orch.call(edit_outcome(orchs, "nested groups parse")).await.unwrap());
    assert!(why.contains("changes nothing"), "{why}");
    let why = refusal(orch.call(edit_outcome(99, "x")).await.unwrap());
    assert!(why.contains("there is no #99"), "{why}");
    assert_eq!(chain_len(&fleet), written, "a refused edit writes nothing");

    // Anyone, on anything but the operator's.
    peer.call(edit_outcome(workers, "the tokenizer frees its buffer")).await.unwrap();
    orch.call(edit_outcome(workers, "the tokenizer frees every buffer")).await.unwrap();
    fleet.hub.handle(PaneId::Operator, edit_outcome(goal, "one grammar, one parser")).await;
    let both = Op::Task {
        action: TaskAction::Edit {
            task: orchs,
            outcome: Some("nested groups parse".into()),
            technical: vec!["cargo test -p parser".into(), "clippy is clean".into()],
            vision: vec!["one grammar, one parser".into()],
            parent: None,
        },
    };
    orch.call(both).await.unwrap();

    let all = list(&mut orch).await;
    assert_eq!(all[0].block.outcome, "one grammar, one parser");
    assert_eq!(all[2].block.outcome, "the tokenizer frees every buffer");
    assert_eq!(all[2].creator, PaneId::Worker(2), "an edit does not change who created it");

    let record = &all[1];
    assert_eq!(record.block.technical, vec!["cargo test -p parser", "clippy is clean"]);
    let edits: Vec<&ChainEntry> = record.chain.iter().map(|l| &l.entry).skip(1).collect();
    assert_eq!(
        edits,
        vec![
            &ChainEntry::Edited {
                field: Field::Technical,
                old: vec!["cargo test -p parser".into()],
                new: vec!["cargo test -p parser".into(), "clippy is clean".into()],
            },
            &ChainEntry::Edited {
                field: Field::Vision,
                old: vec!["one grammar".into()],
                new: vec!["one grammar, one parser".into()],
            },
        ],
        "one entry per field that changed; the restated outcome wrote none",
    );
}

/// A second session over the same `tasks.db`: the same records, numbers that
/// carry on, and an owner from the earlier lineage who can no longer say done.
#[tokio::test]
async fn a_new_session_over_the_same_store_reads_the_same_records() {
    let dir = tempdir();
    let before = {
        let first = start_hub_at(&dir, "run-1", "lin-1").await;
        let mut orch = pane(&first, PaneId::Orch).await;
        let mut worker = pane(&first, PaneId::Worker(2)).await;
        let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
        let task = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
        worker.call(set(task, TaskStatus::InProgress)).await.unwrap();
        list(&mut orch).await
    };

    let second = start_hub_at(&dir, "run-2", "lin-2").await;
    let mut orch = pane(&second, PaneId::Orch).await;
    let mut worker = pane(&second, PaneId::Worker(2)).await;
    assert_eq!(list(&mut orch).await, before);

    assert_eq!(number(orch.call(open_task("errors name the token", Some(1))).await.unwrap()), 3);

    worker.call(set(2, TaskStatus::InProgress)).await.unwrap();
    worker.call(set(2, TaskStatus::Done)).await.unwrap();

    let record = list(&mut orch).await.remove(1);
    let runs: Vec<&str> = record.chain.iter().map(|l| l.run.as_str()).collect();
    assert_eq!(
        runs,
        vec!["run-1", "run-1", "run-2", "run-2"],
        "the chain shows where one run ended"
    );
    assert_eq!(record.owner.unwrap().lineage, "lin-2");
}

fn release(task: u64, left: &str, place: Option<&str>, here: Option<&str>) -> Op {
    Op::Task {
        action: TaskAction::Release {
            task,
            why: "out of context".into(),
            done: "the tokenizer".into(),
            left: left.into(),
            place: place.map(str::to_string),
            here: here.map(str::to_string),
            killed: false,
        },
    }
}

/// A release is one entry that hands the task on: planned, no owner, four
/// fields. "Where" comes from the owner's checkout, or is typed.
#[tokio::test]
async fn a_release_hands_the_task_on_with_all_four_fields() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let task = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
    worker.call(set(task, TaskStatus::InProgress)).await.unwrap();
    let before = chain_len(&fleet);

    let why = refusal(
        worker.call(release(task, "  ", None, Some("fleet/worker-2 @ a1b2c3d"))).await.unwrap(),
    );
    assert!(why.contains("--left") && !why.contains("needs --why"), "{why}");
    let why = refusal(
        orch.call(release(task, "the parser", None, Some("master @ 0000000"))).await.unwrap(),
    );
    assert!(why.contains("--where"), "someone else's checkout says nothing about this task: {why}");
    let why = refusal(orch.call(release(goal, "the parser", Some("x"), None)).await.unwrap());
    assert!(why.contains("is a goal"), "{why}");
    assert_eq!(chain_len(&fleet), before, "a refused release writes nothing");

    worker.call(release(task, "the parser", None, Some("fleet/worker-2 @ a1b2c3d"))).await.unwrap();
    let record = list(&mut orch).await.remove(1);
    assert_eq!((record.status, record.owner.clone()), (TaskStatus::Planned, None));
    assert_eq!(chain_len(&fleet), before + 1, "one entry, not a release plus a status change");
    let ChainEntry::Released { place, on_behalf_of, .. } = &record.chain.last().unwrap().entry
    else {
        panic!("the last entry is the release")
    };
    assert_eq!((place.as_str(), *on_behalf_of), ("fleet/worker-2 @ a1b2c3d", None));

    // orch releases for a worker who cannot: named, with a typed "where".
    worker.call(set(task, TaskStatus::InProgress)).await.unwrap();
    orch.call(release(
        task,
        "the parser",
        Some("fleet/worker-2 @ a1b2c3d"),
        Some("master @ 0000000"),
    ))
    .await
    .unwrap();
    let record = list(&mut orch).await.remove(1);
    let ChainEntry::Released { place, on_behalf_of, .. } = &record.chain.last().unwrap().entry
    else {
        panic!("the last entry is the release")
    };
    assert_eq!(
        (place.as_str(), *on_behalf_of),
        ("fleet/worker-2 @ a1b2c3d", Some(PaneId::Worker(2)))
    );
    assert_eq!(fleet.asks.load(Ordering::Relaxed), 3, "orch hears the worker's three, not its own");
}

/// A release that trips the kill criterion raises `kill:<task>` once written; a
/// refused one raises nothing, and taking the task up again withdraws it (D-330).
#[tokio::test]
async fn a_tripped_kill_criterion_needs_the_operator_until_the_task_is_taken_again() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;
    let task = number(orch.call(open_task("nested groups parse", None)).await.unwrap());
    worker.call(set(task, TaskStatus::InProgress)).await.unwrap();
    let killed = |place: Option<&str>| {
        let mut op = release(task, "the parser", place, None);
        let Op::Task { action: TaskAction::Release { killed, .. } } = &mut op else {
            unreachable!()
        };
        *killed = true;
        op
    };

    refusal(worker.call(killed(None)).await.unwrap());
    worker.call(release(task, "the parser", Some("fleet/worker-2 @ a1b2c3d"), None)).await.unwrap();
    worker.call(set(task, TaskStatus::InProgress)).await.unwrap();
    assert!(fleet.notes.lock().unwrap().is_empty(), "a refused or ordinary release raises nothing");

    worker.call(killed(Some("fleet/worker-2 @ a1b2c3d"))).await.unwrap();
    worker.call(set(task, TaskStatus::InProgress)).await.unwrap();
    let key = format!("kill:{task}");
    assert_eq!(*fleet.notes.lock().unwrap(), vec![key.clone(), format!("-{key}")]);
    assert!(
        fleet.writes.lock().unwrap().iter().all(|(to, _)| *to == PaneId::Orch),
        "a board change types into orch and nobody else (D-501)"
    );
}

fn receipt(task: u64, commit: &str) -> Op {
    Op::Task {
        action: TaskAction::Receipt {
            task,
            check: "cargo test -p parser".into(),
            status: "exit 0".into(),
            branch: Some("fleet/worker-2".into()),
            commit: Some(commit.into()),
            uncommitted: false,
            accepted: true,
            tail: Some("test result: ok".into()),
        },
    }
}

/// A receipt is evidence on the task: it moves neither status nor owner, and
/// the latest one tells a release by someone else where the work sits.
#[tokio::test]
async fn a_receipt_sits_on_the_chain_and_tells_a_later_release_where() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let task = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
    worker.call(set(task, TaskStatus::InProgress)).await.unwrap();

    let why = refusal(worker.call(receipt(goal, "a1b2c3d")).await.unwrap());
    assert!(why.contains("is a goal"), "{why}");
    worker.call(receipt(task, "a1b2c3d")).await.unwrap();
    worker.call(receipt(task, "d4e5f6a")).await.unwrap();
    let record = list(&mut orch).await.remove(1);
    assert_eq!(record.status, TaskStatus::InProgress, "a receipt claims nothing");
    assert_eq!(record.owner.as_ref().unwrap().pane, PaneId::Worker(2));
    let ChainEntry::Receipt { accepted: true, tail: Some(tail), .. } =
        &record.chain.last().unwrap().entry
    else {
        panic!("the last entry is an accepted receipt with its tail")
    };
    assert_eq!(tail, "test result: ok");

    orch.call(release(task, "the parser", None, Some("master @ 0000000"))).await.unwrap();
    let record = list(&mut orch).await.remove(1);
    let ChainEntry::Released { place, on_behalf_of, .. } = &record.chain.last().unwrap().entry
    else {
        panic!("the last entry is the release")
    };
    assert_eq!(
        (place.as_str(), *on_behalf_of),
        ("fleet/worker-2 @ d4e5f6a", Some(PaneId::Worker(2)))
    );
    assert_eq!(fleet.asks.load(Ordering::Relaxed), 1, "the claim; a receipt sends its own line");
}

#[tokio::test]
async fn a_handoff_closes_its_goal_and_lists_the_open_tasks() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut two = pane(&fleet, PaneId::Worker(2)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let finished = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
    let open = number(orch.call(open_task("errors name the token", Some(goal))).await.unwrap());
    two.call(set(finished, TaskStatus::InProgress)).await.unwrap();
    two.call(set(finished, TaskStatus::Done)).await.unwrap();
    let handoff = |goal| Op::Handoff {
        built: "the parser accepts nested groups".into(),
        evidence: vec!["cargo test -p parser".into()],
        open: vec![],
        goal: Some(goal),
    };
    let run_log = |fleet: &Fleet| fleet.store.events_since(0).unwrap().len();
    let (before, logged) = (chain_len(&fleet), run_log(&fleet));

    let why = refusal(orch.call(handoff(finished)).await.unwrap());
    assert!(why.contains("is a task"), "{why}");
    let why = refusal(orch.call(handoff(99)).await.unwrap());
    assert!(why.contains("there is no #99"), "{why}");
    assert_eq!(
        (chain_len(&fleet), run_log(&fleet)),
        (before, logged),
        "a refused handoff records nothing"
    );

    orch.call(handoff(goal)).await.unwrap();
    assert_eq!((chain_len(&fleet), run_log(&fleet)), (before + 1, logged + 1));
    let record = list(&mut orch).await.remove(0);
    assert_eq!(record.status, TaskStatus::Done, "the goal is closed");
    let ChainEntry::Handoff { open_tasks, built, .. } = &record.chain.last().unwrap().entry else {
        panic!("the last entry is the handoff")
    };
    assert_eq!((open_tasks, built.as_str()), (&vec![open], "the parser accepts nested groups"));
}

/// The task store's own pipe: a follower from zero sees every chain entry once,
/// in order, whether it was written before or after it subscribed.
fn curate(task: u64, verb: &str, reason: &str) -> Op {
    let reason = reason.to_string();
    Op::Task {
        action: match verb {
            "flag" => TaskAction::Flag { task, reason },
            "remove" => TaskAction::Remove { task, reason },
            _ => TaskAction::Restore { task, reason: Some(reason).filter(|r| !r.is_empty()) },
        },
    }
}

fn attach(task: u64, goal: u64) -> Op {
    Op::Task {
        action: TaskAction::Edit {
            task,
            outcome: None,
            technical: vec![],
            vision: vec![],
            parent: Some(goal),
        },
    }
}

/// The slice's demo: a worker opens a destructive task, two panes flag it,
/// orch removes it, the operator restores it.
#[tokio::test]
async fn a_task_is_flagged_removed_and_restored_with_its_chain_kept() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut two = pane(&fleet, PaneId::Worker(2)).await;
    let mut three = pane(&fleet, PaneId::Worker(3)).await;

    let task = number(two.call(open_task("delete the fixtures", None)).await.unwrap());
    two.call(set(task, TaskStatus::InProgress)).await.unwrap();

    let why = refusal(three.call(curate(task, "flag", " ")).await.unwrap());
    assert!(why.contains("needs the reason"), "{why}");
    three.call(curate(task, "flag", "the suite reads those fixtures")).await.unwrap();
    three.call(curate(task, "flag", "and so does CI")).await.unwrap();
    orch.call(curate(task, "flag", "agreed")).await.unwrap();
    let record = list(&mut orch).await.remove(0);
    assert_eq!(record.flaggers(), 2, "one pane flagging twice counts once");
    assert_eq!(record.status, TaskStatus::InProgress, "a flag changes nothing else");

    let written = chain_len(&fleet);
    let why = refusal(orch.call(curate(task, "remove", "")).await.unwrap());
    assert!(why.contains("needs the reason"), "{why}");
    let why = refusal(orch.call(curate(task, "restore", "")).await.unwrap());
    assert!(why.contains("is not removed"), "{why}");
    let why = refusal(orch.call(set(task, TaskStatus::Removed)).await.unwrap());
    assert!(why.contains("fleet task remove"), "{why}");
    assert_eq!(chain_len(&fleet), written, "a refusal writes nothing");

    orch.call(curate(task, "remove", "it deletes what the suite reads")).await.unwrap();
    let record = list(&mut orch).await.remove(0);
    assert_eq!(record.status, TaskStatus::Removed);
    let why = refusal(orch.call(curate(task, "remove", "again")).await.unwrap());
    assert!(why.contains("already removed"), "{why}");

    fleet.hub.handle(PaneId::Operator, curate(task, "restore", "it was a rename")).await;
    let record = list(&mut orch).await.remove(0);
    assert_eq!(record.status, TaskStatus::InProgress, "the status it had comes back");
    assert_eq!(record.owner.as_ref().map(|o| o.pane), Some(PaneId::Worker(2)));
    assert!(matches!(record.chain.last().unwrap().entry, ChainEntry::Restored { .. }));
    assert_eq!(record.chain.len(), 7, "nothing left the chain");
}

#[tokio::test]
async fn orch_never_removes_or_restores_the_operators_tasks() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let task = match fleet.hub.handle(PaneId::Operator, open_task("ship the docs", None)).await {
        OpResult::Recorded { record_id } => record_id.parse::<u64>().unwrap(),
        other => panic!("{other:?}"),
    };

    let why = refusal(orch.call(curate(task, "remove", "not now")).await.unwrap());
    assert!(why.contains("opened by the operator"), "{why}");
    fleet.hub.handle(PaneId::Operator, curate(task, "remove", "superseded")).await;
    let why = refusal(orch.call(curate(task, "restore", "")).await.unwrap());
    assert!(why.contains("opened by the operator"), "{why}");
    assert_eq!(list(&mut orch).await[0].status, TaskStatus::Removed);
}

#[tokio::test]
async fn a_workers_task_starts_with_no_goal_and_anyone_attaches_it() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let other = number(orch.call(open_goal("fast builds")).await.unwrap());
    let task = number(worker.call(open_task("the lexer leaks", None)).await.unwrap());
    assert_eq!(list(&mut orch).await[2].block.parent, None);

    let written = chain_len(&fleet);
    let why = refusal(orch.call(attach(task, task)).await.unwrap());
    assert!(why.contains("is a task"), "{why}");
    let why = refusal(orch.call(attach(goal, other)).await.unwrap());
    assert!(why.contains("a goal has no parent"), "{why}");
    let why = refusal(orch.call(attach(task, 99)).await.unwrap());
    assert!(why.contains("there is no #99"), "{why}");
    assert_eq!(chain_len(&fleet), written, "a refused attach writes nothing");

    worker.call(attach(task, goal)).await.unwrap();
    let why = refusal(orch.call(attach(task, goal)).await.unwrap());
    assert!(why.contains("already under"), "{why}");
    fleet.hub.handle(PaneId::Operator, attach(task, other)).await;
    let record = list(&mut orch).await.remove(2);
    assert_eq!(record.block.parent, Some(other));
    assert_eq!(
        record.chain.last().unwrap().entry,
        ChainEntry::Attached { old: Some(goal), new: other }
    );
}

#[tokio::test]
async fn the_task_pipe_replays_without_gaps_and_the_run_log_stays_empty() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut run_log = fleet.store.events_since(0).unwrap().len();
    assert_eq!(run_log, 0);

    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    orch.call(open_task("before the follower", Some(goal))).await.unwrap();
    let mut follower = fleet.tasks.follow(0).unwrap();
    orch.call(open_task("after the follower", Some(goal))).await.unwrap();
    orch.call(set(2, TaskStatus::InProgress)).await.unwrap();

    let mut seen = Vec::new();
    for _ in 0..4 {
        let (seq, event) = follower.next().await.unwrap().expect("the pipe is open");
        let FleetEvent::Chain { task, .. } = event else { panic!("only chain entries: {event:?}") };
        seen.push((seq, task));
    }
    assert_eq!(seen, vec![(1, 1), (2, 2), (3, 3), (4, 2)]);

    run_log = fleet.store.events_since(0).unwrap().len();
    assert_eq!(run_log, 0, "task entries never enter the run log");
}

/// A hub built without a task store says so instead of recording anywhere else.
#[tokio::test]
async fn a_hub_without_a_task_store_refuses_task_operations() {
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let (app, _writes, asks, _) = spawn_app(vec![]);
    let hub = Hub::new(store.clone(), app);
    for op in [open_goal("one grammar"), Op::Task { action: TaskAction::List }] {
        let why = refusal(hub.handle(PaneId::Orch, op).await);
        assert!(why.contains("no task store attached"), "{why}");
    }
    assert!(store.events_since(0).unwrap().is_empty());
    assert_eq!(asks.load(Ordering::Relaxed), 0);
}

fn suspend(pane: fleetor_core::pane::Slot, reason: &str) -> Op {
    Op::Seat { action: SeatAction::Suspend { pane: PaneId::Worker(pane), reason: reason.into() } }
}

fn resume(pane: fleetor_core::pane::Slot) -> Op {
    Op::Seat { action: SeatAction::Resume { pane: PaneId::Worker(pane) } }
}

/// D-335: orch or the operator suspends a worker; its open claim is released with
/// the reason, sends to it are refused, a broadcast skips it, and a resume types
/// nothing into it.
#[tokio::test]
async fn a_suspended_seat_releases_its_claim_refuses_sends_and_resumes_silently() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut operator = pane(&fleet, PaneId::Operator).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;
    let mut other = pane(&fleet, PaneId::Worker(3)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let task = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
    worker.call(take(task, &["src/parse.rs"])).await.unwrap();

    let why = refusal(other.call(suspend(2, "idle")).await.unwrap());
    assert!(why.contains("only orch or the operator") && why.contains("fleet send orch"), "{why}");
    let why = refusal(orch.call(suspend(2, " ")).await.unwrap());
    assert!(why.contains("--reason"), "{why}");
    let why = refusal(orch.call(resume(2)).await.unwrap());
    assert!(why.contains("not suspended"), "{why}");

    let done = orch.call(suspend(2, "its block closed")).await.unwrap();
    assert_eq!(done, OpResult::Recorded { record_id: "worker-2".into() });
    let why = refusal(operator.call(suspend(2, "again")).await.unwrap());
    assert!(why.contains("already suspended"), "{why}");

    let record = list(&mut orch).await.remove(1);
    assert_eq!((record.status, record.owner.clone()), (TaskStatus::Planned, None));
    let ChainEntry::Released { why, place, on_behalf_of, .. } = &record.chain.last().unwrap().entry
    else {
        panic!("the last entry is the release")
    };
    assert_eq!(why, "worker-2 suspended by orch: its block closed");
    assert_eq!(
        (place.as_str(), *on_behalf_of),
        ("fleet/x/worker-2 @ c0ffee1", Some(PaneId::Worker(2)))
    );

    let send = |text: &str| Op::Send { to: PaneId::Worker(2), text: text.into() };
    let why = refusal(orch.call(send("one more")).await.unwrap());
    assert!(why.contains("suspended") && why.contains("fleet seat resume 2"), "{why}");
    let sent = orch.call(Op::Broadcast { text: "standup".into() }).await.unwrap();
    assert!(matches!(sent, OpResult::Delivered { accepted: true, .. }), "{sent:?}");
    assert!(fleet.writes.lock().unwrap().iter().all(|(to, _)| *to != PaneId::Worker(2)));

    let back = operator.call(resume(2)).await.unwrap();
    assert_eq!(back, OpResult::Recorded { record_id: "worker-2".into() });
    assert!(
        fleet.writes.lock().unwrap().iter().all(|(to, _)| *to != PaneId::Worker(2)),
        "a resume types into nobody (D-110)"
    );
    let seat_events: Vec<FleetEvent> = fleet
        .store
        .events_since(0)
        .unwrap()
        .into_iter()
        .map(|(_, e)| e)
        .filter(|e| matches!(e, FleetEvent::SeatSuspended { .. } | FleetEvent::SeatResumed { .. }))
        .collect();
    assert_eq!(
        seat_events,
        vec![
            FleetEvent::SeatSuspended {
                pane: PaneId::Worker(2),
                by: PaneId::Orch,
                reason: "its block closed".into(),
            },
            FleetEvent::SeatResumed { pane: PaneId::Worker(2), by: PaneId::Operator },
        ]
    );
    let sent = orch.call(send("welcome back")).await.unwrap();
    assert!(matches!(sent, OpResult::Delivered { accepted: true, .. }), "{sent:?}");
}

/// D-508: a move keeps the claim, hands on the tasks and messages, types nothing, and is
/// logged.
#[tokio::test]
async fn a_moved_seat_keeps_its_claim_and_its_next_session_gets_the_record() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut worker = pane(&fleet, PaneId::Worker(2)).await;
    let mut other = pane(&fleet, PaneId::Worker(3)).await;
    let goal = number(orch.call(open_goal("one grammar")).await.unwrap());
    let task = number(orch.call(open_task("nested groups parse", Some(goal))).await.unwrap());
    worker.call(take(task, &["src/parse.rs"])).await.unwrap();

    let send = |text: &str| Op::Send { to: PaneId::Worker(2), text: text.into() };
    orch.call(send("keep the old error text")).await.unwrap();
    other.call(send("done with lex.rs")).await.unwrap();
    for (n, at_limit) in [(2, true), (3, false)] {
        let ask = Op::Seat { action: SeatAction::Limit { pane: PaneId::Worker(n) } };
        assert_eq!(orch.call(ask).await.unwrap(), OpResult::SeatLimit { at_limit });
    }
    let writes = fleet.writes.lock().unwrap().len();

    let go = |to: &str, reason: &str| Op::Seat {
        action: SeatAction::Move {
            pane: PaneId::Worker(2),
            to: to.parse().unwrap(),
            reason: reason.into(),
        },
    };
    let why = refusal(other.call(go("claude-code/sonnet", "limit")).await.unwrap());
    assert!(why.contains("only orch or the operator moves a seat"), "{why}");
    let why = refusal(orch.call(go("claude-code/sonnet", " ")).await.unwrap());
    assert!(why.contains("--reason"), "{why}");
    let why = refusal(orch.call(go("cursor/x", "limit")).await.unwrap());
    assert!(why.contains("not a harness"), "{why}");

    let done = orch.call(go("claude-code/sonnet", "codex is used up")).await.unwrap();
    assert_eq!(done, OpResult::Recorded { record_id: "worker-2".into() });
    assert_eq!(fleet.writes.lock().unwrap().len(), writes, "a move types into nobody (D-110)");
    let record = list(&mut orch).await.remove(1);
    assert_eq!(record.status, TaskStatus::InProgress);
    assert_eq!(record.owner.unwrap().pane, PaneId::Worker(2), "the claim stays");

    let notes = fleet.notes.lock().unwrap().clone();
    let [.., handover, item] = &notes[..] else { panic!("a handover, then an item: {notes:?}") };
    assert_eq!(item, "moved:worker-2");
    for say in ["nested groups parse", "src/parse.rs", "keep the old error text", "lex.rs"] {
        assert!(handover.contains(say), "{say}\n{handover}");
    }
    let log = fleet.store.events_since(0).unwrap();
    let moves: Vec<_> =
        log.iter().filter(|(_, e)| matches!(e, FleetEvent::SeatMoved { .. })).collect();
    let [(_, FleetEvent::SeatMoved { from, to, reason, .. })] = &moves[..] else {
        panic!("one move is logged: {moves:?}")
    };
    assert_eq!(
        (from.to_string(), to.to_string(), reason.as_str()),
        ("codex/gpt-5".into(), "claude-code/sonnet".into(), "codex is used up")
    );
}

/// `fleet merge` (D-512): a worker merges its own branch, orch the holder's; the task's
/// chain and orch hear of it, and a refusal changes nothing.
#[tokio::test]
async fn a_worker_merges_its_own_work_and_orch_the_holders() {
    let fleet = start_hub().await;
    let mut orch = pane(&fleet, PaneId::Orch).await;
    let mut two = pane(&fleet, PaneId::Worker(2)).await;
    let mut three = pane(&fleet, PaneId::Worker(3)).await;
    let task = number(orch.call(open_task("nested groups parse", None)).await.unwrap());

    let why = refusal(orch.call(Op::Merge { task }).await.unwrap());
    assert!(why.contains("no worker has taken"), "{why}");
    let why = refusal(two.call(Op::Merge { task: 99 }).await.unwrap());
    assert!(why.contains("no task 99"), "{why}");

    two.call(take(task, &["src/parse.rs"])).await.unwrap();
    fleet.writes.lock().unwrap().clear();
    let merged = OpResult::Recorded { record_id: "c0ffee1".into() };
    assert_eq!(two.call(Op::Merge { task }).await.unwrap(), merged);
    let told = fleet.writes.lock().unwrap().clone();
    let [(PaneId::Orch, line)] = &told[..] else { panic!("one line, to orch: {told:?}") };
    assert!(line.contains("worker-2") && line.contains("nested groups parse as c0ffee1"), "{line}");

    assert_eq!(orch.call(Op::Merge { task }).await.unwrap(), merged);
    assert_eq!(fleet.writes.lock().unwrap().len(), 1, "orch is not told of its own merge");
    let merges = fleet.notes.lock().unwrap().clone();
    assert!(merges.iter().all(|m| m.starts_with("merge worker-2: task ")), "{merges:?}");
    let chain = list(&mut orch).await.remove(0).chain;
    let tagged =
        |l: &&fleetor_core::task::ChainLine| format!("{:?}", l.entry).contains("integrated");
    assert_eq!(chain.iter().filter(tagged).count(), 2);

    let why = refusal(three.call(Op::Merge { task }).await.unwrap());
    assert!(why.contains("conflicts in a.rs"), "{why}");
    assert_eq!(fleet.writes.lock().unwrap().len(), 1, "a refused merge tells nobody");
}
