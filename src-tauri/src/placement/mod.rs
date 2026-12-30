//! Where a pane is placed: the one module that owns the order a pane is brought
//! up in (WP-21, D1–D3).
//!
//! Bringing a pane up is a sequence with a strict order — resolve the working
//! directory, seed the pane's configuration for that exact directory, install the
//! write guardrail, record the gauge source, build the command. Before this module
//! **no module owned that order**, so it was improvised at every call site: once
//! as a long match in [`crate::fleet`] with no tests, and once again in the
//! write-guardrail test, which needed the sequence, could not call it, retyped it
//! by hand and left a step out.
//!
//! ## The one rule
//!
//! **Nothing in here reads the process.** No home directory, no environment
//! variable, no configuration path resolved mid-call. Everything arrives in the
//! [`Layout`], the [`Host`], the target or the [`PaneContext`]. That is not a
//! style preference — it is the whole reason this module can be tested. The old
//! sequence bottomed out in functions that read the operator's real `$HOME` at
//! call time and took no argument, so it could only ever be run against the
//! operator's own installation.
//!
//! Two consequences follow, and both are load-bearing:
//!
//!  - **Every filesystem effect is confined to the layout it was handed.** Placing
//!    a pane against a scratch layout writes its configuration seed and its
//!    guardrail policy inside that directory and nowhere else, so the identical
//!    code path that runs in production runs in a test.
//!  - **Notices are returned, not emitted.** [`Placed::notices`] carries
//!    `(level, text)` pairs for the caller to put on the Activity feed — the same
//!    shape [`crate::prompts`] and [`crate::guardrail`] already use, and the reason
//!    this module needs no store.
//!
//! ## What is here yet
//!
//! [`PaneSpec`] has two variants: `orch` and a worker — every pane kind that can
//! exist today. Every one of them works, which is the
//! rule this module keeps: a variant that existed but errored would be a trap of
//! exactly the kind `building.md` §6 names, since the obvious next move on
//! finding one is to point it at something live.
//!
//! ## The one thing this module decides and does not do
//!
//! [`machine_notices`] says what a machine is missing — a `fleet` binary, a rustup
//! — and the caller emits it *before* calling [`place`]. That split is ordering,
//! not an exception to the rules above: those lines have to reach the operator even
//! when the placement that follows returns `Err`, and a machine with no worker key
//! would otherwise be told only about the key. The sentences and the conditions are
//! here; only the emit is out there.

use std::path::{Path, PathBuf};

use fleetor_core::event::NoticeLevel;
use fleetor_core::pane::PaneId;
use portable_pty::CommandBuilder;

use crate::context_gauge::{self, TranscriptSource};
use crate::guardrail;
use crate::prompts::PaneContext;

/// How a pane's `claude` process is shaped — **an internal of this module** since
/// D-075.
///
/// It was a sibling of `placement` while the improvised bring-up sequence still
/// existed and could call it. Every seeding and command-building function in it
/// has exactly one caller, which is `placement`, so the seam it presented was
/// hypothetical rather than real: those items are `pub(super)` and the module is a
/// child, which together mean nothing outside this file can call them at all — let
/// alone call them in the wrong order.
pub mod spawn;

/// What a harness *is* — the fourteen checkpoints, answered once per vendor
/// (WP-25, M23, C17).
///
/// It lives here rather than in a crate of its own for the reason M23 records:
/// almost every vendor-specific reference in this codebase is already inside
/// `placement` and [`crate::guardrail`], so a crate would invert the dependency
/// direction and pull the guardrail, delivery, the orphan sweep and the context
/// gauge in behind it.
///
/// **Nothing outside this module reads a field of it yet.** It is the expand half
/// of a wide refactor: the literals in [`spawn`] and its siblings are still what
/// runs, and this is the form they move onto. See the module's own doc comment for
/// what that means and what is asserted in the meantime.
pub mod harness;
pub mod login_sweep;

/// **Codex — the second harness's answers, and the first non-Claude one** (WP-25
/// phase 2, #26).
///
/// It is deliberately **not registered** while phase 2 is in flight: the
/// conformance suite's exit condition is one harness until every checkpoint has
/// landed, and #33 is the single moment codex joins the registry. See the module's
/// own header for which checkpoints are answered and which are still their own
/// ticket's.
pub mod codex;

/// Claude Code's answers: its spec, its `Harness` impl, its diagnostic and its formats.
pub mod claude_code;

pub mod opencode;

mod json_seed;

pub use harness::{Harness, HarnessSpec, OperatorLogin, Seed};

// --- the layout ---------------------------------------------------------------

/// Where this fleet lives on disk (D1).
///
/// One value replacing the free functions that each re-derived the same tree from
/// the operator's real `$HOME`. It is a path and nothing else — deliberately not
/// also a place to keep what the machine has, which is [`Host`]'s job (D12): a
/// layout that also held a secret would no longer be a layout, and a path and a
/// credential have different lifetimes.
///
/// **Two real constructors**, so the seam is not hypothetical:
/// [`Layout::for_operator`] in production and [`Layout::under`] over any directory
/// a test hands it.
/// Relocates the whole state root (D-220).
pub const TEST_ROOT_ENV: &str = "FLEETOR_TEST_ROOT";

#[derive(Clone, Debug)]
pub struct Layout {
    root: PathBuf,
}

impl Layout {
    /// Production: the operator's `~/.fleetor`, or `$FLEETOR_TEST_ROOT` when set
    /// (D-220). No pane inherits that variable: `spawn` removes it.
    ///
    /// **The one process-global read in the whole placement story, and it is
    /// deliberately out here rather than inside [`place`].**
    pub fn for_operator() -> Self {
        Self::from_env(std::env::var_os(TEST_ROOT_ENV), std::env::var_os("HOME"))
    }

    fn from_env(test_root: Option<std::ffi::OsString>, home: Option<std::ffi::OsString>) -> Self {
        if let Some(root) = test_root.filter(|r| !r.is_empty()) {
            return Self { root: PathBuf::from(root) };
        }
        let home = home.map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        Self { root: home.join(".fleetor") }
    }

    /// A test's: any directory at all. Everything below is derived from it, so a
    /// placement run against this layout cannot reach outside it.
    pub fn under(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The operator-facing root: holds `config.json` and the seeded testbed.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// State root, out of the user's repo so `rm -rf ~/.fleetor/_shell` fully
    /// undoes it (Tier-1 boundary).
    pub fn shell(&self) -> PathBuf {
        self.root.join("_shell")
    }

    /// The seeded project the fleet falls back to when no target is configured.
    pub fn testbed(&self) -> PathBuf {
        self.root.join("testbed")
    }

    /// Where the operator names the repo the fleet should work on. One file, so
    /// there is one place an operator looks and one place `rm -rf ~/.fleetor`
    /// removes (Tier 1.1).
    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }

    /// The fleet unix socket the `fleet` CLI dials.
    pub fn socket(&self) -> PathBuf {
        self.shell().join("fleet.sock")
    }

    /// One target's directory: a sibling of the shell and the runs archive, so
    /// it outlives both and sits outside every pane's write-guardrail roots.
    pub fn target_dir(&self, target: &Path) -> PathBuf {
        self.root.join("targets").join(target_slug(target))
    }

    /// The target's task store (D-100).
    pub fn task_store(&self, target: &Path) -> PathBuf {
        self.target_dir(target).join("tasks.db")
    }

    /// One pane's `CLAUDE_CONFIG_DIR`, by run and pane name.
    ///
    /// Deliberately *not* the Phase-2 `cc-config/worker-*` dirs: those were built
    /// by headless `-p` runs and carry no onboarding keys at all, which is
    /// precisely L1 (`docs/notes/tui-spawn-notes.md` §1).
    ///
    /// Every pane with a config dir lives under this one root, `orch` included
    /// since WP-14 — which is what makes rotation archive `orch`'s transcript with
    /// no code of its own: it already walks the run's directory.
    ///
    /// **The [`SessionsId`] is an argument rather than a field on [`Layout`]**
    /// (WP-27, R4). A run's sessions are a directory the way its events are a
    /// database, so the id is part of the path — but it is *this run's* id, not a
    /// fact about where the fleet lives, and a `Layout` that carried it would be
    /// a path value that silently means a different path per run. Passing it
    /// makes every call site name the run it is placing, and makes forgetting one
    /// a compile error rather than a pane quietly seeded into the wrong run's
    /// directory.
    pub fn pane_config(&self, sessions: &SessionsId, pane: PaneId) -> PathBuf {
        pane_config_run(&self.shell(), sessions).join(pane.to_string())
    }

    /// A worker's private `HOME` (WP-08, the Fence): `~/.ssh`, the operator's real
    /// Claude config and shell profiles stop being reachable *by name* once this is
    /// what `HOME` resolves to instead. A natural sibling of `pane-config` and
    /// `worktrees` — same `_shell` root, same per-slot layout — and, like both of
    /// those, still under `~/.fleetor`, so `rm -rf ~/.fleetor` still removes
    /// everything fleetor made (Tier 1.1).
    pub fn worker_home(&self, slot: fleetor_core::pane::Slot) -> PathBuf {
        self.shell().join("home").join(format!("worker-{slot}"))
    }

    /// The fleet's own `CARGO_HOME` and `RUSTUP_HOME` (D-069, the Fence's reversal
    /// condition exercised as written).
    ///
    /// **One pair, shared by every worker**, not one per slot: a build's registry
    /// cache is the same cache for all of them, two concurrent builds serialize on
    /// cargo's own package lock rather than corrupting anything, and the per-worker
    /// state that does need separating — `target/` — already lives in each
    /// worktree.
    ///
    /// Under `_shell` for the reason everything else here is: whatever a build
    /// downloads, however large, `rm -rf ~/.fleetor` reaches it (Tier 1.1).
    /// Pointing either of these at the operator's real `~/.cargo` or `~/.rustup`
    /// would make that sentence false — measured in `docs/notes/fence-notes.md`,
    /// arms 6b and 7b.
    pub fn fleet_toolchain(&self) -> spawn::FleetToolchain {
        spawn::FleetToolchain {
            cargo_home: self.shell().join("cargo"),
            rustup_home: self.shell().join("rustup"),
        }
    }

    /// fleetor's own copy of one target and every fleet's worktrees (D-362).
    pub fn project_dir(&self, target: &Path) -> PathBuf {
        self.root.join("projects").join(target_slug(target))
    }

    /// The clone every fleet on `target` works in; the operator's folder is only its origin (D-362).
    pub fn clone_root(&self, target: &Path) -> PathBuf {
        self.project_dir(target).join("repo")
    }

    fn fleet_worktrees(&self, target: &Path, sessions: &SessionsId) -> PathBuf {
        self.project_dir(target).join("worktrees").join(sessions.as_str())
    }

    /// A worker's own checkout, per target and session (R23, D-362).
    pub fn worktree(
        &self,
        target: &Path,
        sessions: &SessionsId,
        slot: fleetor_core::pane::Slot,
    ) -> PathBuf {
        self.fleet_worktrees(target, sessions).join(format!("worker-{slot}"))
    }

    /// The fleet's integration worktree, named in orch's brief as `{integration}` (D-223, D-362).
    pub fn integration_worktree(&self, target: &Path, sessions: &SessionsId) -> PathBuf {
        self.fleet_worktrees(target, sessions).join("integration")
    }

    /// orch's cwd: its own detached checkout, stable for the lineage (D-362).
    pub fn orch_worktree(&self, target: &Path, sessions: &SessionsId) -> PathBuf {
        self.fleet_worktrees(target, sessions).join("orch")
    }
}

/// The root every pane's `CLAUDE_CONFIG_DIR` lives under — **the one spelling of
/// it in the whole shell** (D1, D-075).
///
/// There were four before this ticket, each `shell.join("pane-config")` written
/// out again: [`Layout::pane_config`], [`crate::guardrail::policy_dir`], and the
/// two transcript scans in [`crate::runs`]. That is not a style complaint. The
/// four are not independent facts — the guardrail denies writes to exactly the
/// directory the layout puts configs in, and rotation archives a transcript by
/// walking exactly that directory — so a rename that reached three of them would
/// leave a fleet whose panes can write their own hook policy, or whose
/// orchestrator's transcript stops being archived, and no test would notice.
///
/// Takes the `_shell` path rather than the whole [`Layout`], because the two
/// callers outside this module hold one and not the other; every one of them now
/// derives the name from here instead of restating it.
pub(crate) fn pane_config_root(shell: &Path) -> PathBuf {
    shell.join("pane-config")
}

/// **Which run's seat directories** — the level WP-27 added under the root above
/// (R4).
///
/// A run's sessions are a directory the way its events are a database: the same
/// physical separation D-058 rests on, with no query and no vendor schema
/// involved, which is what keeps "archive only this run's sessions" from needing
/// a mtime window on one harness and a SQL extraction on another.
///
/// **The root above deliberately did not move.** The guardrail denies writes to
/// `pane_config_root` and must go on denying *every* run's directory, so it stays
/// pointed at the parent; only the two things that mean "this run" — placement's
/// seeding and rotation's harvest — take an id. That is the same argument the
/// root's own header makes about its four callers, applied one level down.
pub(crate) fn pane_config_run(shell: &Path, sessions: &SessionsId) -> PathBuf {
    pane_config_root(shell).join(sessions.as_str())
}

/// Which run's seat directories a placement or a harvest is talking about
/// (WP-27, R4).
///
/// **A newtype rather than a `&str`, and it earns the ceremony.** The two things
/// that take one — seeding a pane's config dir and archiving a run's sessions —
/// sit beside calls carrying a run *archive* id, a pane name and a target slug,
/// all of them strings. Passing the wrong one would put a reopened pane in a
/// directory that exists and is not its own: a pane that comes up, renders
/// somebody else's session, and reports nothing wrong.
///
/// **For a reopened run this is the parent's id, not the child's** (R4, R15). A
/// lineage shares one directory, so the value here is the lineage root's — which
/// is why `manifest.json` records it per run rather than deriving it from the run
/// id, and why R15 can delete a lineage's sessions by asking which runs name it.
/// The id a [`PaneContext`](crate::prompts::PaneContext) carries before a run has
/// assigned one. Production overwrites it at the one place a fleet boots; a test
/// that places panes without booting one lands here, which is why the tests spell
/// it through this constant rather than repeating the literal.
pub const UNASSIGNED_SESSIONS: &str = "unassigned";

/// The branch prefix a [`PaneContext`](crate::prompts::PaneContext) carries
/// before a run has named a target, for [`UNASSIGNED_SESSIONS`]' reason (R26).
pub const UNASSIGNED_BRANCH_PREFIX: &str = "fleet/unassigned/unassigned";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionsId(String);

impl SessionsId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for SessionsId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The directory name a target's worktrees live under: its own name plus a short
/// hash of its absolute path, so two repos called `api` do not collide.
pub(crate) fn target_slug(target: &Path) -> String {
    let canonical = target.canonicalize().unwrap_or_else(|_| target.to_path_buf());
    let name = canonical.file_name().and_then(|n| n.to_str()).unwrap_or("repo");
    let mut hash = 0u32;
    for byte in canonical.to_string_lossy().bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(byte as u32);
    }
    format!("{name}-{:04x}", hash & 0xFFFF)
}

/// **The one spelling of a worker's branch name** (R26), and the prefix every
/// worker on a target shares.
///
/// It lives beside [`target_slug`] because it is the same fact — a branch is
/// named for the target it came from — and it is a function rather than a
/// `format!` at each site for D-075's reason: the brief and `git worktree add`
/// must agree, and they did not. D-067 put the slug in the branch name and the
/// briefs went on naming `fleet/worker-N` for a month, because nothing compared
/// them (R25).
pub(crate) fn worker_branch_prefix(target: &Path, sessions: &SessionsId) -> String {
    format!("fleet/{}/{}", target_slug(target), sessions.as_str())
}

/// The branch one worker's worktree is checked out on.
pub(crate) fn worker_branch(
    target: &Path,
    sessions: &SessionsId,
    slot: fleetor_core::pane::Slot,
) -> String {
    format!("{}/worker-{slot}", worker_branch_prefix(target, sessions))
}

/// The fleet's integration branch, in the clone (D-362).
pub(crate) fn integration_branch(target: &Path, sessions: &SessionsId) -> String {
    format!("{}/integration", worker_branch_prefix(target, sessions))
}

// --- the host -----------------------------------------------------------------

/// What this machine has (D12).
///
/// The layout answers *where this fleet writes*; this answers *what is out there
/// to find* — the operator's Rust toolchain, the built `fleet` binary, the worker
/// API key, and the stand-in pane override. Two
/// concepts, two names.
///
/// **Discovered per spawn, not once at bootstrap (D13.)** This is what the code
/// did before this module existed — the toolchain, the binary and the key were all
/// resolved at each spawn — and preserving it is what keeps this refactor pure. It
/// is also the better semantics: installing a toolchain or adding an `.env`
/// mid-session takes effect on the next pane restart rather than being invisible
/// until relaunch. The cost is a handful of filesystem checks, six times a session.
///
/// **Three real constructors:** [`Host::discover`] reads the machine on the spawn
/// path, [`Host::discover_for_the_gate`] reads it *and* asks each harness what it
/// makes of it, and [`Host::bare`] describes a machine that has nothing — which is
/// how "no toolchain means those settings are absent rather than empty" becomes a
/// case a test can express.
///
/// **The split between the first two is where the cost lives**, and it is the shape
/// of C8. Everything [`Host::discover`] reads is a filesystem check; the harness
/// diagnosis is a subprocess and a live provider reachability request, so it belongs
/// on the one screen the operator is already waiting on and nowhere near a pty.
#[derive(Clone, Debug, Default)]
pub struct Host {
    /// The built `fleet` binary, or `None` when this machine has none. A pane
    /// without it looks alive and cannot talk.
    pub fleet_bin: Option<PathBuf>,
    /// The stand-in pane program (`FLEETOR_PANE_CMD`), when one is set. Replaces
    /// `claude` and drops its flags — a stand-in is not obliged to understand them.
    pub pane_program: Option<String>,
    /// The operator's own `HOME`. `orch` is the operator's own `claude`, so its
    /// PATH gets rungs derived from this; a worker's deliberately does not.
    pub operator_home: Option<PathBuf>,
    /// The `PATH` the application itself was launched with.
    pub inherited_path: String,
    /// The operator's login-shell `PATH`, or empty when it could not be resolved (D-192).
    pub operator_path: String,
    /// The directory of each harness binary found on the orch PATH: all a worker's
    /// PATH takes from the operator's tools (D-193).
    pub harness_dirs: Vec<PathBuf>,
    /// The absolute path of each harness binary, as found on the orch PATH, by [`HarnessSpec::name`] (not canonicalized: vendors retarget and prune the symlink target),
    /// resolved once at discovery on the orch PATH. A pane launches this path, never
    /// the bare name, so a binary planted earlier on a later worker PATH cannot
    /// hijack it (#96, D-240).
    pub harness_bins: Vec<(&'static str, PathBuf)>,
    /// The fleet's own state root. A harness found inside it is never launched or
    /// put on a PATH: workers can write there (D-240).
    pub fleet_root: Option<PathBuf>,
    /// Inherited variable names that look like secrets; no worker gets them (D-131).
    pub inherited_secrets: Vec<String>,
    /// The operator's rustup, or `None` on a machine with no toolchain at all.
    pub toolchain: Option<spawn::OperatorToolchain>,
    /// **What each harness reports about this machine — login state, account
    /// shape, model list and resolved posture** (WP-25 #34; C8, C14).
    ///
    /// Here rather than inside `placement`'s bring-up sequence because these are
    /// machine facts: the same kind of fact as the toolchain, the built `fleet`
    /// binary and the worker key, and the same reason for being on this value.
    /// Login state is a property of the operator's installation, it changes when
    /// they log in, and reading it means running a subprocess — none of which a
    /// function that must run identically against a scratch directory may do.
    /// **This is what preserves the module's one rule** rather than an exception
    /// to it.
    ///
    /// **Empty on the spawn path, and populated only at the gate.** [`Host::discover`]
    /// leaves it empty; [`Host::discover_for_the_gate`] fills it. The probe makes a
    /// live provider reachability request, so a spawn path that took it would put a
    /// network round trip between a click and a pty (C8). Asserted in
    /// `tests/placement_reads_nothing.rs`, not promised.
    ///
    /// **A `Vec` keyed by harness rather than a field per vendor**, so a second
    /// harness's readiness is a second entry rather than a second field — and so
    /// nothing in the type says codex. Only [`Host::discover_for_the_gate`] names a
    /// vendor, for the reason it gives.
    pub harnesses: Vec<harness::HarnessReadiness>,
    /// **The operator's own login for each harness that has one on this machine**
    /// (C73, C75) — what a plan-backed seat spends.
    ///
    /// Keyed by [`HarnessSpec::name`](harness::HarnessSpec), the way
    /// [`harnesses`](Self::harnesses) is, so a third harness is a third entry.
    ///
    /// **Filled by [`Host::discover`], unlike [`harnesses`](Self::harnesses).**
    /// The two are read at different moments for a measured reason: a harness
    /// *diagnosis* is a subprocess plus a live network round trip, which is why it
    /// waits for the gate — a credential read is a local file or one `security`
    /// call, and it must be on the spawn path because that is where the value is
    /// needed. Both are [`Host`]'s kind of fact: a property of the operator's
    /// installation, changing when they log in, requiring a read that
    /// [`crate::placement`]'s one rule forbids everywhere else.
    ///
    /// **This is the moment the credential is reachable at all.** fleetor is
    /// unsandboxed here; a fenced pane is not, and cannot do this for itself
    /// (`plan-worker-notes.md` §2).
    pub operator_logins: Vec<(&'static str, harness::OperatorLogin)>,
}

impl Host {
    /// Read this machine. Every field resolved the way the spawn path resolved it
    /// before this value existed, at the same moment it did (D13).
    pub fn discover() -> Self {
        let mut host = Self {
            fleet_bin: spawn::fleet_bin_path(),
            pane_program: spawn::pane_program(),
            operator_home: std::env::var_os("HOME").map(PathBuf::from),
            inherited_path: std::env::var("PATH").unwrap_or_default(),
            operator_path: spawn::login_shell_path().unwrap_or_default(),
            harness_dirs: Vec::new(),
            harness_bins: Vec::new(),
            fleet_root: Some(Layout::for_operator().root().to_path_buf()),
            inherited_secrets: {
                let mut names: Vec<String> = std::env::vars_os()
                    .filter_map(|(k, _)| k.into_string().ok())
                    .filter(|k| spawn::looks_like_a_secret(k))
                    .collect();
                names.sort();
                names
            },
            toolchain: spawn::operator_toolchain(),
            // **Empty, and that is the ticket.** Everything above is a filesystem
            // check costing microseconds; a harness diagnosis is a subprocess and a
            // live provider reachability request. D13's "discovered per spawn" is
            // affordable precisely because nothing here talks to a network, and
            // this is the field that would have made it false.
            harnesses: Vec::new(),
            // **Filled here, unlike `harnesses` above, and the difference is
            // cost.** Each entry is one local read — a file, or one `security`
            // call — with no network in it, so D13's "discovered per spawn" stays
            // affordable. A harness with no operator credential, or a machine with
            // no login in it, contributes no entry at all.
            operator_logins: harness::registered()
                .iter()
                .filter_map(|h| {
                    h.read_operator_login(std::env::var_os("HOME").map(PathBuf::from).as_deref())
                        .map(|login| (h.spec().name, login))
                })
                .collect(),
        };
        host.harness_dirs = host.harness_dirs_on_orch_path();
        host.harness_bins = host.harness_bins_on_orch_path();
        host
    }

    /// The first `bin` on the orch PATH that is not inside the fleet root, as found
    /// and as canonicalized. The shell's own answer, minus what workers can write.
    fn resolve_on_orch_path(&self, bin: &str) -> Option<(PathBuf, PathBuf)> {
        let root = self.fleet_root.as_deref().map(|r| r.canonicalize().unwrap_or(r.to_path_buf()));
        let inside = |p: &Path| {
            self.fleet_root.as_deref().is_some_and(|r| p.starts_with(r))
                || root.as_deref().is_some_and(|r| p.starts_with(r))
        };
        std::env::split_paths(&self.orch_path()).find_map(|dir| {
            let found = dir.join(bin);
            if !found.is_file() {
                return None;
            }
            let real = found.canonicalize().ok()?;
            (!inside(&found) && !inside(&real)).then_some((found, real))
        })
    }

    fn harness_dirs_on_orch_path(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = harness::registered()
            .iter()
            .filter_map(|h| self.resolve_on_orch_path(h.spec().program.bin))
            .filter_map(|(found, _)| found.parent().map(Path::to_path_buf))
            .collect();
        dirs.dedup();
        dirs
    }

    fn harness_bins_on_orch_path(&self) -> Vec<(&'static str, PathBuf)> {
        harness::registered()
            .iter()
            .filter_map(|h| {
                let (found, _) = self.resolve_on_orch_path(h.spec().program.bin)?;
                Some((h.spec().name, found))
            })
            .collect()
    }

    /// The absolute path a pane launches this harness by, or `None` when discovery
    /// found none (the bare name is then the fallback).
    pub fn harness_bin(&self, harness: &'static dyn Harness) -> Option<&Path> {
        let name = harness.spec().name;
        self.harness_bins.iter().find(|(n, _)| *n == name).map(|(_, p)| p.as_path())
    }

    /// The operator's login for one harness, or `None` when this machine has none
    /// in it (C75).
    ///
    /// **The one reader of [`operator_logins`](Self::operator_logins)**, so
    /// "does this machine have a login for this harness" has a single answer and
    /// a plan-backed seat cannot be built from a half-matched key.
    pub fn operator_login(&self, harness: &'static dyn Harness) -> Option<&harness::OperatorLogin> {
        let name = harness.spec().name;
        self.operator_logins.iter().find(|(n, _)| *n == name).map(|(_, login)| login)
    }

    /// **The gate's discovery: this machine, plus what each harness says about
    /// it** (WP-25 #34; C8, C14).
    ///
    /// The third real constructor, and the only one that may be slow. It is
    /// [`Host::discover`] with [`Host::harnesses`] filled in, which costs a
    /// subprocess per harness and, for codex, a live provider *reachability*
    /// request measured at about 1.4 s.
    ///
    /// **Its one production caller is the gate** — `fleet_bootstrap`, where the
    /// operator's single-screen cost statement is assembled and where the notices
    /// it produces go on the Activity feed. It is not called from
    /// [`place`] or from anything `place` reaches, which
    /// `tests/placement_reads_nothing.rs` asserts by reading this file.
    ///
    /// Each registered harness answers its own probe, handed the machine's facts (D-090).
    pub fn discover_for_the_gate() -> Self {
        let machine = Self::discover();
        // In the order the gate offers them (C23): `registered()` order.
        let path = machine.orch_path();
        let facts = harness::MachineFacts { home: machine.operator_home.as_deref(), path: &path };
        // At once: each asks its own vendor's program and waits on it (D-491).
        let harnesses = std::thread::scope(|s| {
            let asked: Vec<_> =
                harness::registered().iter().map(|h| s.spawn(|| h.diagnose(&facts))).collect();
            asked.into_iter().map(|a| a.join().expect("a harness probe panicked")).collect()
        });
        Self { harnesses, ..machine }
    }

    /// A machine with nothing on it. Not a mock — a real value describing a real
    /// possible machine, which is what makes the absent-toolchain and
    /// absent-binary branches testable at all.
    pub fn bare() -> Self {
        Self::default()
    }

    /// **What the operator is told about the harnesses on this machine**, in the
    /// order they should read it (WP-25 #34).
    ///
    /// A sibling of [`machine_notices`] and here for the same reason: the sentences
    /// and the conditions are placement's, the emit is the caller's. It is separate
    /// from [`machine_notices`] because the two are asked at different moments —
    /// that one runs before every spawn, this one once at the gate.
    ///
    /// Empty on a [`Host`] from [`Host::discover`], which is the honest answer: a
    /// machine nobody asked about has nothing to report.
    pub fn harness_notices(&self) -> Vec<(NoticeLevel, String)> {
        self.harnesses.iter().flat_map(harness::HarnessReadiness::notices).collect()
    }

    /// The `PATH` `orch` runs with: the `fleet` binary's directory, the operator's
    /// own tool dirs, the system dirs, then whatever the app inherited.
    fn orch_path(&self) -> String {
        let home = self.operator_home.as_deref().map(Path::to_string_lossy).unwrap_or_default();
        let existing = match self.operator_path.as_str() {
            "" => self.inherited_path.clone(),
            login => format!("{login}:{}", self.inherited_path),
        };
        spawn::augmented_path_from(self.fleet_bin.as_deref(), &home, &existing)
    }

    /// The `PATH` a worker runs with (WP-08, the Fence): the `fleet` binary's
    /// directory, the fleet's own `cargo/bin` shims when this machine has a
    /// toolchain at all, the system dirs, then whatever the app inherited.
    ///
    /// **[`Self::operator_home`] is not read here, and that is the point.** It is
    /// the one field the two path methods differ on: `orch` is the operator's own
    /// `claude` and gets their tool rungs, a worker is fenced and must not reach
    /// the operator's tooling by an unqualified command name.
    fn worker_path(&self, cargo_bin: Option<&Path>) -> String {
        spawn::worker_augmented_path_from(
            self.fleet_bin.as_deref(),
            cargo_bin,
            &self.harness_dirs,
            &self.inherited_path,
        )
    }
}

// --- what to place ------------------------------------------------------------

/// Which pane to place, carrying exactly what placing that kind needs (D8).
///
/// Deliberately *not* [`PaneId`], which is a frozen wire type serialising as a
/// bare string and shared by the CLI argument, the database payload, the event
/// field and the TypeScript mirror. This is internal, and each kind carries its
/// own inputs, so a future pane kind costs one variant rather than another
/// argument two of the three arms discard.
/// **Which harness a seat runs travels on the variant** (WP-25 #33, C23): the gate
/// offers a harness on the orchestrator row and the workers row.
#[derive(Clone, Debug)]
pub enum PaneSpec {
    /// The operator's own pane, in the target itself.
    Orch {
        /// Which harness this seat runs. Named by the caller — the start gate's
        /// orchestrator row, since #35.
        harness: &'static dyn Harness,
        /// **The model this seat starts with, or `None` for the harness's own
        /// default** (M2, M16).
        ///
        /// `None` is the gate's `default (your login)` sentinel, and it is what
        /// keeps D-052's asymmetry reachable: the operator's own pane, running
        /// their account and whatever model it defaults to, naming nothing. That
        /// stopped being an *invariant* the moment this seat could be a different
        /// vendor, which is what M2 amended; it is still the default.
        ///
        /// **What it remembers is what was last launched**, not what the pane is
        /// running — changing a model mid-run is the harness's own command, and
        /// fleetor has no opinion after spawn (M16).
        model: Option<String>,
    },
    /// One fenced worker, by slot: its own worktree of the target, its own
    /// private `HOME`, and the fleet's toolchain rather than the operator's.
    Worker {
        /// Which slot.
        slot: fleetor_core::pane::Slot,
        /// Which harness this seat runs — the row C23 says expands into four, so
        /// two workers of one fleet may differ.
        harness: &'static dyn Harness,
        /// **The model this seat starts with, or `None` for the vendor's own
        /// default** (C80).
        model: Option<String>,
    },
}

impl PaneSpec {
    /// The operator's own seat, on the harness the caller names, running whatever
    /// model that seat would run unasked.
    pub fn orch(harness: &'static dyn Harness) -> Self {
        PaneSpec::Orch { harness, model: None }
    }

    /// One fenced worker, on the harness the caller names, on the operator's login.
    pub fn worker(slot: fleetor_core::pane::Slot, harness: &'static dyn Harness) -> Self {
        PaneSpec::Worker { slot, harness, model: None }
    }

    /// **The same seat, running the model the caller named** (M1, M2).
    ///
    /// A refinement rather than a third argument on the two constructors above,
    /// because the fleet has one call site that names one. Every other caller — the
    /// conformance suite, every test that places a pane — is asking for the seat
    /// and not for a model, and making fifty lines say `None` would be noise to
    /// serve one.
    pub fn with_model(self, model: impl Into<String>) -> Self {
        let model = Some(model.into());
        match self {
            PaneSpec::Orch { harness, .. } => PaneSpec::Orch { harness, model },
            PaneSpec::Worker { slot, harness, .. } => PaneSpec::Worker { slot, harness, model },
        }
    }

    /// The model this seat was told to start with, if any.
    pub fn model(&self) -> Option<&str> {
        match self {
            PaneSpec::Orch { model, .. } | PaneSpec::Worker { model, .. } => model.as_deref(),
        }
    }

    /// The wire identity this spec places.
    pub fn pane(&self) -> PaneId {
        match self {
            PaneSpec::Orch { .. } => PaneId::Orch,
            PaneSpec::Worker { slot, .. } => PaneId::Worker(*slot),
        }
    }

    /// Which harness this pane runs (WP-25).
    ///
    /// **The one lookup, and it is here because the harness is a property of the
    /// pane rather than of the machine or the fleet's directory tree.** A mixed
    /// fleet is the point of the arc this belongs to — the gate offers a harness
    /// per role (C23) — so the answer has to be able to differ between two panes
    /// of the same run, which rules out [`Host`] (what the *machine* has) and
    /// [`Layout`] (a path and nothing else).
    pub fn harness(&self) -> &'static dyn Harness {
        match self {
            PaneSpec::Orch { harness, .. } | PaneSpec::Worker { harness, .. } => *harness,
        }
    }
}

/// Everything bringing one pane up produced, and nothing it did along the way.
///
/// `Debug` so a test asserting a *refusal* can say what it got instead — the
/// refusal arms are the ones with no other output to print.
#[derive(Debug)]
pub struct Placed {
    /// What the registry will spawn.
    pub command: CommandBuilder,
    /// For the Activity feed, in the order the operator should read them.
    /// Returned rather than emitted: this module holds no store, and a test can
    /// assert on them.
    pub notices: Vec<(NoticeLevel, String)>,
    /// Where this pane's transcript will live, for the WP-04 live gauge. `None`
    /// for panes the gauge does not track.
    pub gauge: Option<TranscriptSource>,
    /// Which harness this pane was placed as (WP-25).
    ///
    /// **Returned rather than assumed**, for the reason [`Placed::gauge`] is: the
    /// caller has to write this down — `manifest.json` records a pane's harness,
    /// model and transcript format so a reader of a mixed run cold knows what
    /// it is holding (M24) — and a fact the caller re-derives is a fact that can
    /// disagree with the one placement acted on.
    ///
    /// **Read by [`crate::fleet::spawn_pane`]**, which hands it and
    /// [`Placed::model`] to `crate::runs::record_pane`. #33 carried this field with
    /// nothing reading it so that #39 would find it already threaded; it is.
    pub harness: &'static HarnessSpec,
    /// The model this pane was placed against, where the fleet chose one (M24).
    ///
    /// `None` on every attended seat, and that is the same product
    /// [`harness::Seat::model`]'s `None` is rather than a missing lookup: the
    /// operator's own pane runs their login and whatever model that account
    /// defaults to, which is not a name this side of the pty knows. The manifest
    /// records the absence rather than a guess (M2).
    ///
    /// Owned, unlike [`Placed::harness`], because it comes off the launch config
    /// rather than out of a static — see `PaneContext`.
    pub model: Option<String>,
    /// The starting instructions this pane was handed, for the run's record (D-516).
    pub instructions: String,
    /// **Checkpoint 5's scrub, as data:** the credential names placement removed
    /// from the environment this pane's command inherited (WP-25, C27).
    ///
    /// Empty for every attended seat, and that emptiness is the asymmetry rather
    /// than a missing answer — the operator's own seat runs their login and has
    /// nothing to scrub. A fenced worker's is
    /// [`Credentials::scrubbed_env`](harness::Credentials::scrubbed_env).
    ///
    /// **Returned because `env_remove` deletes rather than marks.** On the
    /// finished command a name that was scrubbed and a name the machine never
    /// exported are the same observation, so "this pane had the operator's key
    /// removed" was not a thing a caller could see without first putting one in
    /// the process environment. It is not the *whole* of what a placement removes
    /// — `CLAUDE_CODE_CHILD_SESSION` goes from every pane as terminal hygiene, and
    /// is nobody's checkpoint — it is checkpoint 5's scrub and nothing else.
    pub scrubbed: &'static [&'static str],
}

// --- placing ------------------------------------------------------------------

/// Bring one pane up: resolve its cwd, seed its config for that exact cwd, install
/// its guardrail, and build its command — in that order, once, here.
///
/// **The L1 re-seed requirement lives in this function, structurally.**
/// `hasTrustDialogAccepted` is keyed by absolute project path, so a fleet pointed
/// at a new target needs its seed re-applied for every pane cwd — otherwise the
/// panes sit on a trust dialog while every `fleet send` reports success. Seeding
/// here rather than at the target picker means that can only be got wrong by
/// deleting a line, not by forgetting a code path.
pub fn place(
    spec: PaneSpec,
    layout: &Layout,
    host: &Host,
    target: &Path,
    context: &PaneContext,
) -> Result<Placed, String> {
    // Which harness this pane runs, resolved once here rather than per arm
    // (WP-25). Every arm below is handed it and hands it back on `Placed`; none of
    // them looks it up again, so "which harness is this pane" has exactly one
    // answer per placement by construction.
    let harness = spec.harness();
    // Launch has already refreshed the clone; this only makes what is missing (D-362).
    let (_, mut prepared) = ensure_project(layout, target, host.operator_home.as_deref(), false)?;
    prepared.extend(ensure_fleet(layout, target, &context.sessions)?);
    let mut placed = match spec {
        PaneSpec::Orch { model, .. } => {
            place_orch(harness, model.as_deref(), layout, host, target, context)
        }
        PaneSpec::Worker { slot, model, .. } => {
            place_worker(harness, slot, model.as_deref(), layout, host, target, context)
        }
    }?;
    let prepared = prepared.into_iter().map(|text| (NoticeLevel::Info, text));
    placed.notices.splice(0..0, prepared);
    Ok(placed)
}

/// The operator's own `claude` — their login, their model, their `HOME` — in the
/// target itself.
///
/// Since WP-14 it has one thing of its own: a fleet-owned `CLAUDE_CONFIG_DIR`, so
/// its session transcript lands under the layout where rotation archives it with
/// the run (D-062 closes D-059's named gap). That makes L1 apply to `orch` too —
/// an unseeded config dir never reaches a prompt — so it is seeded here for
/// exactly the reason a worker's is.
///
/// Nothing here reaches into the operator's own config dir. `orch` gets a new
/// directory going forward, and keeps its login through the keychain read `claude`
/// already performs (see [`spawn::orch_command_with`]).
fn place_orch(
    harness: &'static dyn Harness,
    model: Option<&str>,
    layout: &Layout,
    host: &Host,
    target: &Path,
    context: &PaneContext,
) -> Result<Placed, String> {
    let pane = PaneId::Orch;
    let mut notices = Vec::new();
    if !harness.spec().takes_the_operators_seat() {
        return Err(format!(
            "{} cannot run the orchestrator: it writes into its checkout, and the \
             orchestrator's checkout is your own repository",
            harness.spec().name,
        ));
    }

    // A pane with no `fleet` on its PATH is a pane that looks alive and cannot
    // talk. Say so once, loudly, rather than letting the model discover it as
    // `command not found` mid-turn (L4).
    if host.fleet_bin.is_none() {
        notices.push((NoticeLevel::Warn, MISSING_FLEET_BIN.to_string()));
    }

    let cwd = layout.orch_worktree(target, &context.sessions);

    // This pane's brief, rendered once — **before the seed**, because a harness
    // whose brief carrier is a config key writes it into the configuration
    // directory in the same pass that writes the rest of the seed (#27, C3). A
    // harness that carries it in argv ignores the field.
    let integration = layout.integration_worktree(target, &context.sessions);
    let rendered = fleetor_core::brief::render_orch_at(
        &context.orch_template,
        &context.roster(),
        &context.worker_seats,
        &cwd.display().to_string(),
        &integration.display().to_string(),
        &worker_branch_prefix(target, &context.sessions),
        context.startup,
    );

    let config_dir = layout.pane_config(&context.sessions, pane);
    refuse_linked_config(layout, &config_dir)?;
    notices.extend(
        harness.seed_config_dir(
            &Seed::new(&config_dir, &cwd, host.operator_home.as_deref())
                .with_brief(&rendered)
                .for_the_operator(),
        )?,
    );
    notices.extend(guardrail_notices(
        harness,
        layout,
        pane,
        &config_dir,
        &cwd,
        context,
        true,
        None,
        Some(&layout.project_dir(target)),
    )?);

    // One Activity line per pane launch (WP-04's spawn-time "Loadout" counter):
    // the size of the brief this pane was just handed, estimated from text already
    // in memory — never a file read, never a tokenizer call.
    notices.push((
        NoticeLevel::Info,
        context_gauge::spawn_estimate_notice_text(pane, &rendered, None),
    ));
    notices.push((NoticeLevel::Info, orch_config_dir_notice(&config_dir, harness.spec())));

    let command = spawn::orch_command_with(
        harness,
        model,
        &cwd,
        &layout.socket(),
        &integration,
        &config_dir,
        context,
        host.pane_program.as_deref(),
        host.harness_bin(harness),
        &host.orch_path(),
    );

    // The orchestrator is on the live gauge like any worker: its config dir is the
    // fleet's own (D-062), so this reads nothing of the operator's. No window is
    // exported to it, so with no pick it runs the account's default model.
    let gauge = TranscriptSource {
        harness,
        config_dir: config_dir.clone(),
        cwd: cwd.clone(),
        window_tokens: harness
            .spec()
            .gauge
            .window_tokens
            .map(|_| context_gauge::model_window_tokens(Some(model.unwrap_or("default")))),
    };

    // **`model` is what the gate picked, and `None` is still the ordinary answer**
    // (M2, C56). The manifest keeps the absence rather than inventing a name: an
    // orchestrator on the sentinel runs the operator's login and whatever model that
    // account defaults to, which is not a fact this side of the pty. What changed
    // with #35 is that the operator may now say otherwise, and when they do the
    // record says what they said.
    let model = model.map(str::to_string);
    Ok(Placed {
        command,
        notices,
        gauge: Some(gauge),
        harness: harness.spec(),
        model,
        instructions: rendered,
        scrubbed: &[],
    })
}

/// One fenced worker: its own checkout of the target, its own `HOME`, the fleet's
/// own toolchain, and the operator's login.
///
/// **Everything a worker needs before its process exists is decided and made true
/// here, in this order**, and the order is the old sequence's exactly: the working
/// directory first, because everything after it is keyed to that directory; then
/// the configuration seed for that exact directory (L1); then the private `HOME`
/// with the git identity a worker's commits need (WP-08); then the fleet-owned
/// toolchain, or its deliberate absence (D-069); then the guardrail roots; then
/// the gauge source; then the command.
///
/// Two of those steps are conditional and both conditions live on the [`Host`],
/// never on the process: a target that is not a git repository is made one (D-084),
/// and only a target that cannot be degrades to the shared checkout with a notice;
/// a machine with no rustup gets the toolchain
/// settings **absent** rather than pointing at a directory that does not exist.
fn place_worker(
    harness: &'static dyn Harness,
    slot: fleetor_core::pane::Slot,
    model: Option<&str>,
    layout: &Layout,
    host: &Host,
    target: &Path,
    context: &PaneContext,
) -> Result<Placed, String> {
    let pane = PaneId::Worker(slot);
    let mut notices = Vec::new();

    // The operator's login, resolved before a byte is written: failing here costs
    // nothing, where failing after four filesystem seeds leaves them behind. A
    // seat with no readable login refuses rather than reaching its prompt logged
    // out (D-062).
    // A stand-in pane (FLEETOR_PANE_CMD) never reads a login, so none is copied into it.
    let login = match host.pane_program {
        Some(_) => None,
        None => Some(host.operator_login(harness).ok_or_else(|| no_operator_login(harness))?),
    };

    // Its own worktree in the fleet's clone (D-362); never the operator's folder.
    let cwd = ensure_worktree(layout, target, slot, &context.sessions)
        .map_err(|why| format!("worker-{slot} has no worktree of its own: {why}"))?;

    // This pane's brief, rendered once — before the seed, for `place_orch`'s
    // reason (#27, C3).
    let rendered = fleetor_core::brief::render_worker(
        &context.worker_template,
        pane,
        &context.roster(),
        &cwd.display().to_string(),
        &worker_branch_prefix(target, &context.sessions),
    );

    let config_dir = layout.pane_config(&context.sessions, pane);
    let rendered = crate::handover::after_brief(rendered, &config_dir);
    let seed = Seed::new(&config_dir, &cwd, host.operator_home.as_deref()).with_brief(&rendered);
    let seed = match login {
        Some(login) => seed.on_the_operators_plan(login),
        None => seed,
    };
    refuse_linked_config(layout, &config_dir)?;
    notices.extend(harness.seed_config_dir(&seed)?);
    let brief = &harness.spec().brief;
    if let Some(rel) = brief.worktree_file {
        write_into_checkout(&cwd, rel, &format!("{}{rendered}", brief.worktree_header))?;
    }

    // The Fence (WP-08): a private HOME, created and seeded before the process
    // exists — same reason the config dir is seeded here rather than at the target
    // picker (see [`place`]'s doc comment).
    let home = layout.worker_home(slot);
    spawn::seed_worker_home(&home, slot)?;
    let isolation = &harness.spec().isolation;
    if login.is_some() && isolation.private_home && isolation.operator_store_follows_home {
        let operator_home =
            host.operator_home.as_deref().ok_or_else(|| no_operator_login(harness))?;
        spawn::link_operator_keychains(&home, operator_home)?;
    } else {
        spawn::unlink_operator_keychains(&home)?;
    }

    // The Fence learns about rustup (D-069). `None` when this machine has no
    // rustup at all, and then the two settings are absent from the command rather
    // than naming a directory that is not there — a `RUSTUP_HOME` pointing at
    // nothing makes rustup try to *install* there, which is worse than today's
    // `command not found`.
    let toolchain = match &host.toolchain {
        Some(operator) => {
            let fleet = layout.fleet_toolchain();
            spawn::seed_fleet_toolchain(&fleet, operator)?;
            Some(fleet)
        }
        None => None,
    };

    let sandbox = worker_sandbox(layout, host, harness, target, &cwd, &home, isolation, context);
    notices.extend(guardrail_notices(
        harness,
        layout,
        pane,
        &config_dir,
        &cwd,
        context,
        false,
        Some(&sandbox),
        None,
    )?);

    let instructions = rendered;

    // The WP-04 spawn-time "Loadout" counter, from text already in memory.
    let rendered = fleetor_core::brief::render_worker(
        &context.worker_template,
        pane,
        &context.roster(),
        &cwd.display().to_string(),
        &worker_branch_prefix(target, &context.sessions),
    );
    let seat_window = context_gauge::model_window_tokens(model);
    notices.push((
        NoticeLevel::Info,
        context_gauge::spawn_estimate_notice_text(
            pane,
            &rendered,
            harness.spec().gauge.window_tokens.map(|_| seat_window),
        ),
    ));

    let cargo_bin = toolchain.as_ref().map(|t| t.cargo_home.join("bin"));
    let worker = spawn::worker_command_with(
        harness,
        slot,
        &cwd,
        &home,
        &config_dir,
        &layout.socket(),
        model,
        toolchain.as_ref(),
        context,
        host.pane_program.as_deref(),
        host.harness_bin(harness),
        &host.worker_path(cargo_bin.as_deref()),
        &host.inherited_secrets,
    );
    if !host.inherited_secrets.is_empty() {
        notices.push((
            NoticeLevel::Info,
            format!(
                "{pane}: withheld inherited variables that look like secrets: {}",
                host.inherited_secrets.join(", ")
            ),
        ));
    }

    // The live gauge's source of truth, returned so the caller records it **before
    // the process exists** — a `fleet roster` landing before this pane's first turn
    // samples the not-yet-there transcript as absent, never a stale pane's numbers.
    Ok(Placed {
        command: worker.command,
        notices,
        // A harness that publishes its own window is never divided by ours.
        gauge: Some(TranscriptSource {
            harness,
            config_dir,
            cwd,
            window_tokens: harness.spec().gauge.window_tokens.map(|_| seat_window),
        }),
        harness: harness.spec(),
        // The gate's pick, or `None` for the vendor's default.
        model: model.map(str::to_string),
        instructions,
        scrubbed: worker.scrubbed,
    })
}

/// What a fleet finds at its target: whether it can branch from a commit there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoState {
    /// Has a commit to start from, or needs the operator's own hand.
    Ready,
    /// Not a git repository.
    None,
    /// A repository with no commit on any branch.
    Empty,
}

/// A folder inside a bigger repository is `None` here: [`whole_repository`] has already
/// moved the ones that belong to it to its root.
pub fn repo_state(target: &Path) -> RepoState {
    if git_out(target, &["rev-parse", "--show-prefix"]).is_none_or(|inside| !inside.is_empty()) {
        return RepoState::None;
    }
    // An unborn HEAD beside a branch with commits is not an empty repository.
    match git_out(target, &["rev-list", "-n", "1", "--all"]) {
        Some(commit) if commit.is_empty() => RepoState::Empty,
        _ => RepoState::Ready,
    }
}

/// The root of the repository `folder` is a part of, when it is not the root itself
/// (D-504). A fleet clones a whole repository, and a second one inside the first would
/// keep its work out of it. `None` when the bigger one ignores the folder or is one
/// [`never_commit`] names, such as dotfiles kept in HOME.
pub fn whole_repository(folder: &Path, operator_home: Option<&Path>) -> Option<PathBuf> {
    let inside = git_out(folder, &["rev-parse", "--show-prefix"])?;
    if inside.is_empty() || git(folder, &["check-ignore", "-q", "."]) {
        return None;
    }
    let root = PathBuf::from(git_out(folder, &["rev-parse", "--show-toplevel"])?);
    never_commit(&root, operator_home).is_none().then_some(root)
}

/// Why `git add -A` must never run at `target`, or `None` where it may (D-230).
fn never_commit(target: &Path, operator_home: Option<&Path>) -> Option<&'static str> {
    let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let target = canonical(target);
    let home = operator_home.map(canonical);
    if home.as_ref() == Some(&target) {
        return Some("your home directory");
    }
    if target.parent().is_none() {
        return Some("the filesystem root");
    }
    let home = home?;
    if home.starts_with(&target) {
        return Some("a parent of your home directory");
    }
    let first = target.strip_prefix(&home).ok()?.components().next()?;
    first
        .as_os_str()
        .to_string_lossy()
        .starts_with('.')
        .then_some("inside a dot-directory of your home directory")
}

/// Make the target a git repository with a commit if it is not one yet (D-084, D-504).
///
/// **Before this, a target without `.git` sent every worker into one shared
/// checkout** — no worktrees, no per-worker branches, peer review meaning nothing —
/// and the operator's only way out was to notice four warnings and run `git init`
/// themselves. Starting a fleet is the moment they have already said "work here".
///
/// Everything in the directory is committed, not an empty commit: a worktree is a
/// checkout of a commit, so an empty one would hand each worker none of the
/// project's files. Authored fleetor, with signing and hooks off, because this is
/// fleetor's act and the operator's global git config is not asked to approve it.
///
/// A repository with no commits gets its first one the same way (D-504). A file git
/// cannot add is left out and named, never a reason not to start.
///
/// `Ok(None)` when there is already a commit to start from. Refused for the
/// operator's home directory, `/`, any ancestor of home and home's dot-directories,
/// where `git add -A` would commit a machine or its credentials (D-230). Secret-like
/// files are kept out of the commit through `.git/info/exclude`.
fn ensure_repository(
    target: &Path,
    operator_home: Option<&Path>,
) -> Result<Option<String>, String> {
    let state = repo_state(target);
    if state == RepoState::Ready {
        return Ok(None);
    }
    if let Some(what) = never_commit(target, operator_home) {
        return Err(format!(
            "{} is {}, and it is {what}, so fleetor will not commit its files",
            target.display(),
            if state == RepoState::None {
                "not a git repository"
            } else {
                "a git repository with no commits"
            },
        ));
    }

    if state == RepoState::None && !git(target, &["init", "-q"]) {
        return Err(format!(
            "{} is not a git repository and `git init` failed there",
            target.display()
        ));
    }
    if let Err(e) = exclude_secrets(target) {
        return Err(format!(
            "fleetor could not keep secret files out of git in {}: {e}",
            target.display()
        ));
    }
    let names = |args: &[&str]| -> Vec<String> {
        git_out(target, args)
            .map(|out| out.split('\0').filter(|n| !n.is_empty()).map(str::to_string).collect())
            .unwrap_or_default()
    };
    // One unreadable file or half-made nested repository fails `add`; the rest still go in.
    let added = run_git(target, &["add", "-A", "--ignore-errors"]);
    let files = names(&["ls-files", "-z"]).len();
    if let (Err(why), 0) = (&added, files) {
        return Err(format!("fleetor could not add the files in {}: {why}", target.display()));
    }
    run_git(
        target,
        &[
            "-c",
            "user.name=fleetor",
            "-c",
            "user.email=fleetor@localhost",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--no-verify",
            "--allow-empty",
            "-m",
            "fleet: initial commit",
        ],
    )
    .map_err(|why| {
        format!("fleetor could not make the initial commit in {}: {why}", target.display())
    })?;

    let what = match files {
        0 => "an empty initial commit".to_string(),
        1 => "an initial commit of the 1 file in it".to_string(),
        n => format!("an initial commit of the {n} files in it"),
    };
    let found = match state {
        RepoState::None => "was not a git repository, so fleetor ran `git init` there and made",
        _ => "had no commits, so fleetor made",
    };
    let mut said =
        format!("{} {found} {what} \u{2014} each worker branches from that.", target.display());
    if added.is_err() {
        let left = names(&["ls-files", "-z", "--others", "--exclude-standard", "--directory"]);
        if !left.is_empty() {
            let more = left.len().saturating_sub(5);
            said.push_str(&format!(
                " Git could not add {}{}, so the fleet does not see {}.",
                left[..left.len().min(5)].join(", "),
                if more > 0 { format!(" and {more} more") } else { String::new() },
                if left.len() == 1 { "it" } else { "them" },
            ));
        }
    }
    Ok(Some(said))
}

const SECRET_PATTERNS: &[&str] = &[
    ".env",
    ".env.*",
    "*.pem",
    "*.key",
    "*.p12",
    "*.pfx",
    "id_rsa*",
    "id_ed25519*",
    "id_ecdsa*",
    ".npmrc",
    ".pypirc",
    ".netrc",
    ".git-credentials",
    "credentials*",
    "*.keychain*",
];

/// Keep secret-like files out of the initial commit, inside `.git` only (D-230).
fn exclude_secrets(target: &Path) -> std::io::Result<()> {
    use std::io::Write;
    let file = target.join(".git/info/exclude");
    std::fs::create_dir_all(file.parent().expect("under .git"))?;
    let mut out = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(out, "\n# fleetor: secrets stay out of the initial commit (D-230)")?;
    for p in SECRET_PATTERNS {
        writeln!(out, "{p}")?;
    }
    Ok(())
}

/// Make `target` ready to clone and return fleetor's clone of it (D-362).
///
/// The folder is made a repository first if it is not one (D-084), and must have a
/// commit. `refresh` fetches the folder's branches into the clone; a reopen passes
/// `false` so its fleet resumes exactly where it was.
pub fn ensure_project(
    layout: &Layout,
    target: &Path,
    operator_home: Option<&Path>,
    refresh: bool,
) -> Result<(PathBuf, Vec<String>), String> {
    let mut notices = Vec::new();
    if let Some(made) = ensure_repository(target, operator_home)? {
        notices.push(made);
    }
    if !git(target, &["rev-parse", "--verify", "-q", "HEAD"]) {
        return Err(format!(
            "the branch checked out in {} has no commits; switch to one that does, because each fleet starts from your last commit",
            target.display()
        ));
    }
    let clone = layout.clone_root(target);
    if !clone.join(".git").exists() {
        std::fs::create_dir_all(layout.project_dir(target))
            .map_err(|e| format!("create {}: {e}", layout.project_dir(target).display()))?;
        run_git(
            target,
            &[
                "clone",
                "-q",
                "--local",
                "--no-checkout",
                &target.to_string_lossy(),
                &clone.to_string_lossy(),
            ],
        )?;
    } else if refresh {
        run_git(
            &clone,
            &[
                "fetch",
                "-q",
                "--update-head-ok",
                "origin",
                "+refs/heads/*:refs/heads/*",
                "^refs/heads/fleet/*",
            ],
        )?;
    }
    if refresh {
        if let Some(branch) = git_out(target, &["symbolic-ref", "-q", "HEAD"]) {
            run_git(&clone, &["symbolic-ref", "HEAD", &branch])?;
        }
    }
    Ok((clone, notices))
}

/// Give a fleet its integration branch and worktree and orch's checkout, all in the
/// clone (D-362). Idempotent: a reopen finds them in place. A new fleet's base is
/// the folder's HEAD commit; uncommitted edits stay in the folder.
pub fn ensure_fleet(
    layout: &Layout,
    target: &Path,
    sessions: &SessionsId,
) -> Result<Vec<String>, String> {
    let clone = layout.clone_root(target);
    let branch = integration_branch(target, sessions);
    let mut notices = Vec::new();
    let _ = git(&clone, &["worktree", "prune"]);
    // Packing would delete the loose ref files a worker may write (D-339).
    let _ = git(&clone, &["config", "gc.packRefs", "false"]);
    if !git(&clone, &["rev-parse", "--verify", "-q", &format!("refs/heads/{branch}")]) {
        let base = git_out(target, &["rev-parse", "HEAD"])
            .ok_or_else(|| format!("could not read HEAD in {}", target.display()))?;
        if !git(&clone, &["cat-file", "-e", &format!("{base}^{{commit}}")]) {
            run_git(&clone, &["fetch", "-q", "origin", &base])?;
        }
        run_git(&clone, &["branch", &branch, &base])?;
        let dirty = git_out(target, &["status", "--porcelain"]).map_or(0, |s| s.lines().count());
        if dirty > 0 {
            notices.push(format!(
                "{dirty} uncommitted change{} in {} stay there; this fleet starts from your last commit {}",
                if dirty == 1 { "" } else { "s" },
                target.display(),
                &base[..base.len().min(7)],
            ));
        }
    }
    let integration = layout.integration_worktree(target, sessions);
    if !integration.join(".git").exists() {
        add_worktree(&clone, &integration, &[], &[&branch])?;
    }
    let orch = layout.orch_worktree(target, sessions);
    if !orch.join(".git").exists() {
        add_worktree(&clone, &orch, &["--detach"], &[&branch])?;
    }
    Ok(notices)
}

/// Everything one lineage owns in the clone, for delete (R15, D-362).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Footprint {
    pub clone: PathBuf,
    pub worktrees: Vec<PathBuf>,
    pub branches: Vec<String>,
}

/// The clone, worktrees and branches `sessions` has on `target`, as they exist now.
pub fn lineage_footprint(layout: &Layout, target: &Path, sessions: &SessionsId) -> Footprint {
    let clone = layout.clone_root(target);
    let dir = layout.fleet_worktrees(target, sessions);
    let mut worktrees: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    worktrees.sort();
    let prefix = worker_branch_prefix(target, sessions);
    let branches =
        git_out(&clone, &["branch", "--format=%(refname:short)", "--list", &format!("{prefix}/*")])
            .map(|out| out.lines().map(str::to_string).collect())
            .unwrap_or_default();
    Footprint { clone, worktrees, branches }
}

/// A worker's own checkout in the clone, created if it is not already there. A new
/// worker branch starts from the fleet's integration branch; an existing one is
/// checked out as it is, never reset.
fn ensure_worktree(
    layout: &Layout,
    target: &Path,
    slot: fleetor_core::pane::Slot,
    sessions: &SessionsId,
) -> Result<PathBuf, String> {
    let dir = layout.worktree(target, sessions, slot);
    let clone = layout.clone_root(target);
    let branch = worker_branch(target, sessions, slot);
    if dir.join(".git").exists() {
        loosen_ref(&clone, &branch);
        return Ok(dir);
    }
    let _ = git(&clone, &["worktree", "prune"]);
    if git(&clone, &["rev-parse", "--verify", "-q", &format!("refs/heads/{branch}")]) {
        add_worktree(&clone, &dir, &[], &[&branch])?;
    } else {
        let start = integration_branch(target, sessions);
        add_worktree(&clone, &dir, &["-b", &branch], &[&start])?;
    }
    Ok(dir)
}

/// A worker may write only its own ref file (D-339), so the file must exist: a
/// packed ref is written back out as a loose one.
fn loosen_ref(clone: &Path, branch: &str) {
    let name = format!("refs/heads/{branch}");
    if clone.join(".git").join(&name).is_file() {
        return;
    }
    if let Some(tip) = git_out(clone, &["rev-parse", "--verify", "-q", &name]) {
        let _ = git(clone, &["update-ref", &name, tip.trim()]);
    }
}

/// `git worktree add <before…> <dir> <after…>`.
fn add_worktree(clone: &Path, dir: &Path, before: &[&str], after: &[&str]) -> Result<(), String> {
    let parent = dir.parent().ok_or("worktree path has no parent")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("create worktree root: {e}"))?;
    let dir = dir.to_string_lossy();
    let mut args = vec!["worktree", "add"];
    args.extend(before);
    args.push(&dir);
    args.extend(after);
    run_git(clone, &args)
}

/// Run git, returning its stderr as the error.
fn run_git(repo: &Path, args: &[&str]) -> Result<(), String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&output.stderr);
    Err(format!("git {} failed: {}", args[0], why.trim().replace('\n', "; ")))
}

/// Run git and return its trimmed stdout, or `None` when it fails.
pub(crate) fn git_out(repo: &Path, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("git").arg("-C").arg(repo).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Run git in a repository, reporting only whether it succeeded.
///
/// `pub(crate)` with one caller outside this module ([`crate::fleet`]'s review
/// view), so there is one implementation rather than the second copy that would
/// otherwise have appeared when the worktree path moved here.
pub(crate) fn git(repo: &Path, args: &[&str]) -> bool {
    std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// **The main repository a directory belongs to**, canonicalized — or `None`
/// where there is no git at all (WP-25 phase 2, #30; C34).
///
/// The measurement C34 records is that codex resolves trust by a *two-candidate
/// exact lookup*: a directory is trusted when either its canonicalized cwd or the
/// git root it resolves to appears verbatim as a `[projects."…"]` key, with no
/// ancestor walk. This is the second candidate, and computing it is the half that
/// fails silently when it is guessed.
///
/// **The parent of `--git-common-dir`, never `--show-toplevel`.** Inside a linked
/// worktree — which is what every fleetor worker gets — `--show-toplevel` returns
/// the *worktree*, and a key for the worktree trusts the worktree root and **not
/// one directory below it** (C34, row 11). The common dir is the main repository's
/// `.git` on every worktree of a repository, so its parent is the one path that
/// trusts the worktree and everything under it (row 12). The obvious computation
/// produces the key that does not cover subdirectories, which is why this function
/// exists rather than a `--show-toplevel` call at the seeder.
///
/// **Canonicalized here rather than at the caller**, because an unresolved key is
/// silently ignored: an entry written `/tmp/…` does not match a cwd that resolves
/// to `/private/tmp/…` (C34, row 5). Same call, same reason, as
/// [`Harness::project_key`](harness::Harness::project_key).
///
/// Reads a path it was handed and nothing else, so a test pointed at a scratch
/// repository cannot reach the operator's — the property that lets this be
/// discovered where every other machine fact is.
pub(crate) fn main_repository(cwd: &Path) -> Option<PathBuf> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let common = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    std::fs::canonicalize(common.parent()?).ok()
}

/// The gitdir and common dir of the linked worktree `cwd` is inside, asked of
/// git and canonicalized; `None` in a main checkout or outside git (D-115).
pub(crate) fn worktree_git(cwd: &Path) -> Option<harness::WorktreeGit> {
    let ask = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(cwd)
            .arg("rev-parse")
            .args(args)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        std::fs::canonicalize(String::from_utf8_lossy(&out.stdout).trim()).ok()
    };
    let git_dir = ask(&["--absolute-git-dir"])?;
    let common_dir = ask(&["--path-format=absolute", "--git-common-dir"])?;
    let branch = std::process::Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["symbolic-ref", "-q", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|name| name.starts_with("refs/heads/") && !name.contains(".."));
    (git_dir != common_dir).then_some(harness::WorktreeGit { git_dir, common_dir, branch })
}

/// Write `text` to `rel` inside the pane's checkout and keep it out of git: one
/// anchored line in the exclude file git reports for `cwd` (shared by every
/// worktree of the repository). Through a temp file and a rename.
pub(crate) fn write_into_checkout(cwd: &Path, rel: &str, text: &str) -> Result<(), String> {
    let path = cwd.join(rel);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    crate::safe_write::replace(&path, text)?;
    exclude_from_git(cwd, rel)
}

/// Add `/<rel>` to the repository's `info/exclude`, once. Outside git there is
/// nothing to exclude from.
fn exclude_from_git(cwd: &Path, rel: &str) -> Result<(), String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--path-format=absolute", "--git-path", "info/exclude"])
        .output();
    let Ok(out) = out else { return Ok(()) };
    if !out.status.success() {
        return Ok(());
    }
    let exclude = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    let line = format!("/{rel}");
    let existing = std::fs::read_to_string(&exclude).unwrap_or_default();
    if existing.lines().any(|l| l.trim() == line) {
        return Ok(());
    }
    if let Some(dir) = exclude.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    let mut text = existing;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&line);
    text.push('\n');
    crate::safe_write::replace(&exclude, text)
}

/// What the operator is told when the `fleet` binary is nowhere. Pinned by a test
/// for the same reason [`orch_config_dir_notice`] is.
pub const MISSING_FLEET_BIN: &str =
    "the `fleet` binary was not found — panes will spawn but cannot message each other. \
     Build it with `cargo build -p fleetor-cli --bin fleet`.";

/// What a worker's operator is told when this machine has no rustup at all
/// (D-069).
///
/// Same shape and same reason as [`MISSING_FLEET_BIN`]: a worker with no toolchain
/// reachable looks perfectly healthy right up until its first `cargo build`, and
/// then fails with `command not found` — a message that points at the worker's own
/// PATH rather than at the machine.
pub const MISSING_RUSTUP: &str = "no rustup was found — workers will spawn but cannot build Rust. \
     Install it from https://rustup.rs, or set RUSTUP_HOME/CARGO_HOME \
     before launching if your toolchain lives somewhere unusual.";

/// What this machine is missing, for the caller to emit **before** it asks for a
/// placement (D-075).
///
/// The one part of bringing a pane up that is deliberately not inside [`place`],
/// and the reason is ordering rather than tidiness: these lines have to reach the
/// operator even when the placement that follows returns `Err`. A machine with no
/// worker key would otherwise be told only about the key — the case where the
/// operator most needs the whole list.
///
/// What moved here in this ticket is the *decision*: which sentences, under which
/// conditions, off which [`Host`]. The caller had its own copy of both, reading
/// the machine a second time to check them; now it holds neither and reads it
/// once. `orch` is excluded because [`place_orch`] emits the `fleet`-binary line
/// itself, from this same constant — it is the one pane kind whose placement
/// cannot fail before that line is reached.
pub fn machine_notices(host: &Host, pane: PaneId) -> Vec<(NoticeLevel, String)> {
    let mut notices = Vec::new();
    if matches!(pane, PaneId::Orch) {
        return notices;
    }
    if host.fleet_bin.is_none() {
        notices.push((NoticeLevel::Warn, MISSING_FLEET_BIN.to_string()));
    }
    if matches!(pane, PaneId::Worker(_)) && host.toolchain.is_none() {
        notices.push((NoticeLevel::Warn, MISSING_RUSTUP.to_string()));
    }
    notices
}

/// Install this pane's write guardrail (WP-17), inside the sequence for the same
/// reason the config seed is: the roots are derived from the cwd this pane is
/// actually about to run in, so they cannot be got wrong by a code path that
/// forgot to recompute them.
///
/// `cwd` is the pane's own — `orch`'s target repo, a worker's worktree, or (in the
/// shared-checkout fallback) the target, which degrades the guardrail exactly the
/// way `shared_checkout_warning` says peer review degrades rather than inventing a
/// directory that is not there.
///
/// **Private**: the rule lives here, has no second spelling, and is reached from a
/// test the only way production reaches it — through [`place`].
#[allow(clippy::too_many_arguments)]
fn guardrail_notices(
    harness: &'static dyn Harness,
    layout: &Layout,
    pane: PaneId,
    config_dir: &Path,
    cwd: &Path,
    context: &PaneContext,
    operators_own_seat: bool,
    sandbox: Option<&guardrail::WorkerSandbox>,
    project: Option<&Path>,
) -> Result<Vec<(NoticeLevel, String)>, String> {
    let shell = layout.shell();
    let mut roots = guardrail::roots_for(cwd, &shell, &context.launch.fence_allow);
    // A worker's file tools write where its commands may, never the rest of `_shell` (D-338).
    if let Some(sandbox) = sandbox {
        roots.splice(1..2, sandbox.shell_writable());
    }
    // orch merges in the fleet's integration worktree, which lives in the project (D-362).
    if let Some(project) = project {
        roots.insert(2, project.to_path_buf());
    }
    // **Checkpoint 7 is a harness method now** (#31, C32): the settings document
    // is the vendor's — Claude Code's JSON, codex's TOML — so the installer is
    // theirs, exactly as checkpoint 4's seeder is. What crosses the seam is this
    // value, and the roots on it are *placement's own*: no implementation of
    // `install_guardrail` is handed anything it could widen them with, which is
    // Tier 1.7 held structurally rather than by review.
    harness.install_guardrail(&guardrail::GuardrailPlacement {
        // **The same boolean the seeder branches on** (#28, C21, C43, C49). It is
        // handed down rather than derived here, so a harness whose hook trust is
        // all-or-nothing can own a fenced pane's hook table without ever guessing
        // which seat it is on — and so the orchestrator's own hooks are never
        // touched.
        operators_own_seat,
        pane,
        config_dir,
        cwd,
        roots: &roots,
        policy: &guardrail::policy_dir(&shell),
        journal: &guardrail::journal_path(&shell),
        sandbox,
    })
}

/// Credential directories under the operator's HOME that no worker command reads,
/// even where a toolchain's directory is otherwise open (D-336).
const CREDENTIAL_DIRS: &[&str] = &[
    "Library/Keychains",
    ".ssh",
    ".config",
    ".aws",
    ".docker",
    ".gnupg",
    ".kube",
    ".claude",
    ".local/share/opencode",
];

/// Credential and history files, likewise (D-336).
const CREDENTIAL_FILES: &[&str] = &[
    ".codex/auth.json",
    ".netrc",
    ".git-credentials",
    ".npmrc",
    ".pypirc",
    ".cargo/credentials",
    ".cargo/credentials.toml",
    ".zsh_history",
    ".bash_history",
];

/// Where the fleet's toolchain mirror really leads (D-336): `rustup` and the
/// operator's toolchains, each also as the path its symlinks resolve to, read off
/// this machine rather than assumed.
fn toolchain_reads(operator: &spawn::OperatorToolchain) -> Vec<PathBuf> {
    let toolchains = operator.rustup_home.join("toolchains");
    let mut out = vec![operator.rustup_bin.clone(), toolchains.clone()];
    // What each fleet shim links to (D-480): the operator's same-named proxies.
    for shim in spawn::TOOLCHAIN_SHIMS {
        let target = spawn::shim_target(operator, shim);
        if !out.contains(&target) {
            out.push(target);
        }
    }
    let entries = std::fs::read_dir(&toolchains).into_iter().flatten().flatten();
    for path in std::iter::once(operator.rustup_bin.clone()).chain(entries.map(|e| e.path())) {
        if let Ok(real) = std::fs::canonicalize(&path) {
            if !out.contains(&real) {
                out.push(real);
            }
        }
    }
    out
}

/// The worker PATH's directories under the operator's HOME, as reads (D-336). A
/// `bin` at least two levels down also opens its parent, where a toolchain keeps
/// its libraries (`~/.nvm/versions/node/v22`); a shallow one opens only itself,
/// because `~/.cargo` and `~/.local` hold credentials.
fn path_reads(operator: &Path, path: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in path.split(':').map(Path::new).filter(|d| d.is_absolute()) {
        let Ok(rel) = dir.strip_prefix(operator) else { continue };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let deep_bin = dir.file_name().is_some_and(|n| n == "bin") && rel.components().count() >= 3;
        out.push(match (deep_bin, dir.parent()) {
            (true, Some(parent)) => parent.to_path_buf(),
            _ => dir.to_path_buf(),
        });
    }
    out
}

#[cfg(test)]
#[test]
fn a_path_dir_under_home_opens_itself_and_a_deep_bin_its_toolchain() {
    let home = Path::new("/Users/op");
    let path = "/fleet/bin:/Users/op/.cargo/bin:/Users/op/.nvm/versions/node/v22/bin:/usr/bin:/Users/op:rel";
    assert_eq!(
        path_reads(home, path),
        vec![
            PathBuf::from("/Users/op/.cargo/bin"),
            PathBuf::from("/Users/op/.nvm/versions/node/v22")
        ]
    );
}

/// What the seat's harness binary needs readable under the operator's HOME
/// (D-472): the real directory holding each link on its way to the binary, and
/// the binary's install root. codex re-execs itself under its own seatbelt, which
/// fails at the first unreadable link. Nothing shallower than two levels opens,
/// so a link in `~` or `~/.codex` opens neither.
fn binary_reads(operator: &Path, bin: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut path = bin.to_path_buf();
    for _ in 0..40 {
        let link = path
            .ancestors()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .find(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()))
            .map(Path::to_path_buf);
        let Some(link) = link else { break };
        let (Some(parent), Ok(to)) = (link.parent(), std::fs::read_link(&link)) else { break };
        out.push(std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf()));
        let rest = path.strip_prefix(&link).unwrap_or(Path::new("")).to_path_buf();
        path = parent.join(to);
        if !rest.as_os_str().is_empty() {
            path.push(rest);
        }
    }
    if let Ok(real) = std::fs::canonicalize(&path) {
        out.extend(path_reads(operator, &real.parent().unwrap_or(&real).to_string_lossy()));
    }
    let deep = |d: &PathBuf| d.strip_prefix(operator).is_ok_and(|r| r.components().count() >= 2);
    let mut kept = Vec::new();
    for dir in out.into_iter().filter(deep) {
        if !kept.contains(&dir) {
            kept.push(dir);
        }
    }
    kept
}

#[cfg(test)]
#[test]
fn a_linked_harness_binary_opens_each_link_dir_and_its_install_root() {
    use std::os::unix::fs::symlink;
    let home = std::fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("fleetor-bin-{}", std::process::id()));
    let standalone = home.join(".codex/packages/standalone");
    let release = standalone.join("releases/0.167.0");
    std::fs::create_dir_all(release.join("bin")).unwrap();
    std::fs::create_dir_all(home.join(".local/bin")).unwrap();
    std::fs::write(release.join("bin/codex"), "").unwrap();
    symlink(&release, standalone.join("current")).unwrap();
    symlink(standalone.join("current/bin/codex"), home.join(".local/bin/codex")).unwrap();
    symlink(home.join(".local/bin/codex"), home.join("codex")).unwrap();

    assert_eq!(
        binary_reads(&home, &home.join("codex")),
        vec![home.join(".local/bin"), standalone.clone(), release.clone()]
    );
    let plain = home.join(".opencode/bin");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join("opencode"), "").unwrap();
    assert_eq!(binary_reads(&home, &plain.join("opencode")), vec![plain.clone()]);
    assert!(binary_reads(&home, Path::new("/usr/bin/true")).is_empty());
    let _ = std::fs::remove_dir_all(&home);
}

/// A worker's command sandbox (D-232, D-233, D-336): reads under the operator's
/// HOME closed but for what the seat needs, the credential paths closed even
/// there, plus the private HOME's keychain link where there is one (D-226).
#[allow(clippy::too_many_arguments)]
fn worker_sandbox(
    layout: &Layout,
    host: &Host,
    harness: &'static dyn Harness,
    target: &Path,
    cwd: &Path,
    home: &Path,
    isolation: &harness::ConfigAndCredentialIsolation,
    context: &PaneContext,
) -> guardrail::WorkerSandbox {
    let mut deny_dirs = Vec::new();
    let mut deny_files = Vec::new();
    if let Some(operator) = host.operator_home.as_deref() {
        deny_dirs.extend(CREDENTIAL_DIRS.iter().map(|rel| operator.join(rel)));
        deny_files.extend(CREDENTIAL_FILES.iter().map(|rel| operator.join(rel)));
        // Claude Code's account file, in the operator's HOME as in a seat's config dir.
        deny_files.push(operator.join(harness::claude_code().spec().config_dir.seed_file));
    }
    if isolation.private_home && isolation.operator_store_follows_home {
        deny_dirs.push(home.join("Library").join("Keychains"));
    }
    let git = layout.clone_root(target).join(".git");
    let mut hosts: Vec<String> = guardrail::WORKER_HOSTS.iter().map(|h| h.to_string()).collect();
    for extra in &context.launch.fence_hosts {
        if !hosts.contains(extra) {
            hosts.push(extra.clone());
        }
    }
    let cargo_bin =
        host.toolchain.as_ref().map(|_| layout.fleet_toolchain().cargo_home.join("bin"));
    let mut read_allow = vec![cwd.to_path_buf(), layout.clone_root(target), layout.socket()];
    read_allow.extend([layout.shell().join("cargo"), layout.shell().join("rustup")]);
    read_allow.push(home.to_path_buf());
    read_allow.extend(host.fleet_bin.clone());
    if let Some(operator) = &host.toolchain {
        read_allow.extend(toolchain_reads(operator));
    }
    if let Some(operator) = host.operator_home.as_deref() {
        let path = host.worker_path(cargo_bin.as_deref());
        read_allow.extend(path_reads(operator, &path));
        if let Some(bin) = host.harness_bin(harness) {
            read_allow.extend(binary_reads(operator, bin));
        }
    }
    read_allow.extend(context.launch.fence_allow.iter().map(PathBuf::from));
    guardrail::WorkerSandbox {
        home_fence: host.operator_home.clone(),
        read_allow,
        deny_dirs,
        deny_files,
        target_git: std::fs::canonicalize(&git).unwrap_or(git),
        worktree_git: worktree_git(cwd),
        shell: layout.shell(),
        home: home.to_path_buf(),
        allow: context.launch.fence_allow.iter().map(PathBuf::from).collect(),
        hosts,
        socket: layout.socket(),
    }
}

/// What a worker seat is refused with when this machine has no login for its
/// harness (C75).
///
/// **Kept out of the call site**: it is the one sentence standing between the
/// operator and a pane that would look perfectly healthy while logged out, so it
/// is somewhere a test can read it.
///
/// It names the harness and the command, because the operator's next action is
/// that command and nothing else — the same answer `LoginInstruction` gives on
/// the gate (C72), reached from the one place that discovers the gap at spawn.
fn no_operator_login(harness: &'static dyn Harness) -> String {
    let spec = harness.spec();
    format!(
        "this seat runs on your {} login, but no {} login was readable on this machine. \
         Run `{}` in your own terminal{}, then start the fleet again.",
        spec.name,
        spec.name,
        spec.login.command,
        match spec.login.then {
            Some(then) => format!(" and {then}"),
            None => String::new(),
        }
    )
}

/// Refuse a config dir that is, or sits under, a link inside `_shell`: a pane
/// could have planted one at the operator's own files, and seeding writes and
/// deletes there.
fn refuse_linked_config(layout: &Layout, config_dir: &Path) -> Result<(), String> {
    let shell = layout.shell();
    for dir in config_dir.ancestors().take_while(|d| d.starts_with(&shell)) {
        if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!(
                "{} is a link; a pane config dir must be fleetor's own",
                dir.display()
            ));
        }
    }
    Ok(())
}

/// What the operator is told when `orch` spawns on its own config dir (WP-14).
///
/// Kept separate from [`place_orch`] so the wording is pinned by a test: this is
/// the one notice standing between the operator and a pane that looks perfectly
/// healthy while being logged out. `orch` keeps its login through
/// `CLAUDE_SECURESTORAGE_CONFIG_DIR`, which is an internal of Claude Code and
/// version-stamped at 2.1.224 in `docs/notes/orch-config-dir-notes.md`. If a future
/// release stops honouring it, `orch` boots into an empty credential namespace,
/// reaches its input box, and fails on its first turn while every `fleet send`
/// reports `accepted`. The fix is the harness's own login (`HarnessSpec::login`), so
/// the operator needs the sentence more than they need the machinery to detect it.
fn orch_config_dir_notice(config_dir: &Path, spec: &HarnessSpec) -> String {
    // The binary is named off checkpoint 1 rather than spelled here (#23): this
    // sentence tells the operator their *own* install is untouched, and naming the
    // wrong vendor's binary in it is a sentence that reassures about nothing.
    let login = match spec.login.then {
        Some(then) => format!("`{}` then `{then}`", spec.login.command),
        None => format!("`{}`", spec.login.command),
    };
    format!(
        "orch is running on the fleet's own config dir at {}, so its transcript is \
         archived with the run. It keeps your login. If the orch pane reports it is not \
         logged in, log in with {login} in a terminal of your own and relaunch the fleet.",
        config_dir.display(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finder_style_host_still_finds_a_harness_for_orch_and_its_directory_for_workers() {
        let dir = std::env::temp_dir().join(format!("fleetor-finder-{}", std::process::id()));
        let bin = dir.join(".opencode/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let name = harness::registered().last().unwrap().spec().program.bin;
        std::fs::write(bin.join(name), "").unwrap();

        let mut host = Host {
            operator_home: Some(dir.clone()),
            inherited_path: "/usr/bin:/bin".into(),
            operator_path: "/nvm/bin".into(),
            ..Host::bare()
        };
        assert!(host.orch_path().contains("/nvm/bin:/usr/bin:/bin"), "{}", host.orch_path());
        host.harness_dirs = host.harness_dirs_on_orch_path();
        assert_eq!(host.harness_dirs, vec![bin.clone()]);
        let worker = host.worker_path(None);
        assert!(worker.split(':').any(|r| Path::new(r) == bin), "{worker}");
        assert!(!worker.contains(".cargo/bin"), "{worker}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discovery_records_the_found_path_and_skips_a_binary_in_the_fleet_root() {
        let dir = std::env::temp_dir().join(format!("fleetor-absbin-{}", std::process::id()));
        let real = dir.join("real");
        let link = dir.join("links");
        let root = dir.join("fleet");
        let planted = root.join("_shell/cargo/bin");
        for d in [&real, &link, &planted] {
            std::fs::create_dir_all(d).unwrap();
        }
        let h = harness::registered()[0];
        let name = h.spec().program.bin;
        std::fs::write(real.join(name), "").unwrap();
        std::os::unix::fs::symlink(real.join(name), link.join(name)).unwrap();
        std::fs::write(planted.join(name), "").unwrap();
        let into_root = dir.join("into-root");
        std::fs::create_dir_all(&into_root).unwrap();
        std::os::unix::fs::symlink(planted.join(name), into_root.join(name)).unwrap();

        let host = Host {
            inherited_path: format!(
                "{}:{}:{}",
                planted.display(),
                into_root.display(),
                link.display()
            ),
            fleet_root: Some(root.clone()),
            ..Host::bare()
        };
        let bins = host.harness_bins_on_orch_path();
        let expect = link.join(name);
        assert_eq!(bins.iter().find(|(n, _)| *n == h.spec().name).map(|(_, p)| p), Some(&expect));
        assert_eq!(host.harness_dirs_on_orch_path(), vec![link.clone()]);

        let host = Host { harness_bins: bins, ..host };
        assert_eq!(host.harness_bin(h), Some(expect.as_path()));
        assert_eq!(Host::bare().harness_bin(h), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_scratch_layout_derives_everything_under_itself() {
        let layout = Layout::under("/scratch/fleet");
        for path in [
            layout.shell(),
            layout.testbed(),
            layout.config_file(),
            layout.socket(),
            layout.pane_config(&SessionsId::new("run-1"), PaneId::Orch),
            layout.worker_home(2),
            layout.fleet_toolchain().cargo_home,
            layout.fleet_toolchain().rustup_home,
            layout.worktree(Path::new("/some/repo"), &SessionsId::new("run-1"), 1),
        ] {
            assert!(
                path.starts_with("/scratch/fleet"),
                "{} escaped the layout it was derived from",
                path.display()
            );
        }
    }

    #[test]
    fn a_bare_host_has_nothing_on_it() {
        let host = Host::bare();
        assert!(host.fleet_bin.is_none(), "a bare machine has no built `fleet`");
        assert!(host.pane_program.is_none(), "a bare machine has no stand-in override");
        assert!(host.toolchain.is_none(), "a bare machine has no rustup");
        assert!(host.harnesses.is_empty(), "and nobody has asked a harness about it (#34)");
        assert!(host.harness_notices().is_empty(), "so there is nothing to tell the operator");
    }

    /// **The spawn path's discovery does not run a harness diagnostic** (#34; C8).
    ///
    /// [`Host::discover`] runs before every pane comes up. The codex probe makes a
    /// live provider reachability request, so a spawn path that took it would put a
    /// network round trip between a click and a pty — and D13's "discovered per
    /// spawn, not once at bootstrap" is affordable only because everything on it is
    /// a filesystem check.
    ///
    /// The behavioural half of the pin. `tests/placement_reads_nothing.rs` reads
    /// this file's source for the other half, because a probe reached through some
    /// other call site would produce the identical value here.
    #[test]
    fn the_spawn_paths_discovery_asks_no_harness_anything() {
        assert!(
            Host::discover().harnesses.is_empty(),
            "a harness diagnosis is a subprocess and a network request; it belongs on the \
             gate (`Host::discover_for_the_gate`) and nowhere the spawn path reaches",
        );
    }

    /// Moved here with the notice itself when `orch` moved onto the placement
    /// seam. WP-14 put `orch` on a fleet-owned config dir, and the variable that
    /// keeps its login is a Claude Code internal. If a release stops honouring it
    /// the pane still looks healthy — input box, `accepted` on every send — and
    /// only its turns fail. So the notice has to name the string the pane will
    /// show and the move that fixes it, not merely announce that a directory
    /// changed.
    #[test]
    fn the_orch_config_dir_notice_says_what_to_do_if_the_login_did_not_carry() {
        for entry in harness::registered() {
            let spec = entry.spec();
            let text = orch_config_dir_notice(
                Path::new("/Users/me/.fleetor/_shell/pane-config/orch"),
                spec,
            );
            assert!(text.contains("/Users/me/.fleetor/_shell/pane-config/orch"), "{text}");
            assert!(text.contains("archived with the run"), "why it moved at all: {text}");
            assert!(text.contains(spec.login.command), "{}'s own login: {text}", spec.name);
            if let Some(then) = spec.login.then {
                assert!(text.contains(then), "and its second step: {text}");
            }
        }
    }

    /// A scratch directory for [`ensure_repository`], outside any repository so
    /// the test does not pass by finding this one.
    fn loose_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fleetor-ensure-repo-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_empty_target_still_gets_a_commit_a_worktree_can_branch_from() {
        let dir = loose_dir("empty");
        let said =
            ensure_repository(&dir, None).expect("an empty directory can be made a repository");
        assert!(
            git(&dir, &["rev-parse", "--verify", "-q", "HEAD"]),
            "`git worktree add` needs a commit"
        );
        assert!(said.expect("making one is announced").contains("an empty initial commit"));
        assert_eq!(
            ensure_repository(&dir, None),
            Ok(None),
            "and the second worker finds a repository"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **R26: the brief a worker is handed names the branch its worktree is
    /// actually on.** Both halves are computed here rather than asserted as
    /// literals, so this cannot pass by agreeing with a stale spelling — it reads
    /// the branch out of the worktree `ensure_worktree` just made. The absence of
    /// this test is why `fleet/worker-N` outlived D-067 by a month (R25).
    #[test]
    fn the_brief_names_the_branch_the_worktree_is_actually_on() {
        let target = loose_dir("branch-agreement");
        let layout = Layout::under(target.with_extension("fleet"));
        let sess = SessionsId::new("test-session");
        prepare(&layout, &target, &sess);
        let dir = ensure_worktree(&layout, &target, 3, &sess).expect("a worktree for worker-3");

        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["branch", "--show-current"])
            .output()
            .expect("git reports the branch it checked out");
        let on = String::from_utf8_lossy(&out.stdout).trim().to_string();
        assert!(!on.is_empty(), "the worktree is not on a branch at all");

        let brief = fleetor_core::brief::render_worker(
            fleetor_core::brief::DEFAULT_WORKER,
            PaneId::Worker(3),
            &PaneId::roster(&[1, 2, 3]),
            &dir.display().to_string(),
            &worker_branch_prefix(&target, &sess),
        );
        assert!(brief.contains(&on), "the brief does not name `{on}`: {brief}");

        let _ = std::fs::remove_dir_all(&target);
        let _ = std::fs::remove_dir_all(layout.root());
    }

    /// R23: two sessions on the same target get different worktrees and
    /// branches, and reopening the first returns to the first's path — driven
    /// through `ensure_worktree`, not asserted as literals (R25).
    #[test]
    fn two_sessions_on_the_same_target_get_different_worktrees_and_reopening_returns() {
        let target = loose_dir("session-worktrees");
        let layout = Layout::under(target.with_extension("fleet"));

        let sess_a = SessionsId::new("session-a");
        let sess_b = SessionsId::new("session-b");
        prepare(&layout, &target, &sess_a);
        prepare(&layout, &target, &sess_b);

        let dir_a = ensure_worktree(&layout, &target, 0, &sess_a).expect("worktree for session-a");
        let dir_b = ensure_worktree(&layout, &target, 0, &sess_b).expect("worktree for session-b");
        assert_ne!(dir_a, dir_b, "different sessions must get different worktrees");

        let branch_a = git_branch(&dir_a);
        let branch_b = git_branch(&dir_b);
        assert_ne!(branch_a, branch_b, "different sessions must get different branches");

        let dir_a2 = ensure_worktree(&layout, &target, 0, &sess_a).expect("reopen session-a");
        assert_eq!(dir_a, dir_a2, "reopening a session must return to its worktree");

        let _ = std::fs::remove_dir_all(&target);
        let _ = std::fs::remove_dir_all(layout.root());
    }

    fn prepare(layout: &Layout, target: &Path, sessions: &SessionsId) -> Vec<String> {
        let (_, mut notices) = ensure_project(layout, target, None, true).expect("a project clone");
        notices.extend(ensure_fleet(layout, target, sessions).expect("the fleet's checkouts"));
        notices
    }

    fn branches(repo: &Path) -> Vec<String> {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["branch", "--format=%(refname:short)"])
            .output()
            .expect("git lists branches");
        String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect()
    }

    #[test]
    fn a_lineage_footprint_names_its_worktrees_and_branches_only() {
        let target = loose_dir("footprint");
        let layout = Layout::under(target.with_extension("fleet"));
        let (a, b) = (SessionsId::new("a"), SessionsId::new("b"));
        prepare(&layout, &target, &a);
        prepare(&layout, &target, &b);
        ensure_worktree(&layout, &target, 2, &a).expect("worker-2 of a");

        let fp = lineage_footprint(&layout, &target, &a);
        assert_eq!(fp.clone, layout.clone_root(&target));
        assert_eq!(fp.worktrees.len(), 3, "orch, integration, worker-2: {:?}", fp.worktrees);
        let mut want = vec![integration_branch(&target, &a), worker_branch(&target, &a, 2)];
        want.sort();
        let mut got = fp.branches.clone();
        got.sort();
        assert_eq!(got, want, "never b's branches");

        let _ = std::fs::remove_dir_all(&target);
        let _ = std::fs::remove_dir_all(layout.root());
    }

    /// D-362: a fleet lives in the clone. The operator's folder gains no branch and
    /// no worktree, and a new fleet starts from the folder's last commit.
    #[test]
    fn a_fleet_leaves_the_operators_folder_untouched() {
        let target = loose_dir("untouched");
        let layout = Layout::under(target.with_extension("fleet"));
        let sess = SessionsId::new("s1");
        prepare(&layout, &target, &sess);
        let before = branches(&target);

        ensure_worktree(&layout, &target, 1, &sess).expect("a worker worktree");
        assert_eq!(branches(&target), before, "no fleet branch in the operator's repo");
        assert!(
            !target.join(".git/worktrees").exists(),
            "no worktree registered in the operator's repo"
        );

        let clone = layout.clone_root(&target);
        let in_clone = branches(&clone);
        assert!(in_clone.contains(&integration_branch(&target, &sess)), "{in_clone:?}");
        assert!(in_clone.contains(&worker_branch(&target, &sess, 1)), "{in_clone:?}");

        std::fs::write(target.join("new.txt"), "later").unwrap();
        assert!(git(&target, &["add", "new.txt"]));
        assert!(git(
            &target,
            &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "later"]
        ));
        std::fs::write(target.join("dirty.txt"), "uncommitted").unwrap();
        let next = SessionsId::new("s2");
        let (_, _) = ensure_project(&layout, &target, None, true).expect("refresh");
        let notices = ensure_fleet(&layout, &target, &next).expect("a second fleet");
        assert!(notices.iter().any(|n| n.contains("uncommitted")), "{notices:?}");
        let dir = ensure_worktree(&layout, &target, 1, &next).expect("second fleet's worker");
        assert!(dir.join("new.txt").exists(), "the new fleet starts from the latest commit");
        assert!(!dir.join("dirty.txt").exists(), "uncommitted edits stay in the folder");

        let _ = std::fs::remove_dir_all(&target);
        let _ = std::fs::remove_dir_all(layout.root());
    }

    fn git_branch(dir: &Path) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["branch", "--show-current"])
            .output()
            .expect("git reports the branch");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn a_folder_inside_a_repository_means_the_whole_repository() {
        let dir = loose_dir("inside");
        std::fs::create_dir_all(dir.join("apps/web")).unwrap();
        std::fs::create_dir_all(dir.join("build/out")).unwrap();
        std::fs::write(dir.join("apps/web/a.txt"), "a").unwrap();
        std::fs::write(dir.join(".gitignore"), "build/\n").unwrap();
        ensure_repository(&dir, None).unwrap();
        let root = dir.canonicalize().unwrap();
        assert_eq!(whole_repository(&dir.join("apps/web"), None), Some(root));
        assert_eq!(whole_repository(&dir, None), None, "already the whole of it");

        // A folder the bigger repository ignores is not a part of it, and gets its own.
        let ignored = dir.join("build/out");
        assert_eq!(whole_repository(&ignored, None), None);
        assert_eq!(repo_state(&ignored), RepoState::None);
        assert!(ensure_repository(&ignored, None).unwrap().unwrap().contains("ran `git init`"));
        assert!(ignored.join(".git").exists());

        // Dotfiles kept in HOME do not make a project there part of them.
        let project = dir.join("apps/web");
        assert_eq!(whole_repository(&project, Some(&dir)), None);
        assert_eq!(repo_state(&project), RepoState::None);
        let loose = loose_dir("not-inside");
        assert_eq!(whole_repository(&loose, None), None);
        let _ = std::fs::remove_dir_all(&loose);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_repository_with_no_commits_gets_its_first_one() {
        let dir = loose_dir("unborn");
        assert!(git(&dir, &["init", "-q", "-b", "trunk"]));
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        std::fs::write(dir.join(".env"), "TOKEN=1").unwrap();
        assert_eq!(repo_state(&dir), RepoState::Empty);
        let said = ensure_repository(&dir, None).unwrap().expect("it is announced");
        assert!(said.contains("had no commits") && said.contains("the 1 file in it"), "{said}");
        assert_eq!(git_out(&dir, &["ls-files"]).unwrap(), "a.txt", "secrets stay out");
        assert_eq!(git_out(&dir, &["symbolic-ref", "--short", "HEAD"]).unwrap(), "trunk");
        assert_eq!((repo_state(&dir), ensure_repository(&dir, None)), (RepoState::Ready, Ok(None)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_home_with_an_empty_repository_is_still_never_committed() {
        let dir = loose_dir("unborn-home");
        assert!(git(&dir, &["init", "-q"]));
        let why = ensure_repository(&dir, Some(&dir)).expect_err("a home is refused either way");
        assert!(why.contains("your home directory"), "{why}");
        assert_eq!(repo_state(&dir), RepoState::Empty, "nothing was committed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unborn_branch_beside_real_commits_is_left_to_the_operator() {
        let dir = loose_dir("orphan");
        ensure_repository(&dir, None).unwrap();
        let commit = git_out(&dir, &["rev-parse", "HEAD"]).unwrap();
        assert!(git(&dir, &["symbolic-ref", "HEAD", "refs/heads/elsewhere"]));
        assert_eq!(ensure_repository(&dir, None), Ok(None));
        let layout = Layout::under(dir.with_extension("fleet"));
        let why = ensure_project(&layout, &dir, None, true).expect_err("no commit to start from");
        assert!(why.contains("has no commits; switch"), "{why}");
        assert_eq!(git_out(&dir, &["rev-list", "--all"]).unwrap(), commit, "no new commit");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_git_cannot_add_is_named_and_the_fleet_still_starts() {
        let dir = loose_dir("unaddable");
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        assert!(git(&dir.join("inner"), &["init", "-q"]));
        let said = ensure_repository(&dir, None).unwrap().unwrap();
        assert!(said.contains("Git could not add inner/, so the fleet does not see it."), "{said}");
        assert_eq!(git_out(&dir, &["ls-files"]).unwrap(), "a.txt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_operators_home_is_never_made_a_repository() {
        let dir = loose_dir("home");
        std::fs::write(dir.join("secrets.txt"), "not for a commit").unwrap();
        let why = ensure_repository(&dir, Some(&dir))
            .expect_err("`git add -A` in a home commits a machine");
        assert!(why.contains("your home directory"), "{why}");
        assert!(!dir.join(".git").exists(), "refused before anything was written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_ancestor_of_home_is_never_made_a_repository() {
        let parent = loose_dir("ancestor");
        let home = parent.join("me");
        std::fs::create_dir_all(&home).unwrap();
        let why = ensure_repository(&parent, Some(&home)).expect_err("a parent of home");
        assert!(why.contains("a parent of your home directory"), "{why}");
        assert!(!parent.join(".git").exists());
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn a_dot_directory_of_home_or_inside_one_is_never_made_a_repository() {
        let root = loose_dir("dotdir");
        let home = root.join("me");
        let inner = home.join(".codex/x");
        std::fs::create_dir_all(&inner).unwrap();
        for target in [home.join(".codex"), inner] {
            let why = ensure_repository(&target, Some(&home)).expect_err("a dot-directory");
            assert!(why.contains("dot-directory"), "{why}");
            assert!(!target.join(".git").exists());
        }
        let project = home.join("project");
        std::fs::create_dir_all(&project).unwrap();
        assert!(ensure_repository(&project, Some(&home)).is_ok(), "a normal folder is fine");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn secret_files_stay_out_of_the_initial_commit_and_the_tree_gets_no_new_file() {
        let dir = loose_dir("secrets");
        std::fs::write(dir.join(".env"), "TOKEN=1").unwrap();
        std::fs::write(dir.join("server.pem"), "key").unwrap();
        std::fs::write(dir.join("main.rs"), "fn main() {}").unwrap();
        ensure_repository(&dir, None).expect("a repository");
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["ls-files"])
            .output()
            .unwrap();
        let tracked = String::from_utf8_lossy(&out.stdout).to_string();
        assert_eq!(tracked.trim(), "main.rs", "{tracked}");
        assert!(!dir.join(".gitignore").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_operator_layout_is_the_dot_fleetor_tree() {
        // Off the process environment, so it holds under any `$HOME` and any
        // `FLEETOR_TEST_ROOT` the runner has.
        let layout = Layout::from_env(None, Some("/Users/op".into()));
        assert_eq!(layout.root(), Path::new("/Users/op/.fleetor"));
        let empty = Layout::from_env(Some("".into()), Some("/Users/op".into()));
        assert_eq!(empty.root(), layout.root());
        let test = Layout::from_env(Some("/roots/wt".into()), Some("/Users/op".into()));
        assert_eq!(test.root(), Path::new("/roots/wt"));
        assert_eq!(layout.shell(), layout.root().join("_shell"));
        assert_eq!(layout.socket(), layout.shell().join("fleet.sock"));
    }
}
