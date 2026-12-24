//! WP-34 (D-160) — reading the Scoreboard sits nowhere near the message path.
//!
//! A `fleet send` is byte-identical before and after the Scoreboard's fold runs
//! over the log that send wrote, and the fold asks the app for nothing. Shaped
//! like `handoff.rs`, and a separate file for the same reason: the message path's
//! diff for this package must be empty, tests included (Tier 1.4).

use fleetor_core::pane::{PaneEntry, PaneId, PaneState};
use fleetor_core::scoreboard::{tally, RunBound};
use fleetor_core::wire::{Hello, Op};
use fleetor_core::Store;
use fleetor_db::SqliteStore;
use fleetor_ipc::{Client, Transport, UnixTransport};
use fleetor_server::{AppCommand, DeliveryResult, Hub};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

type Writes = Arc<Mutex<Vec<(PaneId, String)>>>;

async fn start_hub() -> (Arc<UnixTransport>, Arc<SqliteStore>, Writes, Arc<AtomicUsize>) {
    let roster: Vec<PaneEntry> =
        PaneId::roster(&[1, 2]).into_iter().map(|p| PaneEntry::new(p, PaneState::Live)).collect();
    let (tx, mut rx) = mpsc::unbounded_channel::<AppCommand>();
    let writes: Writes = Arc::new(Mutex::new(Vec::new()));
    let asks = Arc::new(AtomicUsize::new(0));
    let (sink, counter) = (writes.clone(), asks.clone());
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            counter.fetch_add(1, Ordering::Relaxed);
            match cmd {
                AppCommand::Deliver { to, text, ack } => {
                    sink.lock().unwrap().push((to, text));
                    let _ = ack.send(DeliveryResult::accepted());
                }
                AppCommand::Command { to, command, ack } => {
                    sink.lock().unwrap().push((to, command));
                    let _ = ack.send(DeliveryResult::accepted());
                }
                AppCommand::Roster { ack } => {
                    let _ = ack.send(roster.clone());
                }
                AppCommand::AddSeat { ack, .. } => {
                    let _ = ack.send(Err("no seats in this test".into()));
                }
            }
        }
    });
    let dir = std::env::temp_dir().join(format!(
        "fleetor-sbs-{}-{}",
        std::process::id(),
        fleetor_core::ids::new_id("t")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let transport = Arc::new(UnixTransport::new(dir.join("fleet.sock")));
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let hub = Hub::new(store.clone(), tx);
    let listener = transport.bind().await.unwrap();
    tokio::spawn(hub.serve(listener));
    (transport, store, writes, asks)
}

#[tokio::test]
async fn a_scoreboard_read_asks_the_app_for_nothing_and_changes_no_later_send() {
    let (transport, store, writes, asks) = start_hub().await;
    let mut orch = Client::connect(&*transport, Hello::for_pane(PaneId::Orch)).await.unwrap();
    let send = || Op::Send { to: PaneId::Worker(2), text: "take the parser".into() };

    orch.call(send()).await.unwrap();
    let asks_before = asks.load(Ordering::Relaxed);
    let before = writes.lock().unwrap().clone();

    let log = store.events_since(0).unwrap();
    let board = tally(
        &log,
        &[],
        "lin",
        &[RunBound { run: "r".into(), last_seq: i64::MAX }],
        &Default::default(),
    );
    assert!(!board.seats.is_empty(), "the fold saw the send's message");
    assert_eq!(asks.load(Ordering::Relaxed), asks_before, "the read asked the app for nothing");
    assert_eq!(*writes.lock().unwrap(), before, "and nothing reached a pty");

    orch.call(send()).await.unwrap();
    let after = writes.lock().unwrap().clone();
    assert_eq!(after.len(), 2, "the second send still landed");
    assert_eq!(after[0], after[1], "a send is byte-identical before and after a scoreboard read");
}
