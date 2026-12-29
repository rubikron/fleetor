//! The conformance driver: **one pass per registered harness**, over the same
//! assertions (WP-25, M23, C17, C19, C20).
//!
//! This module is the shape, not the assertions. It places a real fleet's worth
//! of panes through [`placement::place`] against a scratch layout, once for every
//! entry in the harness registry, and hands each checkpoint file a [`Pass`] to
//! assert against. The checkpoints themselves live beside it, split by number:
//!
//!  - `tests/harness_conformance_1_7.rs` — program and base arguments, brief
//!    carrier, model flag and posture, config dir and its seeding, credential
//!    wiring and the scrub, config and credential isolation, write-guardrail
//!    install.
//!  - `tests/harness_conformance_8_14.rs` — outbound reachability, typing
//!    profile, command channel, gauge, orphan names, transcript, project identity
//!    and trust.
//!
//! **How to add checkpoints 8–14 without editing the file next door.** Write a
//! new top-level test binary, `mod conformance;`, and one `#[test]` per
//! checkpoint whose whole body is [`for_each_registered`]. Everything a
//! checkpoint can look at is on [`Pass`]; if a checkpoint needs something the
//! pass does not carry, add it *here* — a field, or a method like
//! [`Pass::place_worker_against`] — rather than placing panes of your own, so
//! that both files keep asserting against the same bring-up. The one thing that
//! must not move is the rule below.
//!
//! ## The rule every checkpoint here obeys
//!
//! **Assert end to end through [`placement::place`], never against the spec
//! constant.** A test that reads `CLAUDE_CODE_SPEC` and agrees with it tests the
//! constant; a test that drives `place` and finds the spec's answer in the
//! command, in the seeded files, or in the notices tests the seam. The spec is an
//! *input* to every assertion below — it says what to look for — and the
//! observable output of `place` is what is looked at. That is what makes this
//! suite the safety net for the migrate batches: they move the literals onto the
//! spec underneath a `place` whose caller-observable behaviour does not change,
//! so a batch that breaks behaviour fails here rather than passing quietly.
//!
//! **A harness that stubs a checkpoint fails rather than compiling quietly.**
//! Each checkpoint below refuses the empty answer — an empty program name, an
//! empty seed-key list, a scrub list that removes nothing an attended seat is
//! actually given — because an assertion that would pass against a stub is worse
//! than no assertion: it reads as coverage.
//!
//! ## Nothing here touches the operator's installation
//!
//! `tests/placement.rs`'s discipline exactly: the layout and the host arrive as
//! values, every path is under a scratch root this module makes and removes, and
//! **nothing here sets an environment variable**. The credential, the model, the
//! endpoint and the posture are all distinctive scratch values, so finding one on
//! a command proves it travelled from the caller rather than coinciding with a
//! default.

#![allow(dead_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD, Engine};
use fleetor_core::event::NoticeLevel;
use fleetor_core::pane::PaneId;
use fleetor_shell::placement::harness::{registered, Harness, Transport};
use fleetor_shell::placement::{self, HarnessSpec, Host, Layout, PaneSpec, Placed};
use fleetor_shell::prompts::PaneContext;
use fleetor_shell::pty::{Emit, PaneRegistry};
use fleetor_shell::runs;

// --- the values a pass hands in ------------------------------------------------

/// The marker the orchestrator's brief carries. Distinctive, so finding it proves
/// the brief travelled rather than that some default happened to match.
pub const ORCH_BRIEF_MARK: &str = "FLEETOR-CONFORMANCE-ORCH-BRIEF";

/// The marker a worker's brief carries. Different from the orchestrator's, so a
/// harness that hands every seat the same brief fails rather than passing on one
/// of them.
pub const WORKER_BRIEF_MARK: &str = "FLEETOR-CONFORMANCE-WORKER-BRIEF";

/// The model the caller names for unattended seats.
pub const WORKER_MODEL: &str = "fleetor-conformance-worker-model";

/// The permission posture the caller names for unattended seats. Deliberately not
/// a value any harness would default to.
pub const WORKER_POSTURE: &str = "fleetor-conformance-posture";

/// The slot the pass's worker is placed in.
pub const WORKER_SLOT: fleetor_core::pane::Slot = 1;

// --- one pass ------------------------------------------------------------------

/// One registered harness, and the panes `place` actually produced for it.
///
/// Two seats, because between them they carry every asymmetry checkpoints 1–7 are
/// about: [`Pass::orch`] is the operator's own, attended, on their account, and
/// [`Pass::worker`] is fenced, unattended, on the fleet's credential. A checkpoint
/// asserted on only one of them cannot tell "this harness wires the credential"
/// from "this harness wires the credential everywhere", which is the failure
/// D-062 exists to prevent.
pub struct Pass {
    /// The registry entry this pass is for.
    pub harness: &'static dyn Harness,
    /// Its fourteen answers — the *input* to every assertion, never the thing
    /// asserted against itself.
    pub spec: &'static HarnessSpec,

    /// The scratch root. The layout and the target are both inside it, and it is
    /// removed when the pass drops.
    pub root: PathBuf,
    /// Where this fleet lives, for this pass.
    pub layout: Layout,
    /// The repository the fleet was pointed at — a real git repo, so the worker
    /// gets its own worktree rather than the announced fallback.
    pub target: PathBuf,
    /// What the caller handed placement: briefs carrying the two marks above, and
    /// launch values distinctive enough to prove they travelled.
    pub context: PaneContext,
    /// A machine with a `fleet` binary and the fleet's key on it, and **nothing
    /// else** — no operator home, no toolchain, no stand-in pane program. The
    /// machine-with-nothing case, which is what makes "created fresh rather than
    /// snapshotted from the operator's own" a thing a test can say.
    pub host: Host,

    /// The operator's own seat, placed — `None` for a harness that may not take
    /// it ([`HarnessSpec::takes_the_operators_seat`]), whose refusal is asserted.
    pub orch: Option<Placed>,
    /// One fenced worker, placed.
    pub worker: Placed,
    /// The directory that worker was placed in: its own checkout of the target.
    pub worker_cwd: PathBuf,

    /// **Connections held open on the transcripts this pass planted** — the
    /// fixture half of checkpoint 13's transport assertion (#39).
    ///
    /// A harness whose transport is [`Transport::SqliteBackup`] has its transcript
    /// planted as a real WAL-mode database, and a WAL database is only interesting
    /// to this suite while its committed rows are still *in the log*: SQLite
    /// checkpoints and unlinks the `-wal` when the last connection closes, and a
    /// checkpointed database is one a plain file copy would take correctly. So the
    /// connection stays open across the harvest, which is also what a live pane
    /// would be doing.
    ///
    /// A `RefCell` because [`for_each_registered`] hands each checkpoint a `&Pass`,
    /// and this is the one thing planting has to keep rather than return.
    pub open_stores: RefCell<Vec<rusqlite::Connection>>,
}

/// Run `check` once per registered harness, and return how many times it ran.
///
/// `tag` names the checkpoint and only reaches the scratch directory's name, so a
/// failure says which harness and which checkpoint without two tests colliding on
/// disk.
pub fn for_each_registered(tag: &str, check: impl Fn(&Pass)) -> usize {
    let all = registered();
    assert!(
        !all.is_empty(),
        "no harness is registered, so this suite asserts nothing — a suite with one \
         registered harness is the point, a suite with none is decoration",
    );
    for harness in all {
        let pass = Pass::place(tag, *harness);
        check(&pass);
    }
    all.len()
}

impl Pass {
    /// Bring both seats up for one harness, against a scratch root of its own.
    fn place(tag: &str, harness: &'static dyn Harness) -> Self {
        let spec = harness.spec();
        let root = std::env::temp_dir().join(format!(
            "fleetor-conformance-{tag}-{}-{}-{:?}",
            spec.name,
            std::process::id(),
            std::thread::current().id(),
        ));
        let _ = std::fs::remove_dir_all(&root);
        let layout = Layout::under(root.join("state"));
        let target = root.join("repo");
        init_repo(&target);

        let context = conformance_context();
        let operator_home = root.join("operator-home");
        std::fs::create_dir_all(operator_home.join("Library").join("Keychains")).unwrap();
        let host = Host {
            fleet_bin: Some(root.join("fleet")),
            operator_logins: vec![a_login(spec)],
            operator_home: Some(operator_home),
            ..Host::bare()
        };

        let orch = placement::place(PaneSpec::orch(harness), &layout, &host, &target, &context);
        let orch = if spec.takes_the_operators_seat() {
            Some(orch.expect("placing the operator's own seat against a scratch layout"))
        } else {
            assert!(
                orch.is_err(),
                "{}: writes into its checkout and was placed on the orchestrator's, which \
                 is the operator's own repository",
                spec.name,
            );
            None
        };
        let worker = placement::place(
            PaneSpec::worker(WORKER_SLOT, harness).with_model(WORKER_MODEL),
            &layout,
            &host,
            &target,
            &context,
        )
        .expect("placing a fenced worker against the same scratch layout");

        // The worker really is in its own checkout rather than the announced
        // fallback — otherwise every containment claim below would be about the
        // target repository instead of about the fleet's own tree.
        let worker_cwd = layout.worktree(&target, &context.sessions, WORKER_SLOT);
        assert!(
            worker_cwd.join(".git").exists(),
            "the pass needs a worker in its own worktree, not the shared checkout",
        );

        let pass = Self {
            harness,
            spec,
            root,
            layout,
            target,
            context,
            host,
            orch,
            worker,
            worker_cwd,
            open_stores: RefCell::new(Vec::new()),
        };
        pass.assert_placed_as_the_harness_under_test();
        pass
    }

    /// **Every seat was placed as the harness this pass is for.**
    ///
    /// It was trivially true while exactly one harness was registered, and it was
    /// written to be the thing that failed — loudly, in every checkpoint at once —
    /// on the day a second one was registered without `place` being able to be
    /// told which to place. That day is #33: [`PaneSpec::orch`] and
    /// [`PaneSpec::worker`] carry the answer, so this is now the assertion that a
    /// pass really did drive its own harness rather than the first one in the
    /// registry. It is here rather than in one checkpoint because it is a
    /// precondition of all of them.
    fn assert_placed_as_the_harness_under_test(&self) {
        for (seat, placed) in self.seats() {
            assert!(
                std::ptr::eq(placed.harness, self.spec),
                "{seat} was placed as {} while this pass is for {} — `place` has no way \
                 to be told which harness to place, so a second registered harness \
                 cannot be conformance-tested until it does",
                placed.harness.name,
                self.spec.name,
            );
        }
    }

    /// The two seats, named for failure messages: the attended one first.
    pub fn seats(&self) -> Vec<(&'static str, &Placed)> {
        let mut seats: Vec<(&'static str, &Placed)> =
            self.orch.iter().map(|orch| ("orch", orch)).collect();
        seats.push(("worker", &self.worker));
        seats
    }

    /// This seat's guardrail settings document: under its config dir, or in its
    /// checkout for a harness whose settings file lives there.
    pub fn settings_text(&self, seat: &str, placed: &Placed) -> String {
        let install = &self.spec.guardrail;
        if !install.settings_in_worktree {
            return self.config_text(placed, install.settings_file);
        }
        let path = self.cwd_of(seat).join(install.settings_file);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    }

    /// The trust record a placed pane holds for `key`, from one document keyed by
    /// project or from that project's own file ([`ProjectIdentityAndTrust::file_per_project`]).
    pub fn trust_record(&self, placed: &Placed, key: &str) -> Option<serde_json::Value> {
        let identity = &self.spec.project_identity;
        if identity.file_per_project() {
            let path = self.config_dir(placed).join(identity.trust_file_for(key));
            return document(&std::fs::read_to_string(path).ok()?).ok();
        }
        let text = self.config_text(placed, identity.trust_file);
        record_under(&document(&text).ok()?, key)
    }

    /// The unattended seat's own working directory, and the attended one's.
    pub fn cwd_of(&self, seat: &str) -> PathBuf {
        match seat {
            "orch" => self.layout.orch_worktree(
                &self.target,
                &fleetor_shell::placement::SessionsId::new(
                    fleetor_shell::placement::UNASSIGNED_SESSIONS,
                ),
            ),
            _ => self.worker_cwd.clone(),
        }
    }

    /// The configuration directory a placed pane was actually pointed at —
    /// **read off the command rather than re-derived from the layout**, so a
    /// harness that seeds one directory and points the pane at another fails here
    /// instead of passing twice.
    pub fn config_dir(&self, placed: &Placed) -> PathBuf {
        let var = self.spec.config_dir.env_var;
        PathBuf::from(
            env_on(placed, var)
                .unwrap_or_else(|| panic!("the command must set {var}, checkpoint 4's own name")),
        )
    }

    /// Everything under a placed pane's configuration directory, as text where it
    /// is text. The seeded file, the settings file and anything else a harness
    /// writes are all in here, so a checkpoint can look for a key without knowing
    /// the file format.
    pub fn config_text(&self, placed: &Placed, file: &str) -> String {
        let path = self.config_dir(placed).join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    }

    /// Whether `path` is inside the layout this pass handed placement, or inside
    /// the target it handed it. Those two are the whole of what a placement may
    /// name.
    pub fn is_contained(&self, path: &Path) -> bool {
        // A root that does not exist yet resolves through its nearest existing parent.
        let resolved = path
            .ancestors()
            .find_map(|up| {
                let real = std::fs::canonicalize(up).ok()?;
                Some(real.join(path.strip_prefix(up).ok()?))
            })
            .unwrap_or_else(|| path.to_path_buf());
        [self.layout.root().to_path_buf(), self.target.clone()].iter().any(|allowed| {
            let allowed = std::fs::canonicalize(allowed).unwrap_or_else(|_| allowed.clone());
            resolved.starts_with(&allowed)
        })
    }

    /// Place a second worker against another repository, for the checkpoints about
    /// what survives a target switch. The config directory is the same one, which
    /// is the whole point.
    pub fn place_worker_against(&self, name: &str) -> (PathBuf, Placed) {
        let other = self.root.join(name);
        init_repo(&other);
        let placed = placement::place(
            PaneSpec::worker(WORKER_SLOT, self.harness).with_model(WORKER_MODEL),
            &self.layout,
            &self.host,
            &other,
            &self.context,
        )
        .expect("placing the same worker after a target switch");
        (other, placed)
    }

    // --- what checkpoints 8–14 needed the pass to carry -------------------------

    /// Place the attended seat against a machine that has **no `fleet` binary**,
    /// for the half of checkpoint 8 that is about a pane which cannot talk.
    ///
    /// Everything else about the machine is this pass's own, so the only thing
    /// that can differ between this placement and [`Pass::orch`] is the one fact
    /// being varied.
    /// What the operator is told when a seat is brought up on a machine with no
    /// `fleet` binary: the machine's own lines plus the placement's, as `fleet.rs`
    /// emits them. The orchestrator if this harness takes it, else a worker.
    pub fn notices_without_fleet_bin(&self) -> Vec<(NoticeLevel, String)> {
        let host = Host {
            fleet_bin: None,
            operator_logins: vec![a_login(self.spec)],
            operator_home: self.host.operator_home.clone(),
            ..Host::bare()
        };
        let (pane, spec) = if self.spec.takes_the_operators_seat() {
            (PaneId::Orch, PaneSpec::orch(self.harness))
        } else {
            (PaneId::Worker(WORKER_SLOT), PaneSpec::worker(WORKER_SLOT, self.harness))
        };
        let mut notices = placement::machine_notices(&host, pane);
        let placed = placement::place(spec, &self.layout, &host, &self.target, &self.context)
            .expect("placing a seat on a machine with no fleet binary");
        notices.extend(placed.notices);
        notices
    }

    /// Place both seats against a machine that **has** an operator installation,
    /// and return where that installation is along with the two placements.
    ///
    /// **Checkpoint 6's second machine, and #33 is why it exists.** The pass's own
    /// machine deliberately has nothing on it, which is what makes "the isolated
    /// directory is created fresh rather than snapshotted" a thing a test can say
    /// rather than assume. That was the whole story while every registered harness
    /// answered `seeds_from_operator: false`; a harness that answers `true` needs
    /// the other machine too, or the checkpoint can only refuse it.
    ///
    /// The operator's `HOME` here is a scratch directory under this pass's own
    /// root. It is never the machine's real one — [`Host::bare`] carries `None`
    /// and this suite sets no environment variable — so a seeder that walks it
    /// cannot reach the operator's own installation even by accident, which is the
    /// property `Seed::operator_home` was made a value for.
    pub fn place_against_an_operator_installation(&self) -> (PathBuf, Placed, Placed) {
        let home = self.root.join("an-operators-home");
        std::fs::create_dir_all(&home).expect("a scratch operator home");
        let host = Host {
            fleet_bin: self.host.fleet_bin.clone(),
            operator_logins: vec![a_login(self.spec)],
            operator_home: Some(home.clone()),
            ..Host::bare()
        };
        let orch = placement::place(
            PaneSpec::orch(self.harness),
            &self.layout,
            &host,
            &self.target,
            &self.context,
        )
        .expect("placing the attended seat against a machine with an operator home");
        let worker = placement::place(
            PaneSpec::worker(WORKER_SLOT, self.harness).with_model(WORKER_MODEL),
            &self.layout,
            &host,
            &self.target,
            &self.context,
        )
        .expect("placing a fenced seat against the same machine");
        (home, orch, worker)
    }

    /// The directory a placed pane's transcripts live in: checkpoint 13's `subdir`
    /// under the configuration directory the pane was **actually pointed at**, for
    /// the same reason [`Pass::config_dir`] reads that off the command.
    ///
    /// It does not exist after a placement, and that is correct rather than a bug:
    /// `place` makes the config dir and seeds it, and the harness's own process
    /// makes this one when it first writes a transcript. A checkpoint that wants a
    /// transcript to exist plants it.
    pub fn transcript_dir(&self, placed: &Placed) -> PathBuf {
        self.config_dir(placed).join(self.spec.transcript.subdir)
    }

    /// Plant one transcript file where a pane of this harness would leave it, in
    /// the form that harness would leave it in, and return where it was put.
    ///
    /// **Two things vary and both are read off the spec rather than assumed.**
    ///
    /// *Where.* `slug` stands in for whatever the harness names its per-project
    /// directory, and **that naming is deliberately not re-derived here**: it is
    /// not one of the fourteen answers, so a test that computed it would be
    /// encoding one vendor's rule as though it were the seam's (C54). A harness
    /// whose `subdir` is the empty string is saying its transcripts are in the
    /// configuration directory *itself*, and for such a harness there is no
    /// per-project level to stand in for — planting one anyway would put the file
    /// somewhere that harness never writes, and would let a harvest that only
    /// looked one level down pass for a layout it would miss in production.
    ///
    /// *What.* A [`Transport::Rename`] transcript is an append-only file, so the
    /// body is written as-is. A [`Transport::SqliteBackup`] one is a live WAL-mode
    /// database with the body in a `TEXT` column and the connection **left open**,
    /// so the row is still in the write-ahead log when the harvest runs — see
    /// [`Pass::open_stores`]. That is not decoration: it is the only state in which
    /// the difference between a backup and a file copy is observable, and a
    /// checkpoint that planted a checkpointed database would pass for a harvest
    /// that renamed.
    pub fn plant_transcript(&self, placed: &Placed, slug: &str, file: &str, body: &str) -> PathBuf {
        let mut dir = match self.spec.transcript.subdir {
            "" => self.transcript_dir(placed),
            _ => self.transcript_dir(placed).join(slug),
        };
        for _ in 1..self.spec.transcript.depth {
            dir = dir.join("session");
        }
        std::fs::create_dir_all(&dir).expect("a scratch transcript directory");
        let path = dir.join(file);
        match self.spec.transcript.transport {
            Transport::Rename => std::fs::write(&path, body).expect("a scratch transcript"),
            Transport::SqliteBackup => self.plant_live_database(&path, body),
        }
        path
    }

    /// One WAL-mode database with `body` committed into it and nothing
    /// checkpointed — checkpoint 13's fixture for [`Transport::SqliteBackup`].
    ///
    /// The table is shaped like the thing it stands in for (C12's `thread_items`,
    /// with the item's own JSON verbatim in a column) without claiming to be that
    /// vendor's schema: what the harvest is asserted on is that a database arrives
    /// whole, and it does not read a row of it.
    fn plant_live_database(&self, path: &Path, body: &str) {
        let conn = rusqlite::Connection::open(path).expect("a scratch thread store");
        conn.pragma_update(None, "journal_mode", "WAL").expect("WAL mode, which is the point");
        conn.execute("CREATE TABLE thread_items (item_json TEXT NOT NULL)", [])
            .expect("a scratch thread_items table");
        conn.execute("INSERT INTO thread_items (item_json) VALUES (?1)", [body])
            .expect("one committed item");
        // Held rather than dropped: closing the last connection checkpoints the
        // log into the main file and unlinks it, which would erase exactly the
        // condition this fixture exists to create.
        self.open_stores.borrow_mut().push(conn);
    }

    /// Rotate this pass's layout into an archive, and return the run directory
    /// that was written — the public path to checkpoint 13's harvest.
    ///
    /// A previous run has to exist for rotation to archive one, so one is put
    /// there. It is deliberately **not** a real database: rotation's documented
    /// fallback is that a log which cannot be opened must still be archivable,
    /// which is exactly what a checkpoint about transcripts wants — the harvest
    /// runs, and nothing here depends on the log itself.
    pub fn harvest_into_a_run(&self) -> PathBuf {
        let shell = self.layout.shell();
        std::fs::create_dir_all(&shell).expect("the layout's own shell directory");
        std::fs::write(shell.join("state.db"), b"not a database; rotation archives it anyway")
            .expect("a previous run for rotation to archive");
        // **Which seat directory this run's transcripts are in** (WP-27, R4).
        // Production's bootstrap writes this; without it rotation is looking at a
        // run that records no session directory and correctly archives none — so
        // the harness has to do what a boot does, or checkpoint 13 asserts against
        // a harvest that was never asked to run.
        runs::begin(&shell, 1_700_000_000_000, &self.target, &self.context.sessions, None);

        let runs_root = self.root.join("runs");
        runs::rotate(&shell, &runs_root, 1_700_000_000_000);

        let mut archived: Vec<PathBuf> = std::fs::read_dir(&runs_root)
            .expect("rotation makes the runs directory")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        assert_eq!(
            archived.len(),
            1,
            "rotation must archive exactly one run for the harvest to be readable: {archived:?}",
        );
        archived.pop().expect("the archived run")
    }

    /// Type `body` into a **real pty** the way the hub types every message, and
    /// return what the process on the far end read back, plus how long the write
    /// itself took. Checkpoint 9's evidence; [`Self::echo_of`] is the mechanics.
    pub fn echo_of_a_paste(&self, body: &str) -> (String, Duration) {
        self.echo_of(|registry, pane| registry.write_paste(pane, body))
    }

    /// Type `command` into a **real pty** the way the hub types every slash
    /// command, and return what the process on the far end read back.
    ///
    /// **The sibling checkpoint 10 was missing** (C35). That checkpoint used to
    /// assert against [`fleetor_core::Command::keystrokes`], which is
    /// harness-free: it is the *canonical* spelling, so the suite asserted what
    /// the fleet decided rather than what the harness types, and it passed only
    /// because Claude Code's table happens to be the identity map. A harness
    /// whose table was not the identity would be typed correctly and asserted
    /// wrongly. Driving [`PaneRegistry::write_command`] over a real pty asserts
    /// the production translation instead — the same call `deliver` makes, fed
    /// the same `keystrokes()` the hub hands it, with the spelling applied where
    /// production applies it.
    ///
    /// Everything else is [`Self::echo_of_a_paste`]'s: the same placement, the
    /// same stand-in pane program, the same zero tokens. The elapsed time is
    /// dropped because the submit gap is checkpoint 9's assertion and asserting
    /// it twice would make one checkpoint's failure look like two.
    pub fn echo_of_a_command(&self, command: &str) -> String {
        self.echo_of(|registry, pane| registry.write_command(pane, command)).0
    }

    /// One stand-in pane, one write into it, and what the far end read back.
    ///
    /// **This is the one thing on `Pass` that is not a placement**, because
    /// checkpoints 9 and 10 are not properties of a command — they are properties
    /// of the bytes that are later written into one. It still starts at
    /// [`placement::place`]: the pane is placed exactly as this pass's worker is,
    /// against the same layout, with the one documented difference that the
    /// machine carries a stand-in pane program. That override is checkpoint 1's
    /// own escape hatch — it is a fact about the machine rather than about the
    /// harness, which is why it lives on [`Host`] — and it is what buys a real
    /// process on the far end of a real pty for no tokens. Measuring against the
    /// *vendor's* own binary is C13's tier, not this one; for codex that is
    /// `tests/codex_typing.rs`.
    ///
    /// The stand-in is a plain shell, so it echoes the paste markers back as
    /// ordinary characters and only ever prints a line it was given as a
    /// **submitted** one — which is what makes both halves of a profile visible
    /// from outside.
    fn echo_of(
        &self,
        write: impl FnOnce(&PaneRegistry, PaneId) -> Result<(), String>,
    ) -> (String, Duration) {
        let seen: Arc<Mutex<String>> = Arc::default();
        let sink = seen.clone();
        let emit: Emit = Arc::new(move |_channel: &str, payload: String| {
            let bytes = STANDARD.decode(&payload).unwrap_or_default();
            if let Ok(mut text) = sink.lock() {
                text.push_str(&String::from_utf8_lossy(&bytes));
            }
        });

        // `inherited_path` is the one field here that must be the machine's truth
        // rather than a scratch value: the stand-in's `#!/usr/bin/env bash` has to
        // find a real `bash`. It is *read* to describe the machine and handed in as
        // a value — nothing here sets an environment variable, and the placement
        // still computes the pane's PATH itself. `tests/panes.rs` makes the same
        // exception, for the same sentence's worth of reason.
        let host = Host {
            fleet_bin: Some(self.root.join("fleet")),
            operator_logins: vec![a_login(self.spec)],
            pane_program: Some(stand_in_pane_program().display().to_string()),
            inherited_path: std::env::var("PATH").unwrap_or_default(),
            ..Host::bare()
        };
        let placed = placement::place(
            PaneSpec::worker(WORKER_SLOT, self.harness).with_model(WORKER_MODEL),
            &self.layout,
            &host,
            &self.target,
            &self.context,
        )
        .expect("placing a worker against a machine whose pane program is the stand-in");

        let pane = PaneId::Worker(WORKER_SLOT);
        let registry = PaneRegistry::new(emit, self.root.join("pane-pids.json"));
        registry
            .spawn(pane, placed.command, placed.harness, 24, 80)
            .expect("a real pty for the stand-in");
        wait_until(&seen, "ready", 0);

        // **Everything already on the far end is the *previous* conversation, and a
        // harness that has to be woken has one.** `BringUp::AfterWaking` presses a
        // key into the pane before it is announced (#42, C26), and the stand-in —
        // which submits on any newline — answers that press with an `echo: ` of its
        // own. Waiting for the marker from position zero would therefore return on
        // the *wake's* reply, before the write under test had produced anything,
        // and every assertion below would be made against a transcript that did not
        // contain it yet. The floor is taken here, so what is waited for is a reply
        // this write caused. Claude Code's `AtOnce` panes start at zero and are
        // unaffected — which is exactly the shape of thing registering a second
        // harness exists to surface.
        let from = seen.lock().map(|t| t.len()).unwrap_or(0);

        let started = Instant::now();
        let written = write(&registry, pane);
        let elapsed = started.elapsed();
        written.expect("a live pane accepts a write");

        // Waited for on the stand-in's *own* marker, never on the body: a tty echoes
        // what was written to it long before the process on the far end has read a
        // line, so waiting for the body would return while only the echo had
        // arrived. Whatever arrives, arrives — a profile that never submits produces
        // no reply at all, and that has to fail as the checkpoint's own assertion
        // with the collected text in hand rather than as a timeout in here.
        wait_until(&seen, "echo: ", from);
        let text = seen.lock().map(|t| t[from.min(t.len())..].to_string()).unwrap_or_default();
        registry.kill_all();
        (text, elapsed)
    }
}

/// How long a stand-in pane gets to start and echo on a loaded machine — long
/// enough not to flake, short enough that a real failure does not look like a
/// hang. `tests/panes.rs`'s number, for its reason.
const PATIENCE: Duration = Duration::from_secs(10);

/// A pane that is not the harness's own binary: a real process on the far end of
/// a real pty, spending nothing. The same stand-in `tests/panes.rs` drives.
fn stand_in_pane_program() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fake-pane/fake-pane.sh")
}

/// Poll until `needle` shows up **after byte `from`**, or give up quietly and let
/// the caller assert.
///
/// The offset is what makes this usable twice against one pane: a harness whose
/// bring-up types into the pane before it is announced has already produced
/// output, and "has the far end replied" has to mean "since the moment I asked".
fn wait_until(seen: &Arc<Mutex<String>>, needle: &str, from: usize) {
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        if seen
            .lock()
            .is_ok_and(|text| text.len() > from && text[from.min(text.len())..].contains(needle))
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

// --- reading what a placement produced ------------------------------------------

/// What `place` put in a command's environment.
pub fn env_on(placed: &Placed, key: &str) -> Option<String> {
    placed.command.get_env(key).map(|v| v.to_string_lossy().to_string())
}

/// A command's whole argv, program first.
pub fn argv_of(placed: &Placed) -> Vec<String> {
    placed.command.get_argv().iter().map(|a| a.to_string_lossy().into_owned()).collect()
}

/// The argument immediately following `flag`, or `None` when the flag is not
/// there. **Found by the flag rather than by position**, so a change to argument
/// order fails loudly rather than quietly asserting on the wrong thing.
pub fn arg_after(placed: &Placed, flag: &str) -> Option<String> {
    let argv = argv_of(placed);
    argv.iter().position(|a| a == flag).and_then(|i| argv.get(i + 1).cloned())
}

/// Every `--root` the installed guardrail hook was given, in order.
///
/// The hook's own spelling, not any harness's: the script, its arguments and the
/// journal are the fleet's and identical for every harness (checkpoint 7's doc
/// says so). What varies — the settings file, the event, the matcher — comes off
/// the spec instead.
pub fn roots_in(settings_text: &str) -> Vec<String> {
    let mut roots = Vec::new();
    let mut rest = settings_text;
    while let Some(at) = rest.find("--root '") {
        rest = &rest[at + "--root '".len()..];
        match rest.find('\'') {
            Some(end) => {
                roots.push(rest[..end].to_string());
                rest = &rest[end..];
            }
            None => break,
        }
    }
    roots
}

/// **The one reader of the three checkpoint key lists** — [`Posture::sandbox_keys`],
/// [`Credentials::provider_keys`] and [`Outbound::reachability_keys`] — asking
/// whether a pane's configuration directory actually states `key = value`.
/// Returns the file that states it.
///
/// **Reshaped in #33, and this is what it was shaped around** (C36, C41). The
/// three lists are *dotted paths* — each row is exactly what would have been typed
/// after `-c` — and the assertion that read them searched the config dir for the
/// **whole dotted key** as a literal substring. That is only ever true of a
/// document that renders a path as one flat string, which the sole registered
/// harness's did, because its own three lists were empty and nothing had rendered
/// a path at all. A seeder writes a nested path as *structure*: codex's
/// `model_providers.fleetor.base_url` arrives as the table header
/// `[model_providers.fleetor]` and the leaf `base_url = "…"`, and the whole dotted
/// key is nowhere in the file.
///
/// **Matching the last segment alone would have been the loosening**, and it is
/// what this deliberately is not: a harness that wrote `base_url` at top level,
/// under the wrong table, or in a different file entirely would pass that. What is
/// required instead is all three of —
///
///  1. **every segment of the path present**, so the tables the leaf hangs under
///     were really created;
///  2. **the leaf and the value on one line**, so the key holds *this* value
///     rather than the value appearing somewhere else in the document; and
///  3. **both in the same file**, which the old assertion did not require either —
///     it called `files_containing` twice and never compared the answers.
///
/// So the reshape is strictly stronger than what it replaced, and it still fails
/// against a stub: a harness that writes nothing states nothing.
pub fn config_states(dir: &Path, key: &str, value: &str) -> Option<PathBuf> {
    let segments: Vec<&str> = key.split('.').collect();
    let leaf = *segments.last().unwrap_or(&key);

    let mut stack = vec![dir.to_path_buf()];
    let mut found: Vec<PathBuf> = Vec::new();
    while let Some(next) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            if !segments.iter().all(|segment| text.contains(segment)) {
                continue;
            }
            if text.lines().any(|line| line.contains(leaf) && line.contains(value)) {
                found.push(path);
            }
        }
    }
    found.sort();
    found.into_iter().next()
}

/// Every file under `dir` whose text contains `needle`, as paths relative to it.
/// A repository's own `.git` is skipped: it is git's bookkeeping, not something a
/// harness wrote into the operator's working tree.
pub fn files_containing(dir: &Path, needle: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.file_name().is_some_and(|n| n == ".git") {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            // **Bytes rather than text** (#39). Every needle this suite searches
            // for is UTF-8, but not every file that legitimately holds one is: a
            // harness whose transcript is a SQLite database stores its `TEXT`
            // columns unencoded inside a file that is not valid UTF-8 anywhere
            // else, so `read_to_string` used to answer "this archive does not
            // contain the transcript" for the one transport that needed asserting.
            if std::fs::read(&path)
                .is_ok_and(|bytes| bytes.windows(needle.len()).any(|w| w == needle.as_bytes()))
            {
                found.push(path.strip_prefix(dir).unwrap_or(&path).to_path_buf());
            }
        }
    }
    found.sort();
    found
}

/// Whether `dir` holds anything at all.
pub fn is_non_empty_dir(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some())
}

/// The pane a seat name belongs to, for the layout lookups a checkpoint may want.
pub fn pane_of(seat: &str) -> PaneId {
    match seat {
        "orch" => PaneId::Orch,
        _ => PaneId::Worker(WORKER_SLOT),
    }
}

// --- the fixture ---------------------------------------------------------------

/// A stand-in operator login for one harness, so a worker places.
fn a_login(spec: &'static HarnessSpec) -> (&'static str, placement::OperatorLogin) {
    (spec.name, placement::OperatorLogin::new())
}

/// The briefs and launch values every pass hands in.
///
/// Each one is a scratch value nothing would produce by accident, which is what
/// turns "the command carries a model" into "the command carries *the model the
/// caller named*". The extra write roots are cleared explicitly: an operator's
/// `[fence] allow` is a legitimate widening (WP-17) and the containment claims
/// below are about what placement does on its own.
fn conformance_context() -> PaneContext {
    let mut context = PaneContext::baked();
    context.orch_template = format!("{ORCH_BRIEF_MARK}\n{}", context.orch_template);
    context.worker_template = format!("{WORKER_BRIEF_MARK}\n{}", context.worker_template);
    context.launch.worker_permission_mode = WORKER_POSTURE.to_string();
    context.launch.fence_allow = Vec::new();
    context
}

/// Make `dir` a real repository with one commit — what `git worktree add` needs
/// before it will succeed. Identity and signing are pinned per-command so the
/// result does not depend on the machine's own git configuration.
fn init_repo(dir: &Path) {
    std::fs::create_dir_all(dir).expect("scratch repository");
    std::fs::write(dir.join("README.md"), "scratch\n").expect("scratch repository file");
    run_git(dir, &["init", "-q", "-b", "main"]);
    run_git(dir, &["add", "-A"]);
    run_git(dir, &["commit", "-q", "-m", "first"]);
}

fn run_git(dir: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=conformance@fleetor.test"])
        .args(["-c", "user.name=Conformance"])
        .args(["-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git must be on PATH for the conformance suite");
    assert!(
        output.status.success(),
        "git {args:?} in {} failed: {}",
        dir.display(),
        String::from_utf8_lossy(&output.stderr),
    );
}

/// **This harness's trust file, as a value that can be searched** — whatever
/// document format it is in.
///
/// **Reshaped in #33, and this is the shape it was in.** It was
/// `serde_json::from_str`, which is not a checkpoint answer: `trust_file` names a
/// *file*, and which document format that file is in is the vendor's — Claude
/// Code's is JSON and codex's is the same `config.toml` the rest of its seed goes
/// into. A checkpoint that could only read one of them was asserting one vendor's
/// format under a general name, and would have failed a correct harness on its
/// first line.
///
/// Both are parsed into the same `serde_json::Value`, so everything below —
/// [`record_under`], [`is_affirmative`], [`trusted_directories`] — stays one
/// implementation rather than one per format. That is the point: what a checkpoint
/// asserts is *what the record says*, and the encoding it says it in is not a
/// property of the seam.
pub fn document(text: &str) -> Result<serde_json::Value, String> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text) {
        return Ok(value);
    }
    let doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| format!("neither JSON nor TOML: {e}"))?;
    Ok(as_value(doc.as_item()))
}

/// One TOML item as the same `serde_json::Value` a JSON document would parse to.
///
/// Written out rather than reached for through a serde bridge because the mapping
/// is three lines and the alternative is a feature flag on a production
/// dependency, turned on for a test. Only the shapes a trust record can be in
/// matter: tables become objects, arrays become arrays, and a scalar becomes
/// whatever [`is_affirmative`] can judge.
pub fn as_value(item: &toml_edit::Item) -> serde_json::Value {
    use toml_edit::{Item, Value as Toml};
    match item {
        Item::None => serde_json::Value::Null,
        Item::Value(Toml::String(s)) => serde_json::Value::String(s.value().clone()),
        Item::Value(Toml::Integer(i)) => serde_json::Value::from(*i.value()),
        Item::Value(Toml::Float(f)) => serde_json::Value::from(*f.value()),
        Item::Value(Toml::Boolean(b)) => serde_json::Value::Bool(*b.value()),
        Item::Value(Toml::Datetime(d)) => serde_json::Value::String(d.value().to_string()),
        Item::Value(Toml::Array(array)) => serde_json::Value::Array(
            array.iter().map(|v| as_value(&Item::Value(v.clone()))).collect(),
        ),
        Item::Value(Toml::InlineTable(table)) => serde_json::Value::Object(
            table.iter().map(|(k, v)| (k.to_string(), as_value(&Item::Value(v.clone())))).collect(),
        ),
        Item::Table(table) => serde_json::Value::Object(
            table.iter().map(|(k, v)| (k.to_string(), as_value(v))).collect(),
        ),
        Item::ArrayOfTables(tables) => serde_json::Value::Array(
            tables.iter().map(|t| as_value(&Item::Table(t.clone()))).collect(),
        ),
    }
}

/// The object this document records under `key`, wherever it keeps it.
///
/// **Searched rather than navigated**, for the reason checkpoint 14's doc comment
/// gives: the container is not one of the fourteen answers.
pub fn record_under(value: &serde_json::Value, key: &str) -> Option<serde_json::Value> {
    match value {
        serde_json::Value::Object(map) => map
            .get(key)
            .cloned()
            .or_else(|| map.values().find_map(|nested| record_under(nested, key))),
        serde_json::Value::Array(items) => items.iter().find_map(|item| record_under(item, key)),
        _ => None,
    }
}
