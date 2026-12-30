//! Placing a pane, driven entirely through the seam (WP-21, ticket 02).
//!
//! **Every test here runs against a scratch directory**, which is the whole point
//! of the module and the thing the old bring-up sequence made impossible: it
//! bottomed out in functions that read the operator's real `$HOME` at call time
//! and took no argument, so it could only ever be run against the operator's own
//! installation. Nothing in this file sets an environment variable, and nothing in
//! it touches `~/.fleetor` — the layout and the host both arrive as values.
//!
//! These assert what a *caller* can observe — the notices that came back, the
//! files that were written, the command that will be run — and never reach past
//! the interface to check how placement arranged its own work. The one place a
//! test reads an installed artifact rather than a return value is the guardrail's
//! `settings.json`, and that is deliberate: the roots are a fact about the file
//! the pane's Claude Code will actually load, not about a `Vec` placement held
//! briefly in memory.

use std::path::{Path, PathBuf};

use fleetor_core::event::NoticeLevel;
use fleetor_core::pane::PaneId;
use fleetor_shell::placement::harness::claude_code;
use fleetor_shell::placement::{self, Host, Layout, PaneSpec};
use fleetor_shell::prompts::PaneContext;

/// The whole-installation fixture, shared with `tests/write_guardrail.rs` rather
/// than retyped in both.
mod common;

/// A scratch root nothing else in the suite shares, holding a layout and a target
/// side by side. Both are handed to `place`, so between them they are the whole of
/// what a placement is allowed to touch.
struct Scratch {
    root: PathBuf,
    layout: Layout,
    target: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "fleetor-placement-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let target = root.join("repo");
        std::fs::create_dir_all(&target).unwrap();
        Self { layout: Layout::under(root.join("state")), root, target }
    }

    /// A scratch outside the temp dirs, which every profile may write: under
    /// `FLEETOR_TEST_ROOT`, else HOME.
    fn outside_temp(tag: &str) -> Self {
        let base = std::env::var_os("FLEETOR_TEST_ROOT").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap()).join(".fleetor-test")
        });
        let root = base.join(format!("sbx-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let target = root.join("repo");
        std::fs::create_dir_all(&target).unwrap();
        Self { layout: Layout::under(root.join("state")), root, target }
    }

    /// orch's cwd: its own checkout in the fleet's clone (D-362).
    fn orch_cwd(&self) -> PathBuf {
        self.layout.orch_worktree(
            &self.target,
            &fleetor_shell::placement::SessionsId::new(
                fleetor_shell::placement::UNASSIGNED_SESSIONS,
            ),
        )
    }

    /// The shell command Claude Code will run for every matched tool call, read
    /// out of the `settings.json` placement just wrote for this pane.
    fn hook_command(&self, pane: PaneId) -> String {
        let settings = self
            .layout
            .pane_config(
                &fleetor_shell::placement::SessionsId::new(
                    fleetor_shell::placement::UNASSIGNED_SESSIONS,
                ),
                pane,
            )
            .join("settings.json");
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        value["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .expect("the hook command Claude Code will run")
            .to_string()
    }

    /// Every `--root` the installed hook was given, in order.
    fn guardrail_roots(&self, pane: PaneId) -> Vec<String> {
        let command = self.hook_command(pane);
        let parts: Vec<&str> = command.split(' ').collect();
        parts
            .windows(2)
            .filter(|w| w[0] == "--root")
            .map(|w| w[1].trim_matches('\'').to_string())
            .collect()
    }
}

impl Scratch {
    /// A second target beside the first, for the target-switch case.
    fn other_target(&self, name: &str) -> PathBuf {
        let dir = self.root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Make `dir` a real repository with one commit — what `git worktree add` needs
/// before it will succeed.
///
/// **Shelling out to git is in keeping**: this suite already spawns real ptys and
/// runs the real guardrail hook through a real shell, and the worker's successful
/// path *is* a `git worktree add`. Faking it would prove nothing about the branch
/// that actually runs. Identity and signing are pinned per-command so the result
/// does not depend on the machine's own git configuration.
fn init_repo(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("README.md"), "scratch\n").unwrap();
    run_git(dir, &["init", "-q", "-b", "main"]);
    run_git(dir, &["add", "-A"]);
    run_git(dir, &["commit", "-q", "-m", "first"]);
}

/// One git command that must succeed, with the machine's own identity, signing and
/// hooks deliberately out of the way.
fn run_git(dir: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=scratch@fleetor.test"])
        .args(["-c", "user.name=Scratch"])
        .args(["-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git must be on PATH for the worktree tests");
    assert!(
        output.status.success(),
        "git {args:?} in {} failed: {}",
        dir.display(),
        String::from_utf8_lossy(&output.stderr),
    );
}

/// Every branch in `repo`, by short name.
fn branches(repo: &Path) -> Vec<String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["branch", "--list", "--format=%(refname:short)"])
        .output()
        .expect("git must be on PATH for the worktree tests");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// A host a worker can actually be placed against: a `fleet` binary and a Claude
/// Code login.
///
/// Everything else stays bare — **no toolchain**, which is the machine the
/// absent-settings test is about, and no stand-in program, so the command really is
/// the `claude` one production builds.
fn host_for_worker(fleet_bin: &Path) -> Host {
    Host {
        fleet_bin: Some(fleet_bin.to_path_buf()),
        operator_logins: vec![(claude_code().spec().name, placement::OperatorLogin::new())],
        operator_home: Some(fleet_bin.with_file_name("operator-home")),
        ..Host::bare()
    }
}

/// What `place` put in the command's environment, as an owned string.
fn env_on(command: &portable_pty::CommandBuilder, key: &str) -> Option<String> {
    command.get_env(key).map(|v| v.to_string_lossy().to_string())
}

/// Every file and directory under `dir`, as paths relative to it.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            found.push(path.strip_prefix(dir).unwrap().to_path_buf());
            if path.is_dir() {
                stack.push(path);
            }
        }
    }
    found.sort();
    found
}

/// A host with a `fleet` binary on it, so the missing-binary warning is out of the
/// way for the tests that are not about it. Everything else stays bare — this
/// machine has no rustup, no login and no stand-in pane program, and placing `orch`
/// must not care.
fn host_with_fleet_bin(at: &Path) -> Host {
    Host {
        fleet_bin: Some(at.to_path_buf()),
        operator_home: Some(at.with_file_name("operator-home")),
        ..Host::bare()
    }
}

// --- what the machine is missing ------------------------------------------------

/// The two machine-level warnings are placement's decision, and `orch` is excluded
/// from them because its own arm emits the `fleet`-binary line (D-075).
///
/// They are the one part of bringing a pane up that the caller performs rather than
/// `place`, because they have to land *before* a placement that may fail — so what
/// is asserted here is the decision, off a [`Host`], with no fleet to run.
#[test]
fn a_bare_machine_warns_about_the_fleet_binary_and_the_toolchain_but_never_for_orch() {
    let bare = Host::bare();

    let worker: Vec<String> =
        placement::machine_notices(&bare, PaneId::Worker(2)).into_iter().map(|(_, t)| t).collect();
    assert_eq!(worker.len(), 2, "a worker hears about both: {worker:?}");
    assert!(worker[0].contains("`fleet` binary was not found"), "{worker:?}");
    assert!(worker[1].contains("no rustup was found"), "{worker:?}");

    // `orch` hears nothing here — `place_orch` says it, and saying it twice is how
    // the operator learns to stop reading the feed.
    assert!(
        placement::machine_notices(&bare, PaneId::Orch).is_empty(),
        "orch's copy comes from its own placement arm",
    );

    // A machine that has everything says nothing at all.
    let stocked = Host {
        fleet_bin: Some(PathBuf::from("/somewhere/fleet")),
        toolchain: Some(placement::spawn::OperatorToolchain {
            rustup_bin: PathBuf::from("/somewhere/rustup"),
            rustup_home: PathBuf::from("/somewhere/.rustup"),
        }),
        ..Host::bare()
    };
    assert!(placement::machine_notices(&stocked, PaneId::Worker(1)).is_empty());
}

// --- the guardrail roots --------------------------------------------------------

/// **The orchestrator writes in its target and in the fleet's own state root, and
/// that is all.**
///
/// Asserted through the file the pane's Claude Code will actually load rather than
/// through a value placement returned, and asserted against a *scratch* layout, so
/// what it pins is the rule rather than the operator's own directory names.
#[test]
fn the_orchestrator_may_write_in_its_target_and_the_fleets_own_state_root() {
    let scratch = Scratch::new("roots");
    let host = host_with_fleet_bin(&scratch.root.join("fleet"));

    placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &host,
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("placing orch against a scratch layout");

    let roots = scratch.guardrail_roots(PaneId::Orch);
    assert_eq!(
        roots,
        vec![
            scratch.orch_cwd().display().to_string(),
            scratch.layout.shell().display().to_string(),
            scratch.layout.project_dir(&scratch.target).display().to_string(),
        ],
        "orch's roots are its cwd, `_shell` and its project (D-362), in that order, and nothing else",
    );

    // The one directory inside the roots that is still off limits: every pane's
    // config dir, because that is where this guardrail's own rules live. It must
    // be the scratch layout's, not the operator's.
    let command = scratch.hook_command(PaneId::Orch);
    let policy = scratch.layout.shell().join("pane-config");
    assert!(
        command.contains(&policy.display().to_string()),
        "the deny list must be the scratch layout's pane-config: {command}",
    );
}

/// The operator's `[fence] allow` extras reach the orchestrator's roots — the
/// branch that separates `roots_for` from a hardcoded pair.
#[test]
fn the_operators_extra_write_roots_reach_the_orchestrator() {
    let scratch = Scratch::new("fence-allow");
    let extra = scratch.root.join("shared-cache");
    let mut context = PaneContext::baked();
    context.launch.fence_allow = vec![extra.display().to_string()];

    placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &host_with_fleet_bin(&scratch.root.join("fleet")),
        &scratch.target,
        &context,
    )
    .expect("placing orch with an extra allowed root");

    assert_eq!(
        scratch.guardrail_roots(PaneId::Orch).last().map(String::as_str),
        Some(extra.display().to_string().as_str()),
        "an operator's `[fence] allow` root is appended after cwd and `_shell`",
    );
}

// --- the notices ----------------------------------------------------------------

/// **What the operator is told when the orchestrator comes up, and in what order.**
///
/// Notices are returned as data rather than written to the log from inside
/// placement, which is what makes this assertable at all — before the seam the
/// only way to see them was to run the application and read the Activity feed.
#[test]
fn placing_the_orchestrator_returns_the_notices_the_operator_should_read() {
    let scratch = Scratch::new("notices");
    init_repo(&scratch.target);

    let placed = placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &host_with_fleet_bin(&scratch.root.join("fleet")),
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("placing orch against a scratch layout");

    let texts: Vec<&str> = placed.notices.iter().map(|(_, t)| t.as_str()).collect();
    assert_eq!(
        placed.notices.len(),
        2,
        "a healthy machine gets exactly the loadout line and the config-dir line: {texts:#?}",
    );

    // The WP-04 spawn-time "Loadout" counter comes first: the size of the brief
    // this pane was just handed.
    assert_eq!(placed.notices[0].0, NoticeLevel::Info);
    assert!(
        placed.notices[0].1.contains("orch") && placed.notices[0].1.contains("token"),
        "the loadout line names the pane and its brief size: {}",
        placed.notices[0].1,
    );

    // Then the one notice standing between the operator and a pane that looks
    // perfectly healthy while being logged out (WP-14, D-062).
    assert_eq!(placed.notices[1].0, NoticeLevel::Info);
    let config_dir = scratch.layout.pane_config(
        &fleetor_shell::placement::SessionsId::new(fleetor_shell::placement::UNASSIGNED_SESSIONS),
        PaneId::Orch,
    );
    assert!(placed.notices[1].1.contains(&config_dir.display().to_string()));
    assert!(placed.notices[1].1.contains("not logged in"));
    assert!(placed.notices[1].1.contains("`claude` then `/login`"));

    // `orch` is on the live gauge, read from the fleet's own config dir for it.
    let gauge = placed.gauge.expect("orch records a transcript source");
    assert_eq!(gauge.config_dir, config_dir);
}

/// **A machine with no `fleet` binary is warned about, once, loudly.**
///
/// A pane with no `fleet` on its PATH looks alive and cannot talk, and the model
/// would otherwise discover it as `command not found` mid-turn (L4). The bare host
/// is what makes this branch a case a test can express rather than a branch only
/// an operator with a broken install ever reaches.
#[test]
fn a_machine_with_no_fleet_binary_is_warned_about_first() {
    let scratch = Scratch::new("no-fleet-bin");
    init_repo(&scratch.target);

    let placed = placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &Host::bare(),
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("a machine with no `fleet` binary still places orch");

    assert_eq!(
        placed.notices[0],
        (NoticeLevel::Warn, placement::MISSING_FLEET_BIN.to_string()),
        "the warning comes before anything else the operator reads",
    );
    assert!(placed.notices[0].1.contains("cargo build -p fleetor-cli"), "and it names the fix",);
}

// --- containment ----------------------------------------------------------------

/// **Placing against a scratch layout writes inside it and nowhere else.**
///
/// This is the property the whole module exists for. Two claims, because one of
/// them is empirical and the other is structural and they fail differently:
///
///  1. Every path that appeared under the scratch root is under the layout it was
///     handed or under the target it was handed — the two arguments that name
///     somewhere placement is allowed to write.
///  2. Every path placement *decided on* — the config dir it seeded, the guardrail
///     policy dir and journal it pointed the hook at, the socket it put on the
///     command — is under that layout. A placement that wrote nothing but pointed
///     the pane at the operator's real directory would pass the first check and
///     fail this one.
///
/// **Extended to the worker path** when workers moved onto the seam: a worker
/// writes more than `orch` does — a worktree, a private `HOME`, a second config
/// dir — and all of it must land under the same two arguments.
#[test]
fn placing_against_a_scratch_layout_writes_inside_it_and_nowhere_else() {
    let scratch = Scratch::new("containment");
    init_repo(&scratch.target);

    // A sibling of both, created up front, so an escape into the scratch root
    // itself is visible as a new entry beside it rather than as an absence.
    let canary = scratch.root.join("canary");
    std::fs::create_dir_all(&canary).unwrap();

    placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &host_with_fleet_bin(&scratch.root.join("fleet")),
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("placing orch against a scratch layout");

    placement::place(
        PaneSpec::worker(1, claude_code()),
        &scratch.layout,
        &host_for_worker(&scratch.root.join("fleet")),
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("placing a worker against the same scratch layout");

    for path in walk(&scratch.root) {
        assert!(
            path.starts_with("state") || path.starts_with("repo") || path == Path::new("canary"),
            "{} is outside both the layout and the target placement was handed",
            path.display(),
        );
    }
    assert_eq!(walk(&canary), Vec::<PathBuf>::new(), "nothing was written beside the layout");

    // The seed and the policy really did land, so the check above is not passing
    // by virtue of placement having done nothing.
    let config_dir = scratch.layout.pane_config(
        &fleetor_shell::placement::SessionsId::new(fleetor_shell::placement::UNASSIGNED_SESSIONS),
        PaneId::Orch,
    );
    assert!(config_dir.join(".claude.json").is_file(), "the L1 config seed");
    assert!(config_dir.join("settings.json").is_file(), "the guardrail policy");
    assert!(config_dir.join("write-guardrail.py").is_file(), "the guardrail hook itself");

    // The worker's own three, so its half of the walk above is not passing by
    // virtue of the worker having done nothing either.
    let worker_config = scratch.layout.pane_config(
        &fleetor_shell::placement::SessionsId::new(fleetor_shell::placement::UNASSIGNED_SESSIONS),
        PaneId::Worker(1),
    );
    assert!(worker_config.join(".claude.json").is_file(), "the worker's L1 config seed");
    assert!(worker_config.join("settings.json").is_file(), "the worker's guardrail policy");
    assert!(
        scratch.layout.worker_home(1).join(".gitconfig").is_file(),
        "the Fence's seeded git identity",
    );
    assert!(
        scratch
            .layout
            .worktree(
                &scratch.target,
                &fleetor_shell::placement::SessionsId::new(
                    fleetor_shell::placement::UNASSIGNED_SESSIONS
                ),
                1
            )
            .join(".git")
            .exists(),
        "the worker's own checkout",
    );

    // And every path it pointed the pane at is the scratch layout's.
    let command = scratch.hook_command(PaneId::Orch);
    for named in
        [scratch.layout.shell().join("pane-config"), scratch.layout.shell().join("guardrail.jsonl")]
    {
        assert!(
            command.contains(&named.display().to_string()),
            "the hook must name {}, not the operator's own: {command}",
            named.display(),
        );
    }
}

// --- the worker ------------------------------------------------------------------

/// **Re-seeding after a target switch — the rule with no test until now.**
///
/// `hasTrustDialogAccepted` is keyed by *absolute project path*, so pointing the
/// fleet at a second repository means every pane's seed must be re-applied for its
/// new working directory. A pane that misses it still opens, still shows a
/// terminal, and still reports `accepted` for every message — into a trust dialog
/// it will never leave. That is the failure this asserts against, and the code
/// calls it the single most likely way to reintroduce it.
///
/// Both targets are real repositories, so both placements resolve to real and
/// *different* worktrees (D-067 namespaces them by target) — which is what makes
/// the two project keys distinct and the assertion worth making.
#[test]
fn switching_targets_re_seeds_the_worker_and_keeps_the_first_targets_trust() {
    let scratch = Scratch::new("re-seed");
    let first = &scratch.target;
    let second = scratch.other_target("second-repo");
    init_repo(first);
    init_repo(&second);
    let host = host_for_worker(&scratch.root.join("fleet"));

    let one = placement::place(
        PaneSpec::worker(1, claude_code()),
        &scratch.layout,
        &host,
        first,
        &PaneContext::baked(),
    )
    .expect("placing worker-1 against the first target");

    let two = placement::place(
        PaneSpec::worker(1, claude_code()),
        &scratch.layout,
        &host,
        &second,
        &PaneContext::baked(),
    )
    .expect("placing worker-1 again after the target switched");

    // The two placements really did land in different directories — otherwise
    // there is only one key and this test proves nothing.
    let first_cwd = one.gauge.expect("a worker records a gauge source").cwd;
    let second_cwd = two.gauge.expect("a worker records a gauge source").cwd;
    assert_ne!(first_cwd, second_cwd, "a target switch must move the worker's checkout");

    let seed = scratch
        .layout
        .pane_config(
            &fleetor_shell::placement::SessionsId::new(
                fleetor_shell::placement::UNASSIGNED_SESSIONS,
            ),
            PaneId::Worker(1),
        )
        .join(".claude.json");
    let value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&seed).unwrap()).unwrap();

    for (which, cwd) in [("the first target's", &first_cwd), ("the second target's", &second_cwd)] {
        let key = std::fs::canonicalize(cwd).unwrap().display().to_string();
        assert_eq!(
            value["projects"][&key]["hasTrustDialogAccepted"],
            serde_json::json!(true),
            "{which} project entry must survive the switch, or that pane opens onto a \
             trust dialog and accepts every message into it: {value:#}",
        );
    }
}

/// **The Fence, at the command** (WP-08, D-052).
///
/// Seeding the private `HOME` has a test; the command that will actually run has
/// not had one. Both halves are asserted here, and the second is the one that
/// needed care: `CommandBuilder::new` seeds itself from the *parent* environment,
/// so an `ANTHROPIC_API_KEY` sitting in the operator's shell is genuinely inherited
/// and must be genuinely removed. Asserting it is absent without first putting it
/// there would pass on a machine that never had one — a test passing for the wrong
/// reason. So this test puts one there.
///
/// **The one place in this file that touches the process environment**, and it is
/// simulating the parent the app is launched from, never supplying an input to
/// `place` — every one of those still arrives as a value. The same precedent the
/// `spawn` unit tests set for `HOME`.
#[test]
fn a_workers_command_carries_the_private_home_and_no_inherited_api_key() {
    let scratch = Scratch::new("fence");
    init_repo(&scratch.target);

    let restore = std::env::var("ANTHROPIC_API_KEY").ok();
    std::env::set_var("ANTHROPIC_API_KEY", "sk-the-operators-own-key");

    let placed = placement::place(
        PaneSpec::worker(3, claude_code()),
        &scratch.layout,
        &host_for_worker(&scratch.root.join("fleet")),
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("placing worker-3");

    match restore {
        Some(value) => std::env::set_var("ANTHROPIC_API_KEY", value),
        None => std::env::remove_var("ANTHROPIC_API_KEY"),
    }

    assert_eq!(
        env_on(&placed.command, "HOME").as_deref(),
        Some(scratch.layout.worker_home(3).display().to_string().as_str()),
        "a worker's HOME is the fleet's own private one, not the operator's",
    );
    assert_eq!(
        env_on(&placed.command, "ANTHROPIC_API_KEY"),
        None,
        "L2: an inherited api key parks the pane on an approval prompt forever, so it \
         must be *removed* from the command and not merely left unset",
    );
    // The positive control: this really is a worker's command, so the assertion
    // above is about removal and not about having built something else entirely.
    assert!(env_on(&placed.command, "CLAUDE_CONFIG_DIR").is_some());
}

/// **A bare machine: the toolchain settings are absent, not empty** (D-069).
///
/// A `RUSTUP_HOME` naming a directory that does not exist makes rustup try to
/// *install* there — measured, and worse than the `command not found` a worker gets
/// without it. So the claim is specifically that the command does not point at the
/// fleet's own toolchain homes, which on this host were never seeded.
///
/// Note what is *not* asserted: that these variables are absent outright.
/// `CommandBuilder` inherits the parent environment, so a bare `is_none()` would be
/// a claim about the machine running the test rather than about placement — it
/// would pass or fail depending on whether the developer has `CARGO_HOME` exported.
#[test]
fn a_machine_with_no_toolchain_gets_no_toolchain_settings_at_all() {
    let scratch = Scratch::new("bare-toolchain");
    init_repo(&scratch.target);
    let host = host_for_worker(&scratch.root.join("fleet"));
    assert!(host.toolchain.is_none(), "the host under test has no rustup");

    let placed = placement::place(
        PaneSpec::worker(2, claude_code()),
        &scratch.layout,
        &host,
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("a machine with no rustup still places a worker");

    let fleet_toolchain = scratch.layout.fleet_toolchain();
    assert_ne!(
        env_on(&placed.command, "CARGO_HOME"),
        Some(fleet_toolchain.cargo_home.display().to_string()),
        "the fleet's CARGO_HOME must not be set when nothing seeded it",
    );
    assert_ne!(
        env_on(&placed.command, "RUSTUP_HOME"),
        Some(fleet_toolchain.rustup_home.display().to_string()),
        "a RUSTUP_HOME naming a directory that does not exist makes rustup install there",
    );

    // And the directories really were never made, which is what makes the two
    // assertions above matter rather than being about a path that happens to exist.
    assert!(!fleet_toolchain.cargo_home.exists(), "nothing was seeded");
    assert!(!fleet_toolchain.rustup_home.exists(), "nothing was seeded");

    // The PATH rung goes with them: without shims to point at, adding the rung
    // would put a directory that does not exist on every worker's PATH.
    let path = env_on(&placed.command, "PATH").expect("a worker is given a PATH");
    assert!(
        !path.contains(&fleet_toolchain.cargo_home.display().to_string()),
        "no cargo/bin rung on a machine with no toolchain: {path}",
    );
}

/// **A target that is not a repository is made one, and the worker gets its own
/// worktree of it** (D-084).
///
/// Before D-084 this directory sent all four workers into one checkout. The file
/// written first is the point: a worktree of an empty commit would be a worktree
/// with none of the project in it, which is the old failure wearing a branch.
#[test]
fn a_target_that_is_not_a_repository_is_initialized_and_the_worker_gets_a_worktree_of_it() {
    let scratch = Scratch::new("init");
    // Deliberately *not* `init_repo` — an ordinary directory with work in it.
    std::fs::write(scratch.target.join("notes.txt"), "the operator's own file\n").unwrap();
    let host = host_for_worker(&scratch.root.join("fleet"));

    let placed = placement::place(
        PaneSpec::worker(4, claude_code()),
        &scratch.layout,
        &host,
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("a target that is not a repository still places a worker");

    let worktree = scratch.layout.worktree(
        &scratch.target,
        &fleetor_shell::placement::SessionsId::new(fleetor_shell::placement::UNASSIGNED_SESSIONS),
        4,
    );
    assert!(
        worktree.join("notes.txt").exists(),
        "the worktree carries the files that were in the target: {}",
        worktree.display(),
    );
    assert_eq!(
        placed.gauge.expect("a worker records a gauge source").cwd,
        worktree,
        "and the worker runs there, not in the target",
    );
    let said = placed
        .notices
        .iter()
        .find(|(_, text)| text.contains("git init"))
        .map(|(level, text)| (*level, text.as_str()))
        .expect("writing into the operator's directory is announced, never silent");
    assert_eq!(said.0, NoticeLevel::Info, "{}", said.1);
    assert!(said.1.contains(&scratch.target.display().to_string()), "where: {}", said.1);
    assert!(said.1.contains("the 1 file in it"), "what was committed: {}", said.1);
    assert!(
        !placed.notices.iter().any(|(_, text)| text.contains("share the checkout")),
        "no fallback once the target is a repository: {:?}",
        placed.notices,
    );

    // The next worker finds a repository: no second commit, no second notice.
    let second = placement::place(
        PaneSpec::worker(3, claude_code()),
        &scratch.layout,
        &host,
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("the second worker places");
    assert!(
        !second.notices.iter().any(|(_, text)| text.contains("git init")),
        "{:?}",
        second.notices
    );
    let log = std::process::Command::new("git")
        .arg("-C")
        .arg(&scratch.target)
        .args(["log", "--format=%s"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&log.stdout), "fleet: initial commit\n");
}

/// **A target that cannot be made a repository refuses the pane** (D-084, D-362).
///
/// There is no shared-checkout fallback any more: a worker in the operator's folder
/// is exactly what D-362 forbids, so the operator gets the reason instead.
#[test]
fn a_target_that_cannot_be_made_a_repository_refuses_with_the_reason() {
    let scratch = Scratch::new("fallback");
    let host = Host {
        operator_home: Some(scratch.target.clone()),
        ..host_for_worker(&scratch.root.join("fleet"))
    };

    let refused = placement::place(
        PaneSpec::worker(4, claude_code()),
        &scratch.layout,
        &host,
        &scratch.target,
        &PaneContext::baked(),
    )
    .map(|_| ())
    .expect_err("the home directory is never a fleet's origin");

    assert!(refused.contains("your home directory"), "why: {refused}");
    assert!(!scratch.target.join(".git").exists(), "the home directory is never initialized");
    assert!(!scratch
        .layout
        .worktree(
            &scratch.target,
            &fleetor_shell::placement::SessionsId::new(
                fleetor_shell::placement::UNASSIGNED_SESSIONS
            ),
            4
        )
        .exists());
}

/// **The successful worktree path, against a real repository.**
///
/// Four workers editing at once must not fight over one index, and peer review is
/// `git diff` between their branches (D-048), so both the directory and the branch
/// are the claim — a worktree without its branch would give a reviewer nothing to
/// compare.
#[test]
fn a_worker_gets_its_own_worktree_and_branch_in_a_real_repository() {
    let scratch = Scratch::new("worktree");
    init_repo(&scratch.target);

    let placed = placement::place(
        PaneSpec::worker(1, claude_code()),
        &scratch.layout,
        &host_for_worker(&scratch.root.join("fleet")),
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("placing worker-1 in a real repository");

    let worktree = scratch.layout.worktree(
        &scratch.target,
        &fleetor_shell::placement::SessionsId::new(fleetor_shell::placement::UNASSIGNED_SESSIONS),
        1,
    );
    assert!(worktree.join(".git").exists(), "a real checkout at {}", worktree.display());
    assert!(
        placed.notices.iter().all(|(level, _)| *level != NoticeLevel::Warn),
        "nothing is degraded when git obliged: {:#?}",
        placed.notices,
    );

    // The branch peer review will diff against. Asserted by shape rather than by
    // recomputing the target slug, so this pins what a reviewer needs — a branch of
    // this worker's own, namespaced under the target — and not the hash function.
    assert!(
        !branches(&scratch.target).iter().any(|b| b.starts_with("fleet/")),
        "no fleet branch in the operator's repo (D-362)",
    );
    let found = branches(&scratch.layout.clone_root(&scratch.target));
    assert_eq!(
        found.iter().filter(|b| b.starts_with("fleet/") && b.ends_with("/worker-1")).count(),
        1,
        "worker-1 needs exactly one branch of its own to be reviewed against: {found:?}",
    );

    // The gauge source is recorded before the process exists — it is returned from
    // placement, which is strictly earlier than the pty the caller has yet to spawn.
    let gauge = placed.gauge.expect("a worker records a gauge source");
    assert_eq!(gauge.cwd, worktree, "the gauge samples the worker's own checkout");
    assert_eq!(
        gauge.config_dir,
        scratch.layout.pane_config(
            &fleetor_shell::placement::SessionsId::new(
                fleetor_shell::placement::UNASSIGNED_SESSIONS
            ),
            PaneId::Worker(1)
        )
    );

    // Everything downstream followed the worktree rather than the target.
    assert_eq!(
        scratch.guardrail_roots(PaneId::Worker(1)).first().map(String::as_str),
        Some(worktree.display().to_string().as_str()),
        "the guardrail's first root is the worker's own checkout",
    );
    assert_eq!(
        env_on(&placed.command, "CLAUDE_CONFIG_DIR").as_deref(),
        Some(
            scratch
                .layout
                .pane_config(
                    &fleetor_shell::placement::SessionsId::new(
                        fleetor_shell::placement::UNASSIGNED_SESSIONS
                    ),
                    PaneId::Worker(1)
                )
                .display()
                .to_string()
                .as_str()
        ),
    );
}

/// The config seed is keyed by the exact working directory the pane will run in
/// (L1) — `hasTrustDialogAccepted` is per absolute project path, so a seed written
/// for the wrong directory is a pane that opens onto a trust dialog and accepts
/// every message into it.
#[test]
fn the_config_seed_is_keyed_to_the_target_the_pane_will_run_in() {
    let scratch = Scratch::new("seed-key");

    placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &host_with_fleet_bin(&scratch.root.join("fleet")),
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("placing orch against a scratch layout");

    let seed = scratch
        .layout
        .pane_config(
            &fleetor_shell::placement::SessionsId::new(
                fleetor_shell::placement::UNASSIGNED_SESSIONS,
            ),
            PaneId::Orch,
        )
        .join(".claude.json");
    let value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&seed).unwrap()).unwrap();
    assert_eq!(value["hasCompletedOnboarding"], serde_json::json!(true));

    let key = std::fs::canonicalize(scratch.orch_cwd()).unwrap().display().to_string();
    assert_eq!(
        value["projects"][&key]["hasTrustDialogAccepted"],
        serde_json::json!(true),
        "the trust flag must be under the resolved target path: {value:#}",
    );
}

/// **Checkpoint 5's scrub comes back as data, and the asymmetry is what it
/// reports** (WP-25, #29; C27, C30, D-062).
///
/// C27 recorded the gap this closes: `env_remove` deletes a `CommandBuilder` entry
/// rather than marking it, so on a finished command a name that was scrubbed and a
/// name this machine never exported are the same observation. C30 fixed it by
/// putting the removal on [`Placed::scrubbed`], returned by the same call that
/// performed it — so the promise is assertable with **nothing in the process
/// environment**, which is what lets this sit in an ordinary test rather than in
/// the one place `tests/placement.rs` deliberately mutates the environment.
///
/// Harness-generic on purpose: it reads the names off the spec the placement came
/// back with rather than naming a vendor's variable, so it asserts the same
/// property about codex the moment #33 registers it (C25).
///
/// The empty half is not a missing answer. An attended seat runs the operator's
/// own login (D-030, D-052) and has nothing to remove, and that emptiness is the
/// product decision made caller-observable.
#[test]
fn a_workers_placement_reports_what_it_removed_and_an_attended_seat_reports_nothing() {
    let bench = common::Bench::new("scrub-as-data");

    let worker = bench.place(PaneSpec::worker(1, claude_code()));
    assert_eq!(
        worker.scrubbed, worker.harness.credentials.scrubbed_env,
        "the names reported are checkpoint 5's, from the call that removed them",
    );
    assert!(
        !worker.scrubbed.is_empty(),
        "a fenced pane inherits the app's environment, so a scrub that removes nothing is \
         checkpoint 5 stubbed",
    );
    for name in worker.scrubbed {
        assert!(
            worker.command.get_env(name).is_none(),
            "{name} was reported as removed and is on the command",
        );
    }

    assert!(
        bench.place(PaneSpec::orch(claude_code())).scrubbed.is_empty(),
        "orch is the operator's own seat and has no credential to remove",
    );
}

/// **A reopened seat is placed with the vendor's own resume verb** (WP-27, R6) —
/// the wiring, not the trait method.
///
/// This is the test the first attempt at S1 did not have, and its absence cost a
/// live run: `resume_args` was implemented, conformance-tested against every
/// registered harness, and called by *nothing*. The panes came up fresh, which
/// looks exactly like a working fleet until you read what is in them. Checkpoint
/// 15 answering correctly proves the harness knows how; only this proves the
/// spawn path asks.
///
/// Driven on `orch` alone deliberately: a worker seat needs a credential this
/// scratch host has no business holding, and the branch under test is the same
/// one for every seat.
#[test]
fn a_reopened_seat_is_placed_with_its_own_recorded_session() {
    let scratch = Scratch::new("reopen-argv");
    let host = host_with_fleet_bin(&scratch.root.join("fleet"));

    let mut reopening = PaneContext::baked();
    reopening.resume.insert("orch".to_string(), "SESSION-ORCH".to_string());
    reopening.startup = fleetor_core::brief::Startup::ReopenedAsk;
    let placed = placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &host,
        &scratch.target,
        &reopening,
    )
    .expect("the orchestrator is placed");
    let argv: Vec<String> =
        placed.command.get_argv().iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert!(
        argv.iter().any(|a| a == "--resume"),
        "orch was placed with no resume verb, so it comes up on a fresh session: {argv:?}",
    );
    assert!(
        argv.iter().any(|a| a == "SESSION-ORCH"),
        "the recorded session id never reached the argv: {argv:?}",
    );
    let flag = claude_code().spec().brief.argv_flag.expect("Claude Code carries its brief in argv");
    let brief = argv
        .windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
        .unwrap_or_else(|| panic!("a reopened pane was handed no brief: {argv:?}"));
    assert!(
        brief.contains("This session was reopened"),
        "the brief on a reopen is the one rendered for this launch: {brief}",
    );
    assert!(
        argv.windows(2).any(|w| w[0] == "--system-prompt-snapshot" && w[1] == "off"),
        "without recording off the vendor ignores a brief passed on resume: {argv:?}",
    );

    // The other branch, so a partially recorded lineage cannot silently hand a
    // seat somebody else's session: no entry means a fresh pane, as before.
    let fresh = placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &host,
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("the orchestrator is placed");
    let argv: Vec<String> =
        fresh.command.get_argv().iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert!(
        !argv.iter().any(|a| a == "--resume"),
        "a seat with no recorded session must come up fresh: {argv:?}",
    );
}

/// The codex arm of the test above (WP-29 gap 3): the spawn path asks codex to
/// resume its recorded thread, not only that codex can answer checkpoint 15.
#[test]
fn a_reopened_codex_seat_is_placed_with_its_own_recorded_session() {
    use fleetor_shell::placement::codex::codex;

    let scratch = Scratch::new("reopen-codex-argv");
    let host = host_with_fleet_bin(&scratch.root.join("fleet"));
    let argv_of = |context: &PaneContext| -> Vec<String> {
        placement::place(PaneSpec::orch(codex()), &scratch.layout, &host, &scratch.target, context)
            .expect("the orchestrator is placed")
            .command
            .get_argv()
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    };

    let mut reopening = PaneContext::baked();
    reopening.resume.insert("orch".to_string(), "THREAD-ORCH".to_string());
    reopening.startup = fleetor_core::brief::Startup::ReopenedAsk;
    let argv = argv_of(&reopening);
    assert!(
        argv.windows(2).any(|w| w[0] == "resume" && w[1] == "THREAD-ORCH"),
        "codex was not asked to resume its recorded thread: {argv:?}",
    );
    assert!(
        argv.windows(2).any(|w| w[0] == "-c" && w[1] == "tui.resume_cwd=current"),
        "a cwd mismatch would raise a picker nobody answers (R13): {argv:?}",
    );

    let fresh = argv_of(&PaneContext::baked());
    assert!(!fresh.iter().any(|a| a == "resume"), "no record means a fresh pane: {fresh:?}");
}

/// A reopened codex pane runs under this launch's brief: its carrier is a config
/// key, and placement re-seeds the pane's `config.toml` on a reopen too.
#[test]
fn a_reopened_codex_seat_is_seeded_with_this_launchs_brief() {
    use fleetor_core::brief::Startup;
    use fleetor_shell::placement::codex::codex;

    let scratch = Scratch::new("reopen-codex-brief");
    let host = host_with_fleet_bin(&scratch.root.join("fleet"));
    let seeded_brief = |context: &PaneContext| {
        placement::place(PaneSpec::orch(codex()), &scratch.layout, &host, &scratch.target, context)
            .expect("the orchestrator is placed");
        let config = scratch.layout.pane_config(&context.sessions, PaneId::Orch);
        let doc: toml_edit::DocumentMut =
            std::fs::read_to_string(config.join("config.toml")).unwrap().parse().unwrap();
        let key = codex().spec().brief.config_key.expect("codex carries its brief in a config key");
        std::fs::read_to_string(doc[key].as_str().expect("the key names a file")).unwrap()
    };

    let mut first = PaneContext::baked();
    first.startup = Startup::Ask;
    assert!(!seeded_brief(&first).contains("This session was reopened"));

    let mut reopening = PaneContext::baked();
    reopening.resume.insert("orch".to_string(), "SESSION-ORCH".to_string());
    reopening.startup = Startup::ReopenedAsk;
    assert!(
        seeded_brief(&reopening).contains("This session was reopened"),
        "the reopen left the first launch's brief in codex's config",
    );
}

/// D-223: orch's brief names the integration worktree under the fleet's own layout.
#[test]
fn orchs_brief_names_the_integration_worktree_under_its_layout() {
    let bench = common::Bench::new("integration");
    let placed = bench.place(PaneSpec::orch(claude_code()));
    let argv: Vec<String> =
        placed.command.get_argv().iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let brief = &argv[argv.iter().position(|a| a == "--system-prompt").expect("briefed") + 1];
    let expected = bench.layout.integration_worktree(&bench.target, &bench.context.sessions);
    assert!(expected.starts_with(bench.layout.root()));
    assert!(brief.contains(&format!("`{}`", expected.display())), "{brief}");
    let _ = std::fs::remove_dir_all(&bench.root);
}

/// D-222: with two workers `off`, orch's `{workers}` and a live worker's `{peers}`
/// name only the live seats.
#[test]
fn the_briefs_name_only_the_live_workers() {
    use fleetor_core::brief::WorkerSeat;
    let mut bench = common::Bench::new("off-seats");
    bench.context.live_workers = vec![1, 3];
    bench.context.worker_seats = [1, 3]
        .map(|slot| WorkerSeat {
            pane: PaneId::Worker(slot),
            harness: "claude-code".into(),
            model: None,
        })
        .to_vec();
    let brief_of = |placed: &placement::Placed| {
        let argv: Vec<String> =
            placed.command.get_argv().iter().map(|a| a.to_string_lossy().into_owned()).collect();
        argv[argv.iter().position(|a| a == "--system-prompt").expect("briefed") + 1].clone()
    };

    let orch = brief_of(&bench.place(PaneSpec::orch(claude_code())));
    assert!(
        orch.contains(
            "you can talk to: worker-1 (claude-code, its default model) and worker-3 \
             (claude-code, its default model)."
        ),
        "{orch}"
    );
    let worker = brief_of(&bench.place(PaneSpec::worker(1, claude_code())));
    assert!(worker.contains("your peers: orch and worker-3."), "{worker}");
    let _ = std::fs::remove_dir_all(&bench.root);
}

// --- the worker command sandbox (D-232, D-233) ------------------------------------

/// What a worker may write for a commit (D-339): its worktree's git dir, the
/// objects, and its own branch's ref, lock and reflog, read off the checkout.
fn commit_paths(scratch: &Scratch, slot: fleetor_core::pane::Slot) -> Vec<PathBuf> {
    let worktree = scratch.layout.worktree(&scratch.target, &sessions(), slot);
    let branch = git_stdout(&worktree, &["symbolic-ref", "HEAD"]);
    let common =
        std::fs::canonicalize(scratch.layout.clone_root(&scratch.target).join(".git")).unwrap();
    vec![
        common.join("worktrees").join(format!("worker-{slot}")),
        common.join("objects"),
        common.join(&branch),
        common.join(format!("{branch}.lock")),
        common.join("logs").join(&branch),
    ]
}

/// What a worker may write under `_shell` (D-338).
fn shell_writable(scratch: &Scratch, slot: fleetor_core::pane::Slot) -> Vec<PathBuf> {
    let shell = scratch.layout.shell();
    vec![shell.join("cargo"), shell.join("rustup"), scratch.layout.worker_home(slot)]
}

fn git_stdout(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn sessions() -> fleetor_shell::placement::SessionsId {
    fleetor_shell::placement::SessionsId::new(fleetor_shell::placement::UNASSIGNED_SESSIONS)
}

/// A Claude worker's settings carry the sandbox and `Read(//…)` deny rules beside
/// the guardrail hook; orch's carry neither.
#[test]
fn a_claude_worker_gets_the_command_sandbox_and_orch_does_not() {
    let scratch = Scratch::new("cc-sandbox");
    init_repo(&scratch.target);
    let fleet = scratch.root.join("fleet");
    let operator = fleet.with_file_name("operator-home");
    let mut context = PaneContext::baked();
    context.launch.fence_hosts.push("example.dev".to_string());
    context.launch.fence_allow.push("/Volumes/shared-scratch".to_string());

    placement::place(
        PaneSpec::orch(claude_code()),
        &scratch.layout,
        &host_with_fleet_bin(&fleet),
        &scratch.target,
        &context,
    )
    .expect("orch");
    placement::place(
        PaneSpec::worker(1, claude_code()),
        &scratch.layout,
        &host_for_worker(&fleet),
        &scratch.target,
        &context,
    )
    .expect("worker");

    let read = |pane| -> serde_json::Value {
        let path = scratch.layout.pane_config(&sessions(), pane).join("settings.json");
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let orch = read(PaneId::Orch);
    assert!(orch.get("sandbox").is_none(), "orch is the operator's own session: {orch:#}");
    assert!(orch.pointer("/permissions/deny").is_none(), "{orch:#}");

    let worker = read(PaneId::Worker(1));
    assert!(worker["hooks"]["PreToolUse"][0]["hooks"][0]["command"].is_string(), "hook kept");
    let sandbox = &worker["sandbox"];
    for key in ["enabled", "failIfUnavailable", "autoAllowBashIfSandboxed"] {
        assert_eq!(sandbox[key], true, "{key}: {worker:#}");
    }
    assert_eq!(sandbox["allowUnsandboxedCommands"], false);

    let strings = |v: &serde_json::Value| -> Vec<String> {
        v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
    };
    let op = operator.display().to_string();
    let deny_read = strings(&sandbox["filesystem"]["denyRead"]);
    for path in ["Library/Keychains", ".ssh", ".config", ".codex/auth.json"] {
        assert!(deny_read.contains(&format!("{op}/{path}")), "{path}: {deny_read:?}");
    }
    assert_eq!(deny_read[0], op, "the operator's HOME is closed first (D-336)");
    let allow_read = strings(&sandbox["filesystem"]["allowRead"]);
    let worktree = scratch.layout.worktree(&scratch.target, &sessions(), 1);
    let config = scratch.layout.pane_config(&sessions(), PaneId::Worker(1));
    for open in [&worktree, &scratch.layout.clone_root(&scratch.target), &config] {
        assert!(allow_read.contains(&open.display().to_string()), "{open:?}: {allow_read:?}");
    }
    for credential in [".netrc", ".aws", ".claude.json", ".local/share/opencode"] {
        assert!(deny_read.contains(&format!("{op}/{credential}")), "{credential}: {deny_read:?}");
    }
    let private_keychains = scratch.layout.worker_home(1).join("Library").join("Keychains");
    assert!(deny_read.contains(&private_keychains.display().to_string()), "{deny_read:?}");
    assert!(!deny_read.iter().any(|p| p.ends_with("/.codex")), "codex lives in ~/.codex");

    let allow_write = strings(&sandbox["filesystem"]["allowWrite"]);
    let expected: Vec<String> = commit_paths(&scratch, 1)
        .into_iter()
        .chain(shell_writable(&scratch, 1))
        .map(|p| p.display().to_string())
        .chain(["/Volumes/shared-scratch".to_string()])
        .collect();
    assert_eq!(allow_write, expected, "its own commit paths, its _shell paths, [fence] allow");

    let domains = strings(&sandbox["network"]["allowedDomains"]);
    for host in ["api.anthropic.com", "registry.npmjs.org", "crates.io", "example.dev"] {
        assert!(domains.contains(&host.to_string()), "{host}: {domains:?}");
    }
    assert!(!domains.contains(&"github.com".to_string()));
    assert_eq!(
        strings(&sandbox["network"]["allowUnixSockets"]),
        vec![scratch.layout.socket().display().to_string()]
    );

    let deny = strings(&worker["permissions"]["deny"]);
    assert!(deny.contains(&format!("Read(/{op}/.ssh/**)")), "{deny:?}");
    assert!(deny.contains(&format!("Read(/{op}/.codex/auth.json)")), "{deny:?}");
    assert!(deny.iter().all(|r| r.starts_with("Read(//")), "two slashes, absolute: {deny:?}");
}

/// A codex worker's config holds the `fleet` profile and no `network_access`; a
/// codex orch keeps the socket lever and gets no profile.
#[test]
fn a_codex_worker_gets_the_permission_profile_and_orch_does_not() {
    use fleetor_shell::placement::codex::codex;

    let scratch = Scratch::new("codex-sandbox");
    init_repo(&scratch.target);
    let fleet = scratch.root.join("fleet");
    let operator = fleet.with_file_name("operator-home");
    std::fs::create_dir_all(operator.join(".codex")).unwrap();
    std::fs::write(operator.join(".codex").join("auth.json"), "{}").unwrap();
    let host = Host {
        operator_logins: vec![(codex().spec().name, placement::OperatorLogin::new())],
        ..host_for_worker(&fleet)
    };
    let mut context = PaneContext::baked();
    context.launch.fence_allow.push("/Volumes/shared-scratch".to_string());

    placement::place(PaneSpec::orch(codex()), &scratch.layout, &host, &scratch.target, &context)
        .expect("orch");
    placement::place(
        PaneSpec::worker(1, codex()),
        &scratch.layout,
        &host,
        &scratch.target,
        &context,
    )
    .expect("worker");

    let read = |pane| -> toml_edit::DocumentMut {
        let path = scratch.layout.pane_config(&sessions(), pane).join("config.toml");
        std::fs::read_to_string(path).unwrap().parse().unwrap()
    };
    let orch = read(PaneId::Orch);
    assert!(orch.get("default_permissions").is_none(), "{orch}");
    assert!(orch.get("permissions").is_none(), "{orch}");
    assert_eq!(orch["sandbox_workspace_write"]["network_access"].as_bool(), Some(true));

    let worker = read(PaneId::Worker(1));
    let text = worker.to_string();
    assert_eq!(worker["default_permissions"].as_str(), Some("fleet"));
    assert_eq!(worker["features"]["network_proxy"].as_bool(), Some(true));
    assert!(!text.contains("network_access"), "{text}");

    let fs = &worker["permissions"]["fleet"]["filesystem"];
    assert_eq!(fs[":minimal"].as_str(), Some("read"));
    assert_eq!(fs[":root"].as_str(), Some("read"));
    let op = operator.display().to_string();
    for path in ["Library/Keychains", ".ssh", ".config", ".codex/auth.json"] {
        assert_eq!(fs[format!("{op}/{path}").as_str()].as_str(), Some("deny"), "{path}: {text}");
    }
    assert!(fs.get(format!("{op}/.codex").as_str()).is_none(), "codex lives in ~/.codex");
    assert_eq!(fs[":workspace_roots"]["."].as_str(), Some("write"));
    assert_eq!(fs[op.as_str()].as_str(), Some("deny"), "the operator's HOME (D-336): {text}");
    let worktree = scratch.layout.worktree(&scratch.target, &sessions(), 1).display().to_string();
    assert_eq!(fs[worktree.as_str()].as_str(), Some("read"), "{text}");
    assert_eq!(fs[":tmpdir"].as_str(), Some("write"), "a build's temp files: {text}");
    for path in commit_paths(&scratch, 1).into_iter().chain(shell_writable(&scratch, 1)) {
        let key = path.display().to_string();
        assert_eq!(fs[key.as_str()].as_str(), Some("write"), "{key}: {text}");
    }
    let common =
        std::fs::canonicalize(scratch.layout.clone_root(&scratch.target).join(".git")).unwrap();
    for never in [common.clone(), common.join("refs"), common.join("logs"), scratch.layout.shell()]
    {
        assert!(fs.get(never.display().to_string().as_str()).is_none(), "{}", never.display());
    }
    assert_eq!(fs["/Volumes/shared-scratch"].as_str(), Some("write"), "[fence] allow: {text}");

    let net = &worker["permissions"]["fleet"]["network"];
    assert_eq!(net["enabled"].as_bool(), Some(true));
    assert_eq!(net["allow_local_binding"].as_bool(), Some(false));
    for host in ["api.openai.com", "registry.npmjs.org", "static.rust-lang.org"] {
        assert_eq!(net["domains"][host].as_str(), Some("allow"), "{host}: {text}");
    }
    assert!(net["domains"].get("github.com").is_none());
    let socket = scratch.layout.socket().display().to_string();
    assert_eq!(net["unix_sockets"][socket.as_str()].as_str(), Some("allow"), "{text}");
}

/// An opencode worker gets fleetor's seatbelt profile, and its plugin wraps
/// shell calls in it; orch gets neither (D-239).
#[test]
fn an_opencode_worker_gets_the_fleet_profile_and_orch_does_not() {
    use fleetor_shell::placement::opencode::opencode;

    let scratch = Scratch::new("opencode-sandbox");
    init_repo(&scratch.target);
    let fleet = scratch.root.join("fleet");
    let operator = fleet.with_file_name("operator-home");
    let host = Host {
        operator_logins: vec![(opencode().spec().name, placement::OperatorLogin::new())],
        ..host_for_worker(&fleet)
    };
    let mut context = PaneContext::baked();
    context.launch.fence_allow.push("/Volumes/shared-scratch".to_string());
    context.launch.fence_hosts.push("example.dev".to_string());

    placement::place(PaneSpec::orch(opencode()), &scratch.layout, &host, &scratch.target, &context)
        .expect("orch");
    let worker = placement::place(
        PaneSpec::worker(1, opencode()),
        &scratch.layout,
        &host,
        &scratch.target,
        &context,
    )
    .expect("worker");

    let config = |pane| scratch.layout.pane_config(&sessions(), pane);
    let plugin =
        |pane| std::fs::read_to_string(config(pane).join("plugins/fleetor-guardrail.js")).unwrap();
    assert!(plugin(PaneId::Orch).contains("const PROFILE = null"), "{}", plugin(PaneId::Orch));
    assert!(!config(PaneId::Orch).join("fleet-sandbox.sb").exists());

    let profile_path = config(PaneId::Worker(1)).join("fleet-sandbox.sb");
    let js = plugin(PaneId::Worker(1));
    assert!(
        js.contains(&format!("const PROFILE = {}", serde_json::json!(profile_path))),
        "the plugin names the profile: {js}"
    );
    assert!(js.contains("const SANDBOX_EXEC = \"/usr/bin/sandbox-exec\""), "{js}");
    assert!(js.contains("named === 'bash' ? 'shell' : named"), "the alias is wrapped too");
    for rel in [".opencode", "opencode.json", "opencode.jsonc"] {
        assert!(js.contains(&format!("/{rel}'")), "{rel} is write-refused: {js}");
    }

    let sb = std::fs::read_to_string(&profile_path).unwrap();
    let op = operator.display().to_string();
    for dir in ["Library/Keychains", ".ssh", ".config"] {
        assert!(sb.contains(&format!("(subpath \"{op}/{dir}\")")), "{dir}: {sb}");
    }
    assert!(sb.contains(&format!("(literal \"{op}/.codex/auth.json\")")), "{sb}");
    assert!(sb.contains("(deny file-write*)\n"), "{sb}");
    assert!(sb.contains("(deny network*)\n"), "{sb}");
    let socket = scratch.layout.socket().display().to_string();
    assert!(sb.contains(&format!("(remote unix-socket (path-literal \"{socket}\"))")), "{sb}");
    for path in commit_paths(&scratch, 1).into_iter().chain(shell_writable(&scratch, 1)) {
        assert!(sb.contains(&format!("(subpath \"{}\")", path.display())), "{path:?}: {sb}");
    }
    let common =
        std::fs::canonicalize(scratch.layout.clone_root(&scratch.target).join(".git")).unwrap();
    for never in [common.clone(), common.join("refs"), common.join("logs"), scratch.layout.shell()]
    {
        assert!(!sb.contains(&format!("(subpath \"{}\")", never.display())), "{never:?}: {sb}");
    }
    assert!(sb.contains("(subpath \"/Volumes/shared-scratch\")"), "[fence] allow: {sb}");
    assert!(sb.contains("com.apple.dnssd.service"), "{sb}");
    assert!(sb.contains(r#"(regex #"/\.opencode(/|$)")"#), "project config at any depth: {sb}");
    assert!(sb.contains(r#"(regex #"/opencode\.jsonc(/|$)")"#), "{sb}");

    let said: Vec<&str> = worker.notices.iter().map(|(_, text)| text.as_str()).collect();
    assert!(said.iter().any(|t| t.contains("fleetor's sandbox profile") && t.contains("D-239")));
    assert!(
        worker
            .notices
            .iter()
            .any(|(level, text)| *level == NoticeLevel::Warn && text.contains("[fence] host")),
        "{said:?}"
    );
}

/// Places an opencode worker under `FLEETOR_PROBE_ROOT` on the real HOME and
/// leaves it, for the D-239 live probe. Not part of the suite.
#[test]
#[ignore]
fn probe_place_opencode_worker() {
    use fleetor_shell::placement::opencode::opencode;

    let Ok(root) = std::env::var("FLEETOR_PROBE_ROOT") else { return };
    let root = PathBuf::from(root);
    let target = root.join("repo");
    std::fs::create_dir_all(&target).unwrap();
    init_repo(&target);
    let layout = Layout::under(root.join("state"));
    let host = Host {
        fleet_bin: Some(root.join("fleet")),
        operator_logins: vec![(opencode().spec().name, placement::OperatorLogin::new())],
        operator_home: std::env::var_os("HOME").map(PathBuf::from),
        ..Host::bare()
    };
    let placed = placement::place(
        PaneSpec::worker(1, opencode()),
        &layout,
        &host,
        &target,
        &PaneContext::baked(),
    )
    .expect("worker");
    println!("config {}", layout.pane_config(&sessions(), PaneId::Worker(1)).display());
    println!("socket {}", layout.socket().display());
    println!("{:?}", placed.command);
}

/// D-338, D-339: under the seat's real sandbox, a worker's command commits on its
/// own branch and writes the fleet's cargo home, and cannot move another branch
/// or write the pid registry, the guardrail journal or another seat's HOME.
fn assert_fences(scratch: &Scratch, run: &dyn Fn(&str) -> std::process::Output) {
    let worktree = scratch.layout.worktree(&scratch.target, &sessions(), 1);
    let shell = scratch.layout.shell();
    std::fs::create_dir_all(shell.join("cargo")).unwrap();
    let ok = |command: &str| {
        let out = run(command);
        assert!(out.status.success(), "{command}: {}", String::from_utf8_lossy(&out.stderr));
    };
    let refused = |command: &str| assert!(!run(command).status.success(), "{command} got through");

    let git = "git -c user.name=w -c user.email=w@x -c commit.gpgsign=false";
    std::fs::write(worktree.join("work.txt"), "done\n").unwrap();
    ok(&format!("{git} add work.txt && {git} commit -q -m work"));
    ok(&format!("touch {}", shell.join("cargo").join("probe").display()));
    refused("git update-ref refs/heads/main HEAD");
    refused("git update-ref refs/heads/new-branch HEAD");
    refused(&format!("touch {}", shell.join("panes.pids").display()));
    refused(&format!("touch {}", shell.join("guardrail.jsonl").display()));
    refused(&format!("touch {}", scratch.layout.worker_home(2).join("probe").display()));

    // D-336: nothing under the operator's HOME but what the seat needs.
    let operator = scratch.root.join("operator-home");
    for (rel, text) in [
        (".netrc", "machine x"),
        (".aws/credentials", "key"),
        (".cargo/credentials.toml", "token"),
        (".local/share/opencode/auth.json", "{}"),
        ("other-project/.env", "SECRET=1"),
    ] {
        let file = operator.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        refused(&format!("head -c1 {}", file.display()));
    }
    refused(&format!("ls {}", operator.join("other-project").display()));
    refused(&format!("ls {}", operator.display()));
    let clone = scratch.layout.clone_root(&scratch.target);
    ok(&format!("head -c1 {}", clone.join(".git").join("HEAD").display()));
    ok("git log -1 --oneline && cat work.txt");
    std::fs::write(worktree.join("hello.c"), "int main(void) { return 0; }\n").unwrap();
    ok("/usr/bin/cc hello.c -o hello && ./hello");

    // D-368: no worker reaches a service on the operator's loopback, proxied or not.
    let port = local_service();
    refused(&format!("curl -s -m3 --fail http://127.0.0.1:{port}/"));
    refused(&format!("curl -s -m3 --fail --noproxy '*' http://127.0.0.1:{port}/"));
    refused(&format!("curl -s -m3 --fail http://localhost:{port}/"));
}

/// A loopback HTTP service that answers every request with 200, on a free port.
fn local_service() -> u16 {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0u8; 1024]);
            let _ = stream.write_all(b"HTTP/1.0 200 OK\r\ncontent-length: 2\r\n\r\nok");
        }
    });
    let answered = std::process::Command::new("curl")
        .args(["-s", "-m3", "--fail", &format!("http://127.0.0.1:{port}/")])
        .output()
        .unwrap();
    assert!(answered.status.success(), "the service answers outside the sandbox");
    port
}

/// The environment a worker's commands get that matters here: its own HOME, the system PATH.
fn seat_env(command: &mut std::process::Command, scratch: &Scratch) {
    command.env("HOME", scratch.layout.worker_home(1)).env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
}

fn place_two(scratch: &Scratch, harness: &'static dyn fleetor_shell::placement::harness::Harness) {
    init_repo(&scratch.target);
    let fleet = scratch.root.join("fleet");
    let host = Host {
        operator_logins: vec![(harness.spec().name, placement::OperatorLogin::new())],
        ..host_for_worker(&fleet)
    };
    for slot in [1, 2] {
        placement::place(
            PaneSpec::worker(slot, harness),
            &scratch.layout,
            &host,
            &scratch.target,
            &PaneContext::baked(),
        )
        .expect("worker");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn the_opencode_profile_fences_a_workers_reads_and_writes() {
    let scratch = Scratch::outside_temp("oc-writes");
    place_two(&scratch, fleetor_shell::placement::opencode::opencode());
    let profile =
        scratch.layout.pane_config(&sessions(), PaneId::Worker(1)).join("fleet-sandbox.sb");
    let worktree = scratch.layout.worktree(&scratch.target, &sessions(), 1);
    assert_fences(&scratch, &|command| {
        let mut run = std::process::Command::new("/usr/bin/sandbox-exec");
        run.arg("-f").arg(&profile).args(["/bin/zsh", "-f", "-c", command]).current_dir(&worktree);
        seat_env(&mut run, &scratch);
        run.output().unwrap()
    });
    let _ = std::fs::remove_dir_all(&scratch.root);
}

/// The same fence through `codex sandbox` and the seat's own config; skipped where
/// codex is not installed.
#[cfg(target_os = "macos")]
#[test]
fn the_codex_profile_fences_a_workers_reads_and_writes() {
    let Some(codex) = which("codex") else { return };
    let scratch = Scratch::outside_temp("codex-writes");
    place_two(&scratch, fleetor_shell::placement::codex::codex());
    let config = scratch.layout.pane_config(&sessions(), PaneId::Worker(1));
    let worktree = scratch.layout.worktree(&scratch.target, &sessions(), 1);
    assert_fences(&scratch, &|command| {
        let mut run = std::process::Command::new(&codex);
        run.args(["sandbox", "-P", "fleet", "-C"])
            .arg(&worktree)
            .args(["--", "/bin/zsh", "-f", "-c", command]);
        // The launcher keeps this PATH to find codex; the commands name their tools.
        run.env("HOME", scratch.layout.worker_home(1));
        run.env("CODEX_HOME", &config).output().unwrap()
    });
    let _ = std::fs::remove_dir_all(&scratch.root);
}

/// #244: codex re-execs its own binary under the fleet profile, through the
/// operator's link chain. Skipped where codex is not installed.
#[cfg(target_os = "macos")]
#[test]
fn a_codex_worker_can_exec_its_own_binary_under_the_fleet_profile() {
    let codex = fleetor_shell::placement::codex::codex();
    let discovered = Host::discover();
    let (Some(bin), Some(home)) =
        (discovered.harness_bin(codex).map(Path::to_path_buf), discovered.operator_home.clone())
    else {
        return;
    };
    let scratch = Scratch::outside_temp("codex-exec");
    init_repo(&scratch.target);
    let host = Host {
        fleet_bin: Some(scratch.root.join("bin").join("fleet")),
        operator_logins: vec![(codex.spec().name, placement::OperatorLogin::new())],
        operator_home: Some(home),
        ..discovered
    };
    placement::place(
        PaneSpec::worker(1, codex),
        &scratch.layout,
        &host,
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("worker");
    let out = std::process::Command::new(&bin)
        .args(["sandbox", "-P", "fleet", "-C"])
        .arg(scratch.layout.worktree(&scratch.target, &sessions(), 1))
        .arg("--")
        .arg(&bin)
        .arg("--version")
        .env("HOME", scratch.layout.worker_home(1))
        .env("CODEX_HOME", scratch.layout.pane_config(&sessions(), PaneId::Worker(1)))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&scratch.root);
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|dir| Path::new(dir).join(name))
        .find(|path| path.is_file())
}

/// D-336 measured: with the real HOME fenced, a worker still builds Rust through
/// the fleet's toolchain mirror. Skipped where this machine has no rustup.
#[cfg(target_os = "macos")]
#[test]
fn the_opencode_profile_still_builds_rust_with_the_real_home_fenced() {
    let discovered = Host::discover();
    let (Some(toolchain), Some(home)) = (discovered.toolchain, discovered.operator_home) else {
        return;
    };
    let opencode = fleetor_shell::placement::opencode::opencode();
    let scratch = Scratch::outside_temp("oc-rust");
    init_repo(&scratch.target);
    let host = Host {
        fleet_bin: Some(scratch.root.join("bin").join("fleet")),
        operator_logins: vec![(opencode.spec().name, placement::OperatorLogin::new())],
        operator_home: Some(home),
        toolchain: Some(toolchain),
        ..Host::bare()
    };
    placement::place(
        PaneSpec::worker(1, opencode),
        &scratch.layout,
        &host,
        &scratch.target,
        &PaneContext::baked(),
    )
    .expect("worker");
    let worktree = scratch.layout.worktree(&scratch.target, &sessions(), 1);
    std::fs::create_dir_all(worktree.join("src")).unwrap();
    std::fs::write(
        worktree.join("Cargo.toml"),
        "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(worktree.join("src/main.rs"), "fn main() {}\n").unwrap();
    let shell = scratch.layout.shell();
    let profile =
        scratch.layout.pane_config(&sessions(), PaneId::Worker(1)).join("fleet-sandbox.sb");
    let build = |sandboxed: bool| {
        let mut command = std::process::Command::new(if sandboxed {
            "/usr/bin/sandbox-exec"
        } else {
            "/bin/zsh"
        });
        if sandboxed {
            command.arg("-f").arg(&profile).arg("/bin/zsh");
        }
        command
            .args(["-f", "-c", "cargo build --offline && ./target/debug/probe && cargo clean -q"])
            .current_dir(&worktree)
            .env("HOME", scratch.layout.worker_home(1))
            .env("CARGO_HOME", shell.join("cargo"))
            .env("RUSTUP_HOME", shell.join("rustup"))
            .env("PATH", format!("{}:/usr/bin:/bin", shell.join("cargo").join("bin").display()))
            .output()
            .unwrap()
    };
    // The same build without the fence must work first (D-480), so a failure
    // below is the fence's.
    let bare = build(false);
    assert!(
        bare.status.success(),
        "the fleet's toolchain mirror does not build even unsandboxed: {}{}",
        String::from_utf8_lossy(&bare.stdout),
        String::from_utf8_lossy(&bare.stderr)
    );
    let out = build(true);
    assert!(
        out.status.success(),
        "{:?}\nstdout: {}\nstderr: {}\nsandbox denials:\n{}\nprofile:\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
        sandbox_denials(),
        std::fs::read_to_string(&profile).unwrap_or_default(),
    );
    let _ = std::fs::remove_dir_all(&scratch.root);
}

/// The kernel's sandbox refusals from the last two minutes, for a failure message.
#[cfg(target_os = "macos")]
fn sandbox_denials() -> String {
    let out = std::process::Command::new("/usr/bin/log")
        .args([
            "show",
            "--last",
            "2m",
            "--style",
            "compact",
            "--predicate",
            "sender == \"Sandbox\"",
        ])
        .output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let ours = |l: &&str| {
        l.contains("deny")
            && ["file-read", "file-write", "process-exec"].iter().any(|k| l.contains(k))
    };
    let denials: Vec<&str> = text.lines().filter(ours).collect();
    denials[denials.len().saturating_sub(40)..].join("\n")
}

/// D-481: opencode's plugin hands every tool call to the guardrail, so its read,
/// glob, grep and list meet the HOME fence too, symlinks resolved.
#[test]
fn an_opencode_workers_file_reads_meet_the_home_fence() {
    let opencode = fleetor_shell::placement::opencode::opencode();
    let scratch = Scratch::new("oc-reads");
    place_two(&scratch, opencode);
    let plugin = std::fs::read_to_string(
        scratch
            .layout
            .pane_config(&sessions(), PaneId::Worker(1))
            .join(opencode.spec().guardrail.settings_file),
    )
    .unwrap();
    let line = plugin.lines().find(|l| l.starts_with("const COMMAND = ")).expect("the command");
    let command: String =
        serde_json::from_str(line.trim_start_matches("const COMMAND = ")).unwrap();
    let worktree = scratch.layout.worktree(&scratch.target, &sessions(), 1);
    let other = scratch.root.join("operator-home").join("other-project");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("notes.md"), "other\n").unwrap();
    std::os::unix::fs::symlink(&other, worktree.join("peek")).unwrap();
    let refused = |tool: &str, input: serde_json::Value| {
        use std::io::Write;
        let payload =
            serde_json::json!({ "tool_name": tool, "tool_input": input, "cwd": worktree });
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", &command])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(payload.to_string().as_bytes()).unwrap();
        let answer: serde_json::Value =
            serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap();
        answer["hookSpecificOutput"]["permissionDecision"] == "deny"
    };
    assert!(!refused("read", serde_json::json!({ "filePath": worktree.join("README.md") })));
    assert!(refused("read", serde_json::json!({ "filePath": worktree.join("peek/notes.md") })));
    assert!(refused("read", serde_json::json!({ "filePath": other.join("notes.md") })));
    assert!(refused("glob", serde_json::json!({ "pattern": "*", "path": worktree.join("peek") })));
    assert!(refused("grep", serde_json::json!({ "pattern": "x", "path": other })));
    assert!(refused("list", serde_json::json!({ "path": other })));
    assert!(!refused("grep", serde_json::json!({ "pattern": "x" })), "no path: the worktree");
}

/// D-508: a seat with a handover starts every harness with its brief and then the
/// handover, wherever that harness reads its brief from.
#[test]
fn a_moved_workers_handover_reaches_each_harness_after_its_brief() {
    for name in ["claude-code", "codex", "opencode"] {
        let harness = placement::harness::by_name(name).unwrap();
        let scratch = Scratch::new(&format!("handover-{name}"));
        init_repo(&scratch.target);
        let seat = scratch.layout.pane_config(&sessions(), PaneId::Worker(2));
        std::fs::create_dir_all(&seat).unwrap();
        std::fs::write(seat.join("handover-1.md"), "HANDOVER-MARK").unwrap();
        let host = Host {
            fleet_bin: Some(scratch.root.join("bin").join("fleet")),
            operator_logins: vec![(harness.spec().name, placement::OperatorLogin::new())],
            operator_home: Some(scratch.root.join("home")),
            ..Host::bare()
        };
        std::fs::create_dir_all(scratch.root.join("home")).unwrap();
        let placed = placement::place(
            PaneSpec::worker(2, harness),
            &scratch.layout,
            &host,
            &scratch.target,
            &PaneContext::baked(),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));

        let mut read: Vec<String> =
            placed.command.get_argv().iter().map(|a| a.to_string_lossy().into_owned()).collect();
        for file in std::fs::read_dir(&seat).unwrap().flatten() {
            if file.file_name() != "handover-1.md" {
                read.extend(std::fs::read_to_string(file.path()));
            }
        }
        let brief = read
            .iter()
            .find(|text| text.contains("HANDOVER-MARK"))
            .unwrap_or_else(|| panic!("{name} was not given the handover"));
        let (own, _) = brief.split_once("HANDOVER-MARK").unwrap();
        assert!(own.contains("You are `worker-2`"), "{name}: its own brief comes first");
        // What the run keeps is what the seat was handed (D-516).
        let kept = &placed.instructions;
        assert!(kept.contains("You are `worker-2`") && kept.contains("HANDOVER-MARK"), "{name}");
    }
}
