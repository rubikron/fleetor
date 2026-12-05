//! **Every seat runs on the login the operator already has, and FLEETOR holds no
//! copy of it** (D-118, D-225, D-226). Panes reach the operator's own store by
//! link; nothing here touches a real credential.

mod common;

use common::Bench;
use fleetor_core::pane::PaneId;
use fleetor_shell::placement::{harness, PaneSpec};

fn claude_code() -> &'static str {
    harness::claude_code().spec().name
}

fn codex() -> &'static str {
    fleetor_shell::placement::codex::codex().spec().name
}

fn env_on(command: &portable_pty::CommandBuilder, name: &str) -> Option<String> {
    command.get_env(name).map(|v| v.to_string_lossy().to_string())
}

fn operator_home(bench: &Bench) -> std::path::PathBuf {
    bench.host.operator_home.clone().expect("the bench has an operator HOME")
}

#[test]
fn a_claude_code_worker_reaches_the_operators_keychain_and_holds_no_copy() {
    let mut bench = Bench::new("plan-seat-cc");
    bench.operator_logs_in(claude_code());

    let placed = bench.place(PaneSpec::worker(1, harness::claude_code()));

    let link = bench.layout.worker_home(1).join("Library").join("Keychains");
    assert_eq!(
        std::fs::read_link(&link).ok(),
        Some(operator_home(&bench).join("Library").join("Keychains")),
        "the worker's private HOME does not link to the operator's keychains, so it spawns logged out",
    );
    assert_eq!(
        env_on(&placed.command, "CLAUDE_SECURESTORAGE_CONFIG_DIR").as_deref(),
        Some(""),
        "without the empty namespace the worker looks in a keychain entry nobody wrote",
    );
    assert!(!bench.config_dir(PaneId::Worker(1)).join(".credentials.json").exists());
    assert_eq!(env_on(&placed.command, "ANTHROPIC_BASE_URL"), None);
    assert_eq!(env_on(&placed.command, "ANTHROPIC_AUTH_TOKEN"), None);
}

#[test]
fn a_copy_left_by_an_older_run_is_removed() {
    let mut bench = Bench::new("plan-seat-stale");
    bench.operator_logs_in(claude_code());
    let stale = bench.config_dir(PaneId::Worker(1)).join(".credentials.json");
    std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
    std::fs::write(&stale, "{}").unwrap();

    bench.place(PaneSpec::worker(1, harness::claude_code()));

    assert!(!stale.exists(), "a copied login from an older run survived the re-seed (D-225)");
}

#[test]
fn every_codex_pane_links_auth_json_to_the_operators() {
    let mut bench = Bench::new("plan-seat-codex");
    bench.operator_logs_in(codex());
    let target = operator_home(&bench).join(".codex").join("auth.json");

    let stale = bench.config_dir(PaneId::Worker(1)).join("auth.json");
    std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
    std::fs::write(&stale, "{}").unwrap();

    bench.place(PaneSpec::worker(1, fleetor_shell::placement::codex::codex()));
    bench.place(PaneSpec::orch(fleetor_shell::placement::codex::codex()));

    for pane in [PaneId::Worker(1), PaneId::Orch] {
        let auth = bench.config_dir(pane).join("auth.json");
        assert_eq!(
            std::fs::read_link(&auth).ok(),
            Some(target.clone()),
            "{pane}'s auth.json is not a link to the operator's, so a refresh would fork the login",
        );
    }
}

/// The audit's scenario: a worker redirects its own `Library` at the operator's.
/// The next placement must refuse, and the operator's keychains must survive.
#[test]
fn a_redirected_worker_home_never_touches_the_operators_keychains() {
    let mut bench = Bench::new("plan-seat-redirect");
    bench.operator_logs_in(claude_code());
    let keychains = operator_home(&bench).join("Library").join("Keychains");
    std::fs::write(keychains.join("login.keychain-db"), "keep").unwrap();

    let home = bench.layout.worker_home(1);
    std::fs::create_dir_all(&home).unwrap();
    std::os::unix::fs::symlink(operator_home(&bench).join("Library"), home.join("Library"))
        .unwrap();

    let refused = bench.try_place(PaneSpec::worker(1, harness::claude_code()));
    assert!(refused.is_err(), "a redirected Library was followed");
    assert!(keychains.join("login.keychain-db").is_file(), "the operator's keychains were deleted");
}

#[test]
fn a_codex_config_dir_redirected_at_the_operators_is_refused() {
    let mut bench = Bench::new("plan-seat-codex-redirect");
    bench.operator_logs_in(codex());
    let real = operator_home(&bench).join(".codex");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("auth.json"), "keep").unwrap();

    let dir = bench.config_dir(PaneId::Worker(1));
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&real, &dir).unwrap();

    let refused = bench.try_place(PaneSpec::worker(1, fleetor_shell::placement::codex::codex()));
    assert!(refused.is_err(), "a redirected config dir was seeded into");
    assert_eq!(std::fs::read_to_string(real.join("auth.json")).unwrap(), "keep");
}

#[test]
fn a_claude_config_dir_redirected_at_the_operators_is_refused() {
    let mut bench = Bench::new("plan-seat-cc-redirect");
    bench.operator_logs_in(claude_code());
    let real = operator_home(&bench).join(".claude");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join(".credentials.json"), "keep").unwrap();

    let dir = bench.config_dir(PaneId::Worker(1));
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&real, &dir).unwrap();

    assert!(bench.try_place(PaneSpec::worker(1, harness::claude_code())).is_err());
    assert_eq!(std::fs::read_to_string(real.join(".credentials.json")).unwrap(), "keep");
}

#[test]
fn a_slot_reused_by_an_unlinked_harness_loses_the_keychains_link() {
    let mut bench = Bench::new("plan-seat-slot-reuse");
    bench.operator_logs_in(claude_code());
    bench.operator_logs_in(codex());
    bench.place(PaneSpec::worker(1, harness::claude_code()));

    bench.place(PaneSpec::worker(1, fleetor_shell::placement::codex::codex()));

    let link = bench.layout.worker_home(1).join("Library").join("Keychains");
    assert!(
        std::fs::symlink_metadata(&link).is_err(),
        "a codex worker kept the operator's keychains"
    );
}

#[test]
fn a_worker_seat_with_no_login_refuses_and_points_at_the_operators_terminal() {
    let mut bench = Bench::new("plan-seat-no-login");
    bench.host.operator_logins.clear();

    let refused = bench
        .try_place(PaneSpec::worker(1, harness::claude_code()))
        .expect_err("a worker seat with no login must not place");

    assert!(refused.contains("claude"), "the refusal does not name the login command:\n{refused}");
    assert!(
        refused.contains("your own terminal"),
        "the refusal does not say where to log in:\n{refused}"
    );
}

#[test]
fn a_stand_in_worker_gets_no_link_and_needs_no_login() {
    let mut bench = Bench::new("plan-seat-stand-in");
    bench.host.pane_program = Some("/bin/cat".into());
    bench.host.operator_logins.clear();

    bench.place(PaneSpec::worker(1, harness::claude_code()));

    let link = bench.layout.worker_home(1).join("Library").join("Keychains");
    assert!(
        std::fs::symlink_metadata(&link).is_err(),
        "a stand-in pane was linked to the operator's keychains"
    );
}

#[test]
fn the_orchestrator_gains_no_planted_credential() {
    let mut bench = Bench::new("plan-seat-orch");
    bench.operator_logs_in(claude_code());

    bench.place(PaneSpec::orch(harness::claude_code()));

    assert!(!bench.config_dir(PaneId::Orch).join(".credentials.json").exists());
}

/// **A plan seat names no model, and FLEETOR asserts no context window on it**
/// (C80) — the bug this test exists for, reported from a running fleet.
///
/// FLEETOR asserts nothing about a provider it does not own, and on a worker seat
/// the provider is the vendor's.
#[test]
fn a_plan_seat_is_told_no_model_and_no_window() {
    let mut bench = Bench::new("plan-seat-model");
    bench.operator_logs_in(claude_code());

    let placed = bench.place(PaneSpec::worker(1, harness::claude_code()));

    assert_eq!(
        env_on(&placed.command, "ANTHROPIC_MODEL"),
        None,
        "a plan seat carries the fleet's model. Its provider is the vendor's own, which has \
         never heard of that name — and the gate promised the vendor's default",
    );
    assert_eq!(
        env_on(&placed.command, "CLAUDE_CODE_MAX_CONTEXT_TOKENS"),
        None,
        "a plan seat is told the fleet model's context window. It is running a different \
         model on a different provider, so this makes it compact early against a number \
         that is not its own (WP-02)",
    );
    assert_eq!(
        placed.model, None,
        "the placement reports a model for a seat that was given none, so the rail and the \
         gauge describe a pane that does not exist",
    );
}
