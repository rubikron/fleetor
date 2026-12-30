//! `fleet order` through the hub (WP-42, D-340–D-344).

use fleetor_core::event::FleetEvent;
use fleetor_core::order::{self, OrderStatus, OrderView};
use fleetor_core::pane::PaneId;
use fleetor_core::wire::{Op, OpResult, OrderAction};
use fleetor_core::Store;
use fleetor_db::SqliteStore;
use fleetor_server::order::OrderPaths;
use fleetor_server::{AppCommand, Hub};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

const SMALL: &str = "+++\ncheck = \"cargo test paths_with_spaces\"\n\n[suggest]\nend_state = \"Paths with spaces open.\"\n+++\n";

struct Fixture {
    hub: Arc<Hub>,
    store: Arc<SqliteStore>,
    _app: mpsc::UnboundedReceiver<AppCommand>,
}

fn fixture() -> Fixture {
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let (tx, rx) = mpsc::unbounded_channel();
    Fixture { hub: Hub::new(store.clone(), tx), store, _app: rx }
}

async fn act(f: &Fixture, from: PaneId, action: OrderAction) -> Result<OrderView, String> {
    match f.hub.handle(from, Op::Order { action }).await {
        OpResult::Order { order } => Ok(*order),
        OpResult::Error { message } => Err(message),
        other => panic!("unexpected {other:?}"),
    }
}

fn draft(text: &str) -> OrderAction {
    OrderAction::Draft { text: text.into() }
}

fn intent(purpose: Option<&str>, end_state: Option<&str>) -> OrderAction {
    OrderAction::Intent { purpose: purpose.map(Into::into), end_state: end_state.map(Into::into) }
}

async fn ready(f: &Fixture) {
    act(f, PaneId::Operator, intent(Some("Fix the space crash."), Some("Paths with spaces open.")))
        .await
        .unwrap();
    act(f, PaneId::Orch, draft(SMALL)).await.unwrap();
}

#[tokio::test]
async fn drafts_are_numbered_and_logged() {
    let f = fixture();
    assert_eq!(act(&f, PaneId::Orch, draft(SMALL)).await.unwrap().draft, Some(1));
    let view = act(&f, PaneId::Orch, draft(SMALL)).await.unwrap();
    assert_eq!((view.draft, view.status), (Some(2), OrderStatus::Drafting));
    let drafted = f
        .store
        .events_since(0)
        .unwrap()
        .into_iter()
        .filter(|(_, e)| matches!(e, FleetEvent::OrderDrafted { .. }))
        .count();
    assert_eq!(drafted, 2);
}

#[tokio::test]
async fn only_orch_or_the_operator_drafts() {
    let f = fixture();
    let why = act(&f, PaneId::Worker(2), draft(SMALL)).await.unwrap_err();
    assert!(why.contains("only orch drafts"), "{why}");
}

#[tokio::test]
async fn a_draft_without_a_check_is_refused() {
    let f = fixture();
    let why = act(&f, PaneId::Orch, draft("+++\ntriggers = [\"x\"]\n+++\n")).await.unwrap_err();
    assert!(why.contains("check"), "{why}");
}

#[tokio::test]
async fn a_draft_may_repeat_the_intent_but_not_change_it() {
    let f = fixture();
    act(&f, PaneId::Operator, intent(Some("Fix the crash."), None)).await.unwrap();
    let same = "+++\ncheck = \"t\"\n\n[intent]\npurpose = \"Fix the crash.\"\n+++\n";
    act(&f, PaneId::Orch, draft(same)).await.unwrap();
    let changed = "+++\ncheck = \"t\"\n\n[intent]\npurpose = \"Rewrite it all.\"\n+++\n";
    let why = act(&f, PaneId::Orch, draft(changed)).await.unwrap_err();
    assert!(why.contains("intent.purpose is the operator's"), "{why}");
    let set_end = "+++\ncheck = \"t\"\n\n[intent]\nend_state = \"Done.\"\n+++\n";
    assert!(act(&f, PaneId::Orch, draft(set_end)).await.is_err());
}

#[tokio::test]
async fn operator_acts_are_refused_from_panes() {
    let f = fixture();
    ready(&f).await;
    for pane in [PaneId::Orch, PaneId::Worker(1)] {
        assert!(act(&f, pane, intent(Some("x"), None))
            .await
            .unwrap_err()
            .contains("only the operator"));
        assert!(act(&f, pane, OrderAction::Approve { draft: None })
            .await
            .unwrap_err()
            .contains("only the operator"));
        assert!(act(&f, pane, OrderAction::Shelve)
            .await
            .unwrap_err()
            .contains("only the operator"));
    }
}

#[tokio::test]
async fn approve_needs_a_complete_current_draft() {
    let f = fixture();
    let none = act(&f, PaneId::Operator, OrderAction::Approve { draft: None }).await.unwrap_err();
    assert!(none.contains("no draft"), "{none}");

    act(&f, PaneId::Orch, draft(SMALL)).await.unwrap();
    let missing =
        act(&f, PaneId::Operator, OrderAction::Approve { draft: Some(1) }).await.unwrap_err();
    assert!(missing.contains("purpose, end state"), "{missing}");

    act(&f, PaneId::Operator, intent(Some("Fix it."), Some("It works."))).await.unwrap();
    act(&f, PaneId::Orch, draft(SMALL)).await.unwrap();
    let stale =
        act(&f, PaneId::Operator, OrderAction::Approve { draft: Some(1) }).await.unwrap_err();
    assert!(stale.contains("latest is 2"), "{stale}");

    let view = act(&f, PaneId::Operator, OrderAction::Approve { draft: Some(2) }).await.unwrap();
    assert_eq!(view.status, OrderStatus::Approved);
    assert_eq!(view.approved.map(|a| a.draft), Some(2));
    let approved = f.store.events_since(0).unwrap().into_iter().any(|(_, e)| {
        matches!(e, FleetEvent::OrderApproved { draft: 2, from: PaneId::Operator, .. })
    });
    assert!(approved);
}

#[tokio::test]
async fn an_approved_order_takes_no_drafts_or_second_approval() {
    let f = fixture();
    ready(&f).await;
    act(&f, PaneId::Operator, OrderAction::Approve { draft: None }).await.unwrap();
    assert!(act(&f, PaneId::Orch, draft(SMALL)).await.unwrap_err().contains("amendment"));
    assert!(act(&f, PaneId::Operator, OrderAction::Approve { draft: None })
        .await
        .unwrap_err()
        .contains("already approved"));
}

#[tokio::test]
async fn shelve_closes_the_goal_once() {
    let f = fixture();
    ready(&f).await;
    assert_eq!(
        act(&f, PaneId::Operator, OrderAction::Shelve).await.unwrap().status,
        OrderStatus::Shelved
    );
    assert!(act(&f, PaneId::Operator, OrderAction::Shelve).await.is_err());
    assert!(act(&f, PaneId::Orch, draft(SMALL)).await.unwrap_err().contains("shelved"));
}

#[tokio::test]
async fn any_pane_can_read_the_order() {
    let f = fixture();
    ready(&f).await;
    let view = act(&f, PaneId::Worker(3), OrderAction::Show).await.unwrap();
    assert_eq!(view.body.check.as_deref(), Some("cargo test paths_with_spaces"));
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fleetor-order-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test]
async fn order_md_is_regenerated_private_and_reads_back_as_a_draft() {
    let dir = temp_dir("file");
    let standing = dir.join("standing-orders.json");
    std::fs::write(
        &standing,
        r#"{"orders":[{"id":"so-1","text":"Lint first.","check":"npm run lint","from_run":"r1","at":1},
                     {"id":"so-2","text":"Old rule.","from_run":"r0","at":0,"retired_at":5}]}"#,
    )
    .unwrap();
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let (tx, _rx) = mpsc::unbounded_channel();
    let file = dir.join("order.md");
    let hub =
        Hub::new(store, tx).with_order(OrderPaths { file: file.clone(), standing: Some(standing) });
    let f = Fixture {
        hub,
        store: Arc::new(SqliteStore::open_in_memory().unwrap()),
        _app: mpsc::unbounded_channel().1,
    };

    ready(&f).await;
    let view = act(&f, PaneId::Orch, OrderAction::Show).await.unwrap();
    assert_eq!(view.standing_orders.len(), 1);
    assert_eq!(view.standing_orders[0].text, "Lint first.");

    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    let parsed = order::parse_draft(&text).unwrap();
    assert_eq!(parsed.body, view.body);
    // Orch drafting `fleet order show`'s output back unchanged is accepted.
    act(&f, PaneId::Orch, draft(&text)).await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

fn amend(seats: &[PaneId], note: &str, check: &str) -> OrderAction {
    OrderAction::Amend {
        seats: seats.to_vec(),
        note: note.into(),
        text: format!("+++\ncheck = \"{check}\"\n+++\n"),
    }
}

async fn approved(f: &Fixture) {
    ready(f).await;
    act(f, PaneId::Operator, OrderAction::Approve { draft: None }).await.unwrap();
}

#[tokio::test]
async fn amendments_need_an_approved_order_orch_seats_and_a_change() {
    let f = fixture();
    ready(&f).await;
    let early = act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "why", "new")).await.unwrap_err();
    assert!(early.contains("redraft"), "{early}");
    act(&f, PaneId::Operator, OrderAction::Approve { draft: None }).await.unwrap();
    assert!(act(&f, PaneId::Worker(2), amend(&[PaneId::Worker(2)], "why", "new"))
        .await
        .unwrap_err()
        .contains("only orch"));
    assert!(act(&f, PaneId::Orch, amend(&[], "why", "new")).await.unwrap_err().contains("--seats"));
    let unchanged = OrderAction::Amend {
        seats: vec![PaneId::Worker(2)],
        note: "why".into(),
        text: SMALL.into(),
    };
    let same = act(&f, PaneId::Orch, unchanged).await;
    assert!(same.unwrap_err().contains("changes nothing"));
}

#[tokio::test]
async fn an_amendment_waits_and_accept_applies_it() {
    let f = fixture();
    approved(&f).await;
    let view =
        act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "split block", "a1")).await.unwrap();
    assert_eq!(view.amendments[0].n, 1);
    assert_eq!(
        view.body.check.as_deref(),
        Some("cargo test paths_with_spaces"),
        "pending changes nothing"
    );

    let view =
        act(&f, PaneId::Orch, amend(&[PaneId::Worker(3)], "better split", "a2")).await.unwrap();
    assert_eq!(view.amendments[0].status, fleetor_core::order::AmendmentStatus::Withdrawn);
    let stale =
        act(&f, PaneId::Operator, OrderAction::Decide { n: 1, accept: true }).await.unwrap_err();
    assert!(stale.contains("amendment 2 is"), "{stale}");
    assert!(act(&f, PaneId::Orch, OrderAction::Decide { n: 2, accept: true })
        .await
        .unwrap_err()
        .contains("only the operator"));

    let view = act(&f, PaneId::Operator, OrderAction::Decide { n: 2, accept: true }).await.unwrap();
    assert_eq!(view.body.check.as_deref(), Some("a2"));
    assert!(act(&f, PaneId::Operator, OrderAction::Decide { n: 2, accept: false }).await.is_err());
}

#[tokio::test]
async fn a_rejected_amendment_leaves_the_order() {
    let f = fixture();
    approved(&f).await;
    act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "why", "a1")).await.unwrap();
    let view =
        act(&f, PaneId::Operator, OrderAction::Decide { n: 1, accept: false }).await.unwrap();
    assert_eq!(view.body.check.as_deref(), Some("cargo test paths_with_spaces"));
}

#[tokio::test]
async fn the_operators_intent_edit_after_approval_is_their_own_amendment() {
    let f = fixture();
    approved(&f).await;
    let view = act(&f, PaneId::Operator, intent(None, Some("Paths with spaces and tabs open.")))
        .await
        .unwrap();
    assert_eq!(view.intent.end_state.as_deref(), Some("Paths with spaces and tabs open."));
    assert_eq!(view.amendments[0].from, "operator");
    assert_eq!(view.amendments[0].status, fleetor_core::order::AmendmentStatus::Accepted);
}

fn drained(rx: &mut mpsc::UnboundedReceiver<AppCommand>) -> Vec<String> {
    let mut out = Vec::new();
    while let Ok(cmd) = rx.try_recv() {
        out.push(match cmd {
            AppCommand::RaiseNeedsYou { item } => format!("raise {}", item.key),
            AppCommand::WithdrawNeedsYou { key } => format!("withdraw {key}"),
            _ => "other".into(),
        });
    }
    out
}

#[tokio::test]
async fn a_pending_amendment_is_a_needs_you_item_until_superseded_or_decided() {
    let mut f = fixture();
    approved(&f).await;
    assert!(drained(&mut f._app).is_empty(), "drafting and approval raise nothing");

    act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "split", "a1")).await.unwrap();
    assert_eq!(drained(&mut f._app), ["raise amend:1"]);
    act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "better", "a2")).await.unwrap();
    assert_eq!(drained(&mut f._app), ["withdraw amend:1", "raise amend:2"]);
    act(&f, PaneId::Operator, OrderAction::Decide { n: 2, accept: true }).await.unwrap();
    assert_eq!(drained(&mut f._app), ["withdraw amend:2"]);

    act(&f, PaneId::Operator, intent(None, Some("Also tabs."))).await.unwrap();
    assert!(drained(&mut f._app).is_empty(), "the operator's own amendment waits on nobody");
    act(&f, PaneId::Orch, OrderAction::Show).await.unwrap();
    act(&f, PaneId::Orch, amend(&[PaneId::Worker(3)], "more", "a4")).await.unwrap();
    drained(&mut f._app);
    act(&f, PaneId::Operator, OrderAction::Shelve).await.unwrap();
    assert_eq!(drained(&mut f._app), ["withdraw amend:4"]);
}

#[tokio::test]
async fn a_reopened_log_gets_its_order_md_at_start() {
    let dir = temp_dir("reopen");
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let (tx, _rx) = mpsc::unbounded_channel();
    let first = Fixture {
        hub: Hub::new(store.clone(), tx.clone()),
        store: store.clone(),
        _app: mpsc::unbounded_channel().1,
    };
    approved(&first).await;

    let file = dir.join("order.md");
    assert!(!file.exists());
    let _reopened =
        Hub::new(store.clone(), tx).with_order(OrderPaths { file: file.clone(), standing: None });
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("approved"), "{text}");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);

    let empty = temp_dir("fresh").join("order.md");
    let (tx2, _rx2) = mpsc::unbounded_channel();
    let _fresh = Hub::new(Arc::new(SqliteStore::open_in_memory().unwrap()), tx2)
        .with_order(OrderPaths { file: empty.clone(), standing: None });
    assert!(!empty.exists(), "a run with no order writes no file");
    let _ = std::fs::remove_dir_all(&dir);
}

fn edit(view: &OrderView, from: &str, to: &str) -> OrderAction {
    assert!(view.page.contains(from), "{from} is not in\n{}", view.page);
    OrderAction::Edit { revision: view.revision, text: view.page.replacen(from, to, 1) }
}

async fn page(f: &Fixture) -> OrderView {
    act(f, PaneId::Operator, OrderAction::Show).await.unwrap()
}

fn events(f: &Fixture) -> usize {
    f.store.events_since(0).unwrap().len()
}

const CHECK: &str = "`cargo test paths_with_spaces`";

#[tokio::test]
async fn an_operator_edit_is_a_draft_and_an_intent_and_keeps_the_suggestion() {
    let f = fixture();
    ready(&f).await;
    let before = page(&f).await;
    let same = OrderAction::Edit { revision: before.revision, text: before.page.clone() };
    assert_eq!(act(&f, PaneId::Operator, same).await.unwrap().revision, before.revision);
    assert_eq!(events(&f), 2, "an untouched page records nothing");

    let view = act(&f, PaneId::Operator, edit(&before, CHECK, "cargo test spaces")).await.unwrap();
    assert_eq!((view.draft, view.body.check.as_deref()), (Some(2), Some("cargo test spaces")));
    assert_eq!(view.body.suggested_end_state.as_deref(), Some("Paths with spaces open."));
    assert!(view.page.contains("`cargo test spaces`"));
    assert_eq!(events(&f), 3, "the intent did not change");

    let next = edit(&view, "# Fix the space crash.", "# Fix it.");
    let view = act(&f, PaneId::Operator, next).await.unwrap();
    assert_eq!((view.draft, view.intent.purpose.as_deref()), (Some(2), Some("Fix it.")));

    let both = view.page.replace("# Fix it.", "# Fix both.").replace("`cargo test spaces`", "t");
    let both = OrderAction::Edit { revision: view.revision, text: both };
    let view = act(&f, PaneId::Operator, both).await.unwrap();
    assert_eq!((view.draft, view.intent.purpose.as_deref()), (Some(3), Some("Fix both.")));
    assert_eq!(view.body.check.as_deref(), Some("t"));
}

#[tokio::test]
async fn an_edit_may_leave_the_check_out_until_approval_and_clear_the_intent() {
    let f = fixture();
    ready(&f).await;
    let before = page(&f).await;
    let view = act(&f, PaneId::Operator, edit(&before, CHECK, "")).await.unwrap();
    assert_eq!(view.body.check, None);
    let approve = OrderAction::Approve { draft: view.draft };
    assert!(act(&f, PaneId::Operator, approve).await.unwrap_err().contains("set the check"));
    let gone = edit(&view, "# Fix the space crash.", "# ");
    assert_eq!(act(&f, PaneId::Operator, gone).await.unwrap().intent.purpose, None);
}

#[tokio::test]
async fn an_edit_is_refused_from_a_pane_when_stale_shelved_or_unreadable() {
    let f = fixture();
    ready(&f).await;
    let before = page(&f).await;
    for pane in [PaneId::Orch, PaneId::Worker(1)] {
        let why = act(&f, pane, edit(&before, CHECK, "x")).await.unwrap_err();
        assert!(why.contains("only the operator"), "{why}");
        assert_eq!(act(&f, pane, OrderAction::Show).await.unwrap().page, "", "panes get no page");
    }
    let why = act(&f, PaneId::Operator, edit(&before, "## Blocks", "## Block")).await.unwrap_err();
    assert!(why.starts_with("line ") && why.contains("`## Block`"), "{why}");
    let split = edit(&before, "## Predicted result\n\n", "## Predicted result\n\n\\## Later");
    let why = act(&f, PaneId::Operator, split).await.unwrap_err();
    assert!(why.contains("Use `###`"), "{why}");

    act(&f, PaneId::Orch, draft(SMALL)).await.unwrap();
    let count = events(&f);
    let why = act(&f, PaneId::Operator, edit(&before, CHECK, "x")).await.unwrap_err();
    assert!(why.contains("changed since"), "{why}");
    assert_eq!(events(&f), count, "a refusal records nothing");

    act(&f, PaneId::Operator, OrderAction::Shelve).await.unwrap();
    let shelved = page(&f).await;
    let why = act(&f, PaneId::Operator, edit(&shelved, CHECK, "x")).await.unwrap_err();
    assert!(why.contains("shelved"), "{why}");
}

#[tokio::test]
async fn after_approval_an_edit_is_the_operators_amendment_accepted_at_once() {
    let f = fixture();
    approved(&f).await;
    let before = page(&f).await;
    let check = edit(&before, CHECK, "`cargo test -q`");
    let view = act(&f, PaneId::Operator, check).await.unwrap();
    assert_eq!((view.status, view.draft), (OrderStatus::Approved, Some(1)));
    assert_eq!(view.body.check.as_deref(), Some("cargo test -q"));
    let a = &view.amendments[0];
    assert_eq!((a.n, a.from.as_str(), a.status), (1, "operator", order::AmendmentStatus::Accepted));
    assert_eq!(a.note, "The operator changed the check.");
    assert_eq!(a.intent, None);

    let both =
        view.page.replace("`cargo test -q`", "`t`").replace("# Fix the space crash.", "# Fix it.");
    let both = OrderAction::Edit { revision: view.revision, text: both };
    let view = act(&f, PaneId::Operator, both).await.unwrap();
    assert_eq!(view.amendments[1].note, "The operator changed the purpose and check.");
    assert_eq!(view.intent.end_state.as_deref(), Some("Paths with spaces open."));

    act(&f, PaneId::Orch, OrderAction::Show).await.unwrap();
    act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "why", "new")).await.unwrap();
    let waiting = page(&f).await;
    let why = act(&f, PaneId::Operator, edit(&waiting, "`t`", "x")).await.unwrap_err();
    assert!(why.contains("amendment 3 first"), "{why}");
}

#[tokio::test]
async fn orch_reads_the_operators_edit_before_it_writes_over_it() {
    let f = fixture();
    ready(&f).await;
    act(&f, PaneId::Orch, draft(SMALL)).await.unwrap();
    let before = page(&f).await;
    act(&f, PaneId::Operator, edit(&before, CHECK, "mine")).await.unwrap();

    act(&f, PaneId::Worker(1), OrderAction::Show).await.unwrap();
    for _ in 0..2 {
        let why = act(&f, PaneId::Orch, draft(SMALL)).await.unwrap_err();
        assert!(why.contains("fleet order show") && why.contains("keep the operator's"), "{why}");
    }
    assert_eq!(page(&f).await.body.check.as_deref(), Some("mine"));
    act(&f, PaneId::Orch, OrderAction::Show).await.unwrap();
    act(&f, PaneId::Orch, draft(SMALL)).await.unwrap();
    act(&f, PaneId::Orch, draft(SMALL)).await.unwrap();

    act(&f, PaneId::Operator, OrderAction::Approve { draft: None }).await.unwrap();
    act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "why", "a")).await.unwrap();
    act(&f, PaneId::Operator, OrderAction::Decide { n: 1, accept: true }).await.unwrap();
    act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "why", "b")).await.unwrap();
    act(&f, PaneId::Operator, OrderAction::Decide { n: 2, accept: false }).await.unwrap();
    let now = page(&f).await;
    act(&f, PaneId::Operator, edit(&now, "`a`", "mine again")).await.unwrap();
    let why = act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "why", "c")).await.unwrap_err();
    assert!(why.contains("fleet order show"), "{why}");
    act(&f, PaneId::Orch, OrderAction::Show).await.unwrap();
    act(&f, PaneId::Orch, amend(&[PaneId::Worker(2)], "why", "c")).await.unwrap();
}

/// What a page can hold, orch's file holds too: an operator's edit never breaks the
/// draft orch sends back.
#[tokio::test]
async fn an_edited_order_reads_back_from_the_agents_file() {
    let f = fixture();
    ready(&f).await;
    let before = page(&f).await;
    let text = before
        .page
        .replace("## Situation\n\n", "## Situation\n\n# One\n\n- [x] a\n\n### Two\n+++")
        .replace("## Blocks\n\n1. ", "## Blocks\n\n1. Rows\n   and more\n   - Kill: stop");
    let edited = OrderAction::Edit { revision: before.revision, text };
    let view = act(&f, PaneId::Operator, edited).await.unwrap();
    assert_eq!(view.body.blocks[0].outcome, "Rows\nand more");
    assert_eq!(order::parse_draft(&order::render(&view)).unwrap().body, view.body);
}

/// An app whose worker-1 runs claude-code/opus; codex is at its limit when `limited`.
fn fixture_with_app(limited: bool) -> (Fixture, Arc<std::sync::Mutex<Vec<String>>>) {
    use fleetor_core::seats::{HarnessOption, RunningSeat, SeatOptions};
    let harness = |name: &str, model: &str, at_limit| HarnessOption {
        harness: name.into(),
        models: vec![model.into()],
        at_limit,
        record: vec![],
    };
    let options = SeatOptions {
        harnesses: vec![harness("claude-code", "opus", false), harness("codex", "gpt-5", limited)],
        workers: vec![RunningSeat {
            pane: PaneId::Worker(1),
            run: "claude-code/opus".parse().unwrap(),
            at_limit: None,
        }],
    };
    let store = Arc::new(SqliteStore::open_in_memory().unwrap());
    let (tx, mut rx) = mpsc::unbounded_channel();
    let started = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = started.clone();
    tokio::spawn(async move {
        while let Some(command) = rx.recv().await {
            match command {
                AppCommand::SeatOptions { ack } => drop(ack.send(options.clone())),
                AppCommand::AddSeats { picks, ack } => {
                    seen.lock().unwrap().extend(picks.iter().map(ToString::to_string));
                    let added = (2..).zip(picks).map(|(slot, p)| fleetor_server::AddedSeat {
                        pane: PaneId::Worker(slot),
                        harness: p.harness,
                        model: p.model,
                    });
                    let _ = ack.send(Ok(added.collect()));
                }
                AppCommand::RaiseNeedsYou { item } => panic!("approval asks nothing: {item:?}"),
                _ => {}
            }
        }
    });
    let (_, unused) = mpsc::unbounded_channel();
    (Fixture { hub: Hub::new(store.clone(), tx), store, _app: unused }, started)
}

fn with_workers(runs: &[&str]) -> OrderAction {
    let workers: String =
        runs.iter().map(|r| format!("\n[[workers]]\nrun = \"{r}\"\nwhy = \"fits\"\n")).collect();
    draft(&format!("+++\ncheck = \"cargo test\"\n{workers}+++\n"))
}

/// D-507: Approve starts the listed workers that are not running yet, and says who and why.
#[tokio::test]
async fn approving_starts_the_workers_the_order_adds() {
    let (f, started) = fixture_with_app(false);
    ready(&f).await;
    act(&f, PaneId::Orch, with_workers(&["claude-code/opus", "codex/gpt-5"])).await.unwrap();
    assert!(started.lock().unwrap().is_empty(), "a draft starts nobody");
    act(&f, PaneId::Operator, OrderAction::Approve { draft: None }).await.unwrap();
    assert_eq!(*started.lock().unwrap(), ["codex/gpt-5"]);
    let added = f.store.events_since(0).unwrap().into_iter().find_map(|(_, e)| match e {
        FleetEvent::SeatAdded { pane, requested_by, reason, .. } => {
            Some((pane, requested_by, reason))
        }
        _ => None,
    });
    assert_eq!(added, Some((PaneId::Worker(2), PaneId::Operator, "fits".into())));

    let more = with_workers(&["claude-code/opus", "codex/gpt-5", "codex/gpt-5"]);
    let OrderAction::Draft { text } = more else { unreachable!() };
    let amend = OrderAction::Amend { seats: vec![PaneId::Orch], note: "more".into(), text };
    let why = act(&f, PaneId::Orch, amend).await.unwrap_err();
    assert!(why.contains("fleet seat add"), "{why}");
}

#[tokio::test]
async fn an_order_lists_only_workers_that_can_run_here() {
    let (f, started) = fixture_with_app(true);
    ready(&f).await;
    for (runs, says) in [
        (&["codex/gpt-5"][..], "worker-1 already runs claude-code/opus"),
        (&["claude-code/opus", "claude-code/gpt-9"], "no model `gpt-9`"),
        (&["claude-code/opus", "codex/gpt-5"], "usage limit"),
    ] {
        let why = act(&f, PaneId::Orch, with_workers(runs)).await.unwrap_err();
        assert!(why.contains(says), "{why}");
    }
    // The operator may type a harness that is at its limit; Approve is what refuses it.
    let page = act(&f, PaneId::Operator, OrderAction::Show).await.unwrap();
    let edited =
        edit(&page, "## Workers\n\n1. ", "## Workers\n\n1. claude-code/opus\n2. codex/gpt-5");
    act(&f, PaneId::Operator, edited).await.unwrap();
    let why = act(&f, PaneId::Operator, OrderAction::Approve { draft: None }).await.unwrap_err();
    assert!(why.contains("usage limit"), "{why}");
    let view = act(&f, PaneId::Operator, OrderAction::Show).await.unwrap();
    assert_eq!(view.status, OrderStatus::Drafting, "a refused approval approves nothing");
    assert!(started.lock().unwrap().is_empty());
}
