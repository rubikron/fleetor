//! #94: a connection speaks only as the pane its process belongs to.

use fleetor_core::pane::PaneId;
use fleetor_core::wire::{Hello, Op, OpResult};
use fleetor_core::Store;
use fleetor_db::SqliteStore;
use fleetor_ipc::{Client, Transport, UnixTransport};
use fleetor_server::{AppCommand, DeliveryResult, Hub, PeerIdentity};
use std::sync::Arc;
use tokio::sync::mpsc;

struct Fixed(Option<PaneId>);

impl PeerIdentity for Fixed {
    fn pane_of(&self, pid: i32) -> Option<PaneId> {
        assert_eq!(pid, std::process::id() as i32, "the hub must pass the kernel's peer pid");
        self.0
    }
}

async fn hub_for(identity: Option<PaneId>, allow_operator: bool) -> Arc<UnixTransport> {
    let dir = std::env::temp_dir().join(format!(
        "fleetor-peer-{}-{}",
        std::process::id(),
        fleetor_core::ids::new_id("t")
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let transport = Arc::new(UnixTransport::new(dir.join("fleet.sock")));
    let (app, mut rx) = mpsc::unbounded_channel::<AppCommand>();
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            if let AppCommand::Deliver { ack, .. } = cmd {
                let _ = ack.send(DeliveryResult::accepted());
            }
        }
    });
    let store: Arc<dyn Store> = Arc::new(SqliteStore::open_in_memory().unwrap());
    let hub = Hub::new(store, app).verify_peers(Arc::new(Fixed(identity)), allow_operator);
    let listener = transport.bind().await.unwrap();
    tokio::spawn(hub.serve(listener));
    transport
}

async fn send_as(transport: &UnixTransport, claim: PaneId) -> OpResult {
    let mut client = Client::connect(transport, Hello::for_pane(claim)).await.unwrap();
    client.call(Op::Send { to: PaneId::Orch, text: "hi".into() }).await.unwrap()
}

fn refusal(result: OpResult) -> String {
    match result {
        OpResult::Error { message } => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn a_connection_claiming_its_own_pane_is_served() {
    let t = hub_for(Some(PaneId::Worker(2)), false).await;
    let result = send_as(&t, PaneId::Worker(2)).await;
    assert!(matches!(result, OpResult::Delivered { accepted: true, .. }), "{result:?}");
}

#[tokio::test]
async fn a_connection_claiming_another_pane_is_refused_with_both_names() {
    let t = hub_for(Some(PaneId::Worker(2)), true).await;
    let message = refusal(send_as(&t, PaneId::Operator).await);
    assert_eq!(message, "refused: this connection belongs to worker-2, not operator (#94)");
    let message = refusal(send_as(&t, PaneId::Orch).await);
    assert!(message.contains("worker-2") && message.contains("orch"), "{message}");
}

#[tokio::test]
async fn an_unknown_process_claiming_operator_is_refused_unless_allowed() {
    let t = hub_for(None, false).await;
    let message = refusal(send_as(&t, PaneId::Operator).await);
    assert_eq!(message, "refused: this process is not inside a fleet pane (#94)");

    let t = hub_for(None, true).await;
    let result = send_as(&t, PaneId::Operator).await;
    assert!(matches!(result, OpResult::Delivered { accepted: true, .. }), "{result:?}");
}

#[tokio::test]
async fn an_unknown_process_claiming_a_pane_is_refused_even_when_operator_is_allowed() {
    let t = hub_for(None, true).await;
    for claim in [PaneId::Orch, PaneId::Worker(1)] {
        let message = refusal(send_as(&t, claim).await);
        assert!(message.contains("not inside a fleet pane"), "{message}");
    }
}

#[tokio::test]
async fn a_refused_connection_keeps_answering_every_request() {
    let t = hub_for(None, false).await;
    let mut client = Client::connect(&*t, Hello::for_pane(PaneId::Orch)).await.unwrap();
    for _ in 0..2 {
        let result = client.call(Op::Roster).await.unwrap();
        assert!(matches!(result, OpResult::Error { .. }), "{result:?}");
    }
}
