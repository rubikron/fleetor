//! Numbered asks (D-516), over the hub with a stand-in app.

use fleetor_core::event::FleetEvent;
use fleetor_core::pane::PaneId;
use fleetor_core::wire::{AskAction, Op, OpResult};
use fleetor_core::Store;
use fleetor_db::SqliteStore;
use fleetor_server::{AppCommand, DeliveryResult, Hub};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

struct Fleet {
    hub: Arc<Hub>,
    store: Arc<SqliteStore>,
    typed: Arc<Mutex<Vec<(PaneId, String)>>>,
    /// Whether orch's pane takes messages.
    open: Arc<AtomicBool>,
}

fn fleet(store: Arc<SqliteStore>) -> Fleet {
    let (app, mut rx) = mpsc::unbounded_channel();
    let typed = Arc::new(Mutex::new(Vec::new()));
    let open = Arc::new(AtomicBool::new(true));
    let (sink, takes) = (typed.clone(), open.clone());
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            if let AppCommand::Deliver { to, text, ack } = cmd {
                let _ = ack.send(if takes.load(Ordering::SeqCst) {
                    sink.lock().unwrap().push((to, text));
                    DeliveryResult::accepted()
                } else {
                    DeliveryResult::rejected("orch shows a dialog")
                });
            }
        }
    });
    Fleet { hub: Hub::new(store.clone(), app), store, typed, open }
}

fn new_fleet() -> Fleet {
    fleet(Arc::new(SqliteStore::open_in_memory().unwrap()))
}

fn question(text: &str) -> AskAction {
    AskAction::Open {
        question: text.into(),
        order: "every invoice exports".into(),
        holds: vec![],
        options: vec!["leave them out".into()],
        recommend: Some("leave them out".into()),
    }
}

fn answer(n: u64, text: &str) -> AskAction {
    AskAction::Answer { n, text: text.into() }
}

fn done(n: u64) -> AskAction {
    AskAction::Done { n, settled: Some("left out".into()) }
}

impl Fleet {
    async fn ask(&self, from: PaneId, action: AskAction) -> OpResult {
        self.hub.handle(from, Op::Ask { action }).await
    }

    async fn refused(&self, from: PaneId, action: AskAction) -> String {
        match self.ask(from, action).await {
            OpResult::Error { message } => message,
            other => panic!("must be refused: {other:?}"),
        }
    }

    /// The log's events about asks and pop-ups.
    fn log(&self) -> Vec<FleetEvent> {
        let log = self.store.events_since(0).unwrap().into_iter().map(|(_, e)| e);
        log.filter(|e| e.kind().starts_with("ask-") || e.kind().starts_with("pop-up-")).collect()
    }
}

fn recorded(n: u64) -> OpResult {
    OpResult::Recorded { record_id: format!("ask #{n}") }
}

#[tokio::test]
async fn an_ask_is_answered_by_number_and_closed_by_orch() {
    let f = new_fleet();
    assert_eq!(f.ask(PaneId::Orch, question("keep the old invoices?")).await, recorded(1));
    assert!(f.typed.lock().unwrap().is_empty(), "asking types into nobody");

    let said = f.ask(PaneId::Operator, answer(1, " leave them out ")).await;
    assert!(matches!(said, OpResult::Delivered { accepted: true, .. }), "{said:?}");
    let line = "[fleet · operator] Responded to ask #1: leave them out";
    let typed = f.typed.lock().unwrap().clone();
    assert_eq!(typed.len(), 1);
    assert_eq!((typed[0].0, typed[0].1.trim()), (PaneId::Orch, line));

    assert_eq!(f.ask(PaneId::Orch, done(1)).await, recorded(1));
    let kinds: Vec<_> = f.log().iter().map(FleetEvent::kind).collect();
    assert_eq!(kinds, ["ask-opened", "ask-answered", "ask-done"]);
    assert!(f.refused(PaneId::Operator, answer(1, "wait")).await.contains("already done"));
    assert!(f.refused(PaneId::Orch, done(7)).await.contains("no ask #7"));
}

#[tokio::test]
async fn a_refused_answer_is_logged_and_the_ask_stays_open() {
    let f = new_fleet();
    f.ask(PaneId::Orch, question("keep them?")).await;
    f.open.store(false, Ordering::SeqCst);
    for act in [answer(1, "yes"), AskAction::Dismiss { n: 1 }] {
        let said = f.ask(PaneId::Operator, act).await;
        assert!(matches!(said, OpResult::Delivered { accepted: false, .. }), "{said:?}");
    }
    let log = f.log();
    assert!(matches!(
        &log[1],
        FleetEvent::AskAnswered { n: 1, accepted: false, detail: Some(why), .. } if why.contains("dialog")
    ));
    assert_eq!(log.len(), 2, "a dismissal orch never heard closes nothing");

    f.open.store(true, Ordering::SeqCst);
    f.ask(PaneId::Operator, AskAction::Dismiss { n: 1 }).await;
    assert!(matches!(f.log()[2], FleetEvent::AskDismissed { n: 1, .. }));
    let (_, told) = f.typed.lock().unwrap()[0].clone();
    assert!(told.contains("Dismissed ask #1"), "{told}");
    assert!(f.refused(PaneId::Orch, done(1)).await.contains("dismissed"));
}

/// D-515: a worker's ask goes nowhere, but who asked what is kept.
#[tokio::test]
async fn a_workers_refused_ask_is_logged_by_either_verb() {
    let f = new_fleet();
    let why = f.refused(PaneId::Worker(3), question("which schema?")).await;
    assert!(why.contains("fleet send orch"), "{why}");
    let send = Op::Send { to: PaneId::Operator, text: "which port?".into() };
    assert!(matches!(f.hub.handle(PaneId::Worker(3), send).await, OpResult::Error { .. }));
    let texts: Vec<_> = f
        .log()
        .into_iter()
        .map(|e| match e {
            FleetEvent::AskRefused { from: PaneId::Worker(3), text, .. } => text,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(texts, ["which schema?", "which port?"]);
    assert_eq!(f.ask(PaneId::Orch, question("q")).await, recorded(1), "it took no number");
}

#[tokio::test]
async fn each_act_belongs_to_whoever_may_do_it() {
    let f = new_fleet();
    f.ask(PaneId::Orch, question("keep them?")).await;
    assert!(f.refused(PaneId::Orch, answer(1, "yes")).await.contains("only the operator"));
    assert!(f.refused(PaneId::Worker(2), done(1)).await.contains("only orch"));
    assert!(f.refused(PaneId::Operator, question("me?")).await.contains("only orch asks"));
    let bare = AskAction::Done { n: 1, settled: None };
    assert!(f.refused(PaneId::Orch, bare.clone()).await.contains("what was settled"));
    let holding = AskAction::Open {
        question: "q".into(),
        order: "o".into(),
        holds: vec![9],
        options: vec![],
        recommend: None,
    };
    assert!(f.refused(PaneId::Orch, holding).await.contains("no task 9"));
    assert_eq!(f.ask(PaneId::Operator, bare).await, recorded(1), "the operator may just close it");
}

#[tokio::test]
async fn asks_and_pop_ups_share_one_series_that_a_new_hub_on_the_same_log_carries_on() {
    let f = new_fleet();
    f.ask(PaneId::Orch, question("first?")).await;
    let subject = Some("Bash · git push".to_string());
    let n =
        f.hub.pop_up_opened(PaneId::Worker(1), "claude-code".into(), "permission".into(), subject);
    assert_eq!(n, Ok(2));

    let again = fleet(f.store.clone());
    again.hub.close_left_pop_ups();
    again.hub.close_left_pop_ups();
    let closes = again.log().iter().filter(|e| e.kind() == "pop-up-closed").count();
    assert_eq!(closes, 1, "a pop-up the last run left open is closed once");
    assert_eq!(again.ask(PaneId::Orch, question("second?")).await, recorded(3));
    again.ask(PaneId::Operator, answer(1, "yes")).await;
    assert_eq!(again.ask(PaneId::Orch, done(1)).await, recorded(1), "an old ask still closes");
}

#[tokio::test]
async fn numbers_given_at_once_are_never_the_same() {
    let f = new_fleet();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let hub = f.hub.clone();
            std::thread::spawn(move || {
                hub.pop_up_opened(PaneId::Orch, "codex".into(), "update".into(), None).unwrap()
            })
        })
        .collect();
    let mut got: Vec<u64> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    got.sort();
    assert_eq!(got, (1..=8).collect::<Vec<_>>());
}
