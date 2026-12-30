//! Codex — checkpoints 2, 4 and 6, and the one reader the key lists share
//! (WP-25 phase 2, issues #26 and #27; C3, C6, C9, C16, C17, C31, C32, C36, C37).
//!
//! Codex is the second harness and the first that is *configured* rather than
//! flagged: almost everything Claude Code takes as an environment variable or an
//! argv flag, codex takes as a key in a TOML document inside the directory
//! `CODEX_HOME` points at. That single fact is why this module exists as its own
//! file rather than as four more lines in [`harness`](super::harness) — the
//! behaviour here is a document transform, not a table of strings.
//!
//! ## What this ticket owns, and what it deliberately leaves empty
//!
//! [`CODEX_SPEC`] answers all fourteen checkpoints because [`HarnessSpec`] has no
//! [`Default`] — the compiler is the checklist, and there is no way to write "the
//! four this ticket owns" and stop. So every field below is filled from a
//! measurement in `docs/notes/codex-spike-notes.md`, and **the four lists that
//! were left empty on purpose are now all four filled**:
//!
//! | field | checkpoint | filled by |
//! |---|---|---|
//! | [`Posture::sandbox_keys`] | 3 | #28 — the sandbox trio's first two rows |
//! //! | [`Credentials::scrubbed_env`] | 5 | #29 — the same ticket, the other half |
//! | [`Outbound::reachability_keys`] | 8 | #28 — the socket lever, the trio's third |
//!
//! None of the four needed **any new mechanism, only rows** — which is the shape
//! C36 predicted when it left the reader for the ticket that would first have
//! something to write. What those tickets added instead is a *seat*:
//! [`Seed::operators_own_seat`], because four of codex's 47 default-on features
//! reach past the fence and are turned off on every pane fleetor drives (C21), and
//! because a worker runs on the fleet's provider while the orchestrator keeps its
//! own (C9). The orchestrator inherits both, untouched, and that asymmetry is the
//! product rather than an omission.
//!
//! An empty list here would not have been a stub that passed quietly: the
//! conformance suite refuses an empty `scrubbed_env` and refuses a harness whose
//! spec answers nothing. **Codex is still not registered** — #33 is the single
//! moment it joins [`registered`](super::harness::registered) (C25).
//!
//! ## Checkpoint 5 is a removal (#29, C9, D-062)
//!
//! [`Credentials::scrubbed_env`], applied by `spawn::worker_command_with` and
//! returned on [`Placed::scrubbed`](super::Placed::scrubbed) so it is assertable
//! as data rather than as an absence (C27, C30). **Nothing under a fenced pane's
//! `pane-config/` holds the operator's credential**: `auth.json` is a link to theirs
//! ([`link_operator_login`], D-226), and provider bearer tokens are struck by
//! [`strike_provider_credentials`].
//!
//! ## The seat decides whose login travels (#44, C9, C43)
//!
//! The paragraph above is a **worker's** answer, and for one turn it was every
//! seat's. It should not have been: a codex login lives *inside the directory this
//! module replaces* (C6 — `CODEX_HOME` alone determines configuration and login),
//! so a snapshot that strikes the credential on every seat hands the orchestrator
//! a pane with no login at all. Measured on `codex-cli 0.153.4`, that pane's
//! `codex doctor --json` reports `auth.credentials` as **`fail` — "no Codex
//! credentials were found"**, which contradicts D-030/D-052 and C9: the
//! orchestrator is the operator's own pane, on their own login, spending their own
//! credential.
//!
//! So the credential strike is **seat-conditional**, and it branches on
//! [`Seed::operators_own_seat`]:
//!
//! | | worker (`false`, the default) | orchestrator (`true`) |
//! |---|---|---|
//! | `auth.json` | linked to the operator's | linked to the operator's |
//! | `[model_providers.*]` credentials | struck | inherited |
//!
//! **The login is C6's one exception.** A pane's refresh writes through the
//! `auth.json` link into the operator's file, as their own terminal would (D-226);
//! nothing else in the pane's `CODEX_HOME` is ever written back, and seeding writes
//! nothing into `~/.codex`.
//!
//! ## Checkpoint 2 is a file in this directory, not a flag (#27, C3)
//!
//! The brief a codex pane runs on is the **same rendered text** a Claude Code pane
//! of the same seat runs on — one `orch.md`, one `worker.md`, every harness
//! (D-042) — and only the carrier varies. Codex's carrier is
//! `model_instructions_file`, a key naming a file, and it **replaces** the
//! vendor's built-in prompt rather than appending to it: measured off the wire,
//! `instructions` went from 17,730 characters of "You are Codex" to the sentinel
//! file's 50 (C3), and it stays that way across a `/clear` (C37).
//!
//! So the brief is written into the pane's own `CODEX_HOME` as [`BRIEF_FILE`],
//! beside the seed and in the same atomic pass, and **nothing is written into the
//! pane's checkout** — no `.git/info/exclude` line, no story about keeping
//! `git status` honest. Two other carriers were measured and are not reachable
//! from here by construction: `base_instructions` in a custom `model_catalog_json`
//! is *not honoured* (the built-in prompt is sent anyway; the field is a
//! descriptor), and an `AGENTS.md` in the pane's cwd arrives as a **`user`
//! message** — in-band, spending the pane's own context, and re-injected on every
//! clear.
//!
//! ## The key lists get their one reader here (C36)
//!
//! `sandbox_keys` and `reachability_keys` had no production reader through the
//! whole of phase 1, left that way deliberately (#18, #21) because they are the
//! same absent reader rather than two. That reader is
//! [`CodexCli::seed_config_dir`], and it reads both in one pass:
//! each `(key, value)` is a **dotted path** into the seeded `config.toml`, and the
//! value is parsed as TOML with a bare string as the fallback.
//!
//! That rule is not invented here. It is codex's own, quoted verbatim from
//! `codex --help`:
//!
//! > Use a dotted path (`foo.bar.baz`) to override nested values. The `value`
//! > portion is parsed as TOML. If it fails to parse as TOML, the raw string is
//! > used as a literal.
//!
//! So `("sandbox_mode", "workspace-write")` becomes `sandbox_mode =
//! "workspace-write"` and `("sandbox_workspace_write.network_access", "true")`
//! becomes a `[sandbox_workspace_write]` table holding `network_access = true` —
//! the boolean, not the word. A ticket writing a key list here writes exactly what
//! it would have typed after `-c`, which is the form every one of those keys was
//! measured through.
//!
//! ## Checkpoint 14 is two keys, and the second one is computed (#30, C34)
//!
//! A codex pane with no trust record parks on a modal first-run dialog that
//! nothing on this side of the pty can answer, while every `fleet send` into it
//! comes back `accepted` — the sharpest failure in this arc. So the seeder writes
//! the record, and C34 measured what "the record" has to be: codex resolves trust
//! by a **two-candidate exact lookup** — the canonicalized cwd, *or* the git root
//! that cwd resolves to — with **no ancestor walk**. C16's inference that a parent
//! key trusts what is under it is falsified.
//!
//! For a **linked worktree**, which is what every fleetor worker gets, the
//! resolved root is the **main repository**, and that is the whole trap:
//! `--show-toplevel` inside a worktree returns the worktree, and a key for the
//! worktree trusts the worktree root and *not one directory below it*. So
//! [`trust_candidates`] writes both keys, and the main-repository path arrives on
//! [`Seed::main_repository`] from
//! [`main_repository`](crate::placement::main_repository), which reads
//! `--git-common-dir`.
//!
//! The row is written with [`set_owned`], not [`set_path`], which is the other
//! half of the ticket: an operator's explicit `trust_level = "untrusted"` for the
//! target loses, and C21 says a loss that loud gets a line in the feed
//! ([`TRUST_WHY`]). `tests/codex_trust_gate.rs` is the behavioural half — a real
//! pane, in a subdirectory of a real worktree, under both binaries.
//!
//! ## The snapshot, and why it is a copy (C6)
//!
//! Each codex pane's `CODEX_HOME` is a **bootstrap snapshot** of the operator's
//! own `~/.codex`, never written back. Not a symlink: codex writes to its own
//! `config.toml` — `/model` alone is enough — so a symlink is four workers
//! mutating the operator's preferences mid-run, which is what M9 refused. Not an
//! empty directory either: that silently drops the operator's MCP servers, skills
//! and model catalog, and with them the provider C2 says is inherited.
//!
//! The measurement that made this checkpoint 6 rather than "private HOME seeding"
//! is that `CODEX_HOME` carries **configuration and login together**: a fabricated
//! `HOME` with the real `CODEX_HOME` stayed logged in, and an empty `CODEX_HOME`
//! reported not-logged-in regardless of `HOME`. The Fence's private `HOME` is
//! still given to a codex worker and is still real — `~/.ssh`, shell profiles, the
//! `.gitconfig` a first commit needs — it is simply not this harness's credential
//! mechanism.
//!
//! ## The measured trap this module exists to defuse
//!
//! **A `~` inside a copied configuration value resolves against the pane's private
//! `HOME`, not the operator's.** The operator's own config carries
//! `model_catalog_json = "~/.codex/models.json"`, and a pane seeded with that
//! verbatim dies at spawn with `Error loading configuration: No such file or
//! directory (os error 2)`. [`refuse_home_relative`] is the mechanism: the seed
//! is refused rather than installed if any string value in it still begins with a
//! tilde, so the property is enforced where it is produced and not only where it
//! is asserted.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fleetor_core::event::NoticeLevel;
use toml_edit::{DocumentMut, Item, Table, Value};

pub use super::harness::Installation;
use super::harness::{
    offered_models, output_within, touched_since, AccountShape, BriefCarrier, CommandChannel,
    ConfigAndCredentialIsolation, ConfigDir, Credentials, GaugeSource, GuardrailInstall, Harness,
    HarnessReadiness, HarnessSpec, LoginInstruction, LoginState, MachineFacts, ModelChoice, Needle,
    OperatorLogin, OrphanNames, Outbound, Posture, PostureExpectation, Program,
    ProjectIdentityAndTrust, ProviderKey, ResolvedPosture, Seat, Seed, SessionSpend, SpendGap,
    SpendLedger, TokenCount, Tokens, Transcript, Transport, TypingProfile, WorktreeGit, ASK_LIMIT,
};

// --- the vendor's own shape ----------------------------------------------------

/// The operator's installation, relative to their `HOME`.
///
/// **Here rather than on [`HarnessSpec`], deliberately.** Where a vendor keeps the
/// operator's own copy is the same kind of fact as what document format it writes:
/// the vendor's, needed only by the one method that reads it, and general by
/// accident if it were a spec field a harness with no operator installation would
/// have to answer with `None` (C31, C32).
pub const OPERATOR_DIR: &str = ".codex";

/// What a snapshot carries in, by name.
///
/// **An allowlist, not a denylist**, because the failure modes are asymmetric: a
/// name missing from an allowlist costs a preference, and a name missing from a
/// denylist copies the operator's credential into four fenced panes. Each entry
/// below is one of the things the ticket's acceptance criteria name, and
/// `config.toml` is absent because it is not copied — it is transformed, by
/// [`seeded_document`].
///
/// What is **not** here, and why, measured against a real installation:
///
///  - `auth.json` — the operator's credential, linked rather than copied by
///    [`link_operator_login`] (D-226).
///  - `packages/` (**275 MB**) — the vendor's own downloaded release binaries.
///    Four panes' worth is a gigabyte of the same bytes, and `codex` is on the
///    pane's `PATH` already.
///  - `.tmp/plugins/` (**88 MB**) — the plugin *marketplace cache*, which is what
///    `codex plugin marketplace list` reports as its root. The plugin
///    *configuration* travels in `config.toml` with everything else; the cache is
///    a cache, under a `.tmp` the vendor named itself, and re-fetchable. This is
///    the one acceptance criterion that did not survive contact with the
///    installation — see `decisions.md`.
///  - `*.sqlite*` — `thread_history_1`, `state_5`, `logs_2`, `memories_1`,
///    `goals_1`, `queue_1`. These are per-pane state, and copying them is the
///    opposite of what C6 wants: the whole secondary reason for a private
///    `CODEX_HOME` is that a pane's thread history is its own, which makes
///    checkpoint 13's harvest a per-directory read with pane attribution for
///    free. They are also WAL-mode, so a file copy of one is a torn copy.
///  - `installation_id`, `version.json`, `.sandbox_migration`,
///    `shell_snapshots/`, `thread-writer-locks/`, `tmp/` — machine and run state,
///    not preferences.
///  - `memories/` — knowledge rather than preference, and Tier 1.8 says shared
///    knowledge merges only after review. Left out until a ticket asks for it.
const SNAPSHOT_ENTRIES: &[&str] = &[
    // Checkpoint 4's "the model catalog": the file `model_catalog_json` names.
    MODEL_CATALOG,
    // The operator's skills.
    "skills",
    // Custom prompts, when the operator has any.
    "prompts",
];

/// The operator's codex login, inside `~/.codex`. A pane's `auth.json` is a link
/// to it and never a copy (D-225, D-226).
const OPERATOR_CREDENTIAL_FILE: &str = "auth.json";

/// Point a pane's `auth.json` at the operator's own. Codex resolves the link when
/// it saves (`resolve_auth_file`, 0.167.0), so a refresh in any pane lands in the
/// operator's file and reaches every other holder: the one write-back C6's
/// "never written back" gives up (D-226).
fn link_operator_login(dir: &Path, operator_home: Option<&Path>) -> Result<(), String> {
    let home = operator_home.ok_or("no operator HOME to find ~/.codex/auth.json in")?;
    let target = home.join(OPERATOR_DIR).join(OPERATOR_CREDENTIAL_FILE);
    let link = dir.join(OPERATOR_CREDENTIAL_FILE);
    if std::fs::read_link(&link).is_ok_and(|t| t == target) {
        return Ok(());
    }
    remove_login(dir)?;
    std::os::unix::fs::symlink(&target, &link).map_err(|e| format!("link {}: {e}", link.display()))
}

/// Refuse a pane config dir that is, or resolves to, the operator's own
/// `~/.codex`: a pane that redirected it must not get the operator's files
/// overwritten by the snapshot or their login deleted.
fn refuse_operators_dir(dir: &Path, operator_home: Option<&Path>) -> Result<(), String> {
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    let redirected = std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink())
        || operator_home
            .is_some_and(|home| real(dir).is_some() && real(dir) == real(&home.join(OPERATOR_DIR)));
    if redirected {
        return Err(format!(
            "{} is not fleetor's own config dir; refusing to touch it",
            dir.display()
        ));
    }
    Ok(())
}

/// Remove a pane's `auth.json`, whether a link or a copy an older run planted.
fn remove_login(dir: &Path) -> Result<(), String> {
    let path = dir.join(OPERATOR_CREDENTIAL_FILE);
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("remove {}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Per-provider keys that carry, or reach, the operator's own credential — struck
/// from every `[model_providers.*]` table on a **fenced** seat's way in (C9, C43).
///
/// `experimental_bearer_token` is the operator's key in plaintext; the real
/// installation has one. `env_key` is subtler and is here for L2's reason: it
/// names an environment variable the vendor will read the key out of, so a value
/// that survives points a fenced pane straight at whatever the operator exported
/// in their shell profile. Naming a variable is not a secret, and following it is.
/// **Not struck on the operator's own seat** (#44, C43). The orchestrator keeps
/// the provider it inherited (C2 as C9 amended it), and a provider entry with its
/// credential removed is an inherited provider that cannot authenticate — which is
/// the third auth shape C14 requires, since the operator's own installation is a
/// third-party endpoint with its own bearer token. That seat is also the one seat
/// `scrubbed_env` is not applied to (`spawn::worker_command_with` is the only
/// caller of `scrub`), so an inherited `env_key` still finds the variable the
/// operator's own shell exported — which is what makes keeping the name correct
/// there and dangerous on a fenced pane.
const PROVIDER_CREDENTIAL_KEYS: &[&str] = &["experimental_bearer_token", "env_key"];

/// **The four default-on features fleetor turns off on every seat but the
/// operator's own** (#28, C21) — five rows, because `browser_use` carries a
/// companion.
///
/// `codex doctor --all` reports **47 feature flags enabled by default**. Four of
/// them reach past the fence [`CODEX_SPEC`]'s sandbox trio actually enforces: the
/// seatbelt bounds the filesystem and the network, and it does not bound a pane
/// driving a browser, a pane driving a desktop, or a pane fanning out into threads
/// the run manifest never sees.
///
/// **That last one is the sharpest.** WP-11's archive claims to be the evidence of
/// what a run did, and D-029/D-030 deleted headless supervision on purpose, so a
/// worker quietly re-growing it is a regression wearing a feature flag.
///
/// `browser_use_full_cdp_access` is the fifth row for four features: C21 names it
/// in the same breath as `browser_use` because it is separately on by default and
/// separately grants full remote-debugging access. Disabling the parent should be
/// enough; a row that is redundant narrows nothing further and costs a line,
/// where a missing one is a browser a fenced pane can still drive.
///
/// **Here rather than on [`HarnessSpec`]** for C31's reason and the same one
/// [`PROVIDER_CREDENTIAL_KEYS`] is: these are vendor feature names, read by the
/// one method that writes them, and a spec field for "keys set on every seat but
/// the operator's" would be a field every other harness answers with an empty
/// list. What *is* general — which seat this is — is on
/// [`Seed::operators_own_seat`], because only the caller knows it.
///
/// **The key spelling is the vendor's own**, quoted from `codex features --help`:
/// `--disable <FEATURE>` is documented as "Equivalent to `-c features.<name>=false`".
const WORKER_FEATURE_OVERRIDES: &[(&str, &str)] = &[
    // A worker spawning its own subagent threads — the run manifest never sees them.
    ("features.multi_agent", "false"),
    // A pane driving a browser, and the full remote-debugging access that comes with it.
    ("features.browser_use", "false"),
    ("features.browser_use_full_cdp_access", "false"),
    // A pane driving the desktop.
    ("features.computer_use", "false"),
    // And the same reach under the vendor's in-app name for it.
    ("features.in_app_local_automation", "false"),
    // On by default in 0.167.0 (D-448): more browser reach, the vendor's connected
    // apps, the second subagent generation, and a daemon that outlives the pane.
    ("features.in_app_browser", "false"),
    ("features.browser_use_external", "false"),
    ("features.browser_annotation_api", "false"),
    ("features.apps", "false"),
    ("features.multi_agent_v2", "false"),
    ("features.daemon_auto_start", "false"),
];

/// `request_user_input` opens a dialog that holds the turn, unseen by the fleet.
/// Plan mode alone offers it while this is false; pinned on every seat, orch
/// included, so an operator's config cannot reach default mode with it (D-333).
const DIALOG_FEATURE: &str = "features.default_mode_request_user_input";

/// codex's startup update prompt runs an installer on Enter, and a fleet message
/// ends in Enter; pinned on every seat (D-485).
const UPDATE_CHECK: &str = "check_for_update_on_startup";

/// Near its plan limit codex offers a cheaper model in a dialog, and a dialog refuses
/// every message to its pane; off on every seat (D-511).
const MODEL_NUDGE_OFF: [&str; 2] = ["notice", "hide_rate_limit_model_nudge"];

const MODEL_NUDGE_WHY: &str =
    "the offer of a cheaper model near the plan limit is a dialog, and a dialog cuts this pane \
     off from the fleet (D-511)";

const UPDATE_WHY: &str =
    "the update prompt runs an installer on Enter, and the fleet types into this pane (D-485)";

const DIALOG_WHY: &str =
    "a question dialog in a pane holds its turn where the fleet cannot see it; questions \
     to you go through `fleet send operator` (D-333)";

/// Codex runs a command as `zsh -lc` unless this is false, and a login shell on a
/// private `HOME` has no `.zprofile`, so `/etc/zprofile` reorders the pane's `PATH` (D-242).
const NO_LOGIN_SHELL: &str = "allow_login_shell";

const LOGIN_SHELL_WHY: &str =
    "a worker's commands keep the PATH the pane was given instead of the one a login \
     shell on its private HOME rebuilds (D-242)";

/// The file `CODEX_HOME` is read from — checkpoint 4's seed file, and checkpoint
/// 14's trust file, which for this harness are the same document.
const CONFIG_FILE: &str = "config.toml";

/// The model catalog inside a pane's own `CODEX_HOME` — the copy
/// `model_catalog_json` is rewritten to point at (C6), and checkpoint 11's
/// fallback denominator.
const MODEL_CATALOG: &str = "models.json";

/// Where the vendor records which rollout each thread is writing — checkpoint
/// 11's join, not checkpoint 13's transcript.
///
/// **Generation-numbered, exactly like `thread_history_1`** (C12): the `_5` is
/// codex's own compatibility signal, and a build that moves to `state_6` should
/// make this gauge read `unavailable` rather than silently find nothing in a
/// file whose shape it no longer knows. That is what naming it here buys — one
/// literal, one place, in the harness whose fact it is.
const STATE_DB: &str = "state_5.sqlite";

/// Checkpoint 2's file: the pane's brief, beside the seed, named by
/// [`BriefCarrier::config_key`] (#27, C3).
///
/// **Here rather than on the spec, for [`OPERATOR_DIR`]'s reason** (C31, C32).
/// The spec says *which key names the brief*, which is the vendor's contract and
/// the thing a conformance suite can assert; what fleetor calls the file it writes
/// into a directory it owns is not a checkpoint, and a `brief_file` field would be
/// a spec entry every harness that carries its brief in argv answers with a name
/// nothing reads.
///
/// **`fleetor-` prefixed on purpose.** `CODEX_HOME` is the vendor's directory —
/// `config.toml`, `models.json`, `prompts/`, its own sqlite stores — and a bare
/// `brief.md` there is a file whose author nobody can tell from the outside.
const BRIEF_FILE: &str = "fleetor-brief.md";

/// Checkpoint 14's affirmative answer, which for this harness is a **string**
/// rather than Claude Code's `true`.
///
/// It lives here rather than on the spec for C31's reason: `trust_keys` names
/// keys, and what counts as saying yes is the vendor's. The conformance suite's
/// `is_affirmative` already accepts either shape, which is what makes that
/// possible without a `seed_values` field nobody wants.
const TRUST_AFFIRMATIVE: &str = "trusted";

// --- the fourteen --------------------------------------------------------------

/// Codex — the second harness. **Not registered**; #33 does that (C25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CodexCli;

/// The status OSC codex emits once its session is configured, and not before. Input
/// written earlier is discarded (#108; `docs/notes/codex-ready-notes.md`).
pub const READY: &[u8] = b"\x1b]7501;state=idle";

/// Codex's fourteen answers, every one of them from a measurement in
/// `docs/notes/codex-spike-notes.md` against `codex-cli 0.153.4`.
pub const CODEX_SPEC: HarnessSpec = HarnessSpec {
    name: "codex",
    mark: "CX",

    // How an operator logs it in (#51). **One step, because the login is its own
    // subcommand** — the command this module's own notes already name as the thing
    // that changes `auth.json` (see this module's header and `login_state`).
    //
    // The credential is that file, inside the configuration directory `CODEX_HOME`
    // names, which is why a fenced pane holds none of the operator's and why a
    // token pasted into fleetor would land nowhere the vendor reads.
    login: LoginInstruction {
        command: "codex login",
        then: None,
        credential_home: "auth.json in its own configuration directory",
    },

    // 1 — program and base arguments. A native binary, no interpreter, no flags
    // every seat shares.
    program: Program { bin: "codex", base_args: &[] },

    // 2 — brief carrier (C3). `model_instructions_file` *replaces* the built-in
    // prompt: read off the wire, the request's `instructions` went from the
    // built-in 17,730 characters to the sentinel file's 50 and "You are Codex" was
    // absent from the whole body. It is a config key rather than an argv flag, so
    // nothing is written into the pane's checkout and there
    // is no `.git/info/exclude` line to keep `git status` honest. C37 measured
    // that it survives `/clear`. The key is written and the file it names is
    // installed by `install_brief`, out of `Seed::brief` (#27).
    brief: BriefCarrier {
        argv_flag: None,
        config_key: Some("model_instructions_file"),
        replaces_system_prompt: true,
        writes_into_worktree: false,
        worktree_file: None,
        worktree_header: "",
    },

    // 3 — model and posture. Codex takes its model as an argv flag rather than an
    // environment variable, and has no permission *flag* at all: its containment
    // is the seatbelt, which is configured. `sandbox_keys` is #28's.
    posture: Posture {
        model_env: None,
        model_flag: Some("--model"),
        // **Empty on purpose** (C78): codex publishes a real catalog and `catalog`
        // reads it, sorted by the vendor's own priority. A hand-written list
        // beside a live one is a second answer that goes stale.
        declared_models: &[],
        permission_flag: None,
        // **The sandbox trio, two of its three rows** (#28, C7). The third is
        // checkpoint 8's and lives on `outbound` because it is the socket lever
        // rather than the fence — but all three were measured together on
        // `0.153.4` and only make sense together: `workspace-write` without
        // `never` is a pane that parks on an approval prompt no human will answer,
        // and `never` without `workspace-write` is a pane auto-running under
        // whatever posture the operator's own config happened to carry.
        //
        // `never` rather than `on-request` for the reason the whole fence exists:
        // `on-request` lets the model decide when to ask a human, and **a worker
        // has no human**, so it parks looking perfectly healthy.
        //
        // **Both rows are fleetor's on every codex pane, and that is deliberate.**
        // `sandbox_mode` lives in the operator's own configuration, so an operator
        // who set it months ago for unrelated reasons would otherwise get a fleet
        // whose panes cannot write — or one that is not fenced at all. Every key
        // fleetor writes over an operator's answer gets an Activity feed line;
        // see `install`.
        sandbox_keys: &[("sandbox_mode", "workspace-write"), ("approval_policy", "never")],
        // **What those keys must be seen to become** (#37, C8). Measured on
        // `codex-cli 0.153.4` by running its own `doctor` with each value applied
        // and with each alternative applied, so every word below is discriminating
        // rather than merely present:
        //
        // | written | filesystem | network | approval |
        // |---|---|---|---|
        // | the trio above | `restricted` | `enabled` | `Never` |
        // | `sandbox_mode = "danger-full-access"` | **`unrestricted`** | `enabled` | `Never` |
        // | `network_access = false` | `restricted` | **`restricted`** | `Never` |
        // | `approval_policy = "on-request"` | `restricted` | `restricted` | **`OnRequest`** |
        //
        // The `network` row is the one this arc most needed: it is the setting eight
        // of nine verbs depend on, and `restricted` there is a fleet of workers that
        // spawn clean and cannot reach the socket — the arc's signature failure,
        // which until now nothing on screen would have said.
        verified_as: &[
            PostureExpectation {
                row: "filesystem",
                written_key: "sandbox_mode",
                resolved: "restricted",
            },
            PostureExpectation {
                row: "network",
                written_key: "sandbox_workspace_write.network_access",
                resolved: "enabled",
            },
            PostureExpectation {
                row: "approval",
                written_key: "approval_policy",
                resolved: "Never",
            },
        ],
        // `doctor` stamps `"schemaVersion": 1` on the report all three rows above
        // were read out of. It is a number in the document and a string here,
        // because the pin is an identity rather than an ordering: this arc does not
        // understand schema 2 better for its being larger.
        verified_against_schema: Some("1"),
        bounded_by_guardrail: false,
    },

    // 4 — config dir and its seeding. The two seed keys are this ticket's own and
    // they are both isolation: they pin the pane's state store and its logs inside
    // its own `CODEX_HOME`, so an operator who has pointed either somewhere shared
    // does not silently un-isolate four panes into one store. See
    // `isolation_keys`.
    config_dir: ConfigDir {
        env_var: "CODEX_HOME",
        seed_file: CONFIG_FILE,
        seed_keys: &["sqlite_home", "log_dir"],
        seed_merges: true,
    },

    // 5 — the scrub (#29, C9, D-062). **Removed from the inherited environment,
    // not merely left unset** — the reason `Placed::scrubbed` exists (C27, C30).
    // Both names are codex's own: `doctor` reports them under `auth env vars
    // present`, so an operator with either in a shell profile is an operator whose
    // personal credential would authenticate a fenced pane.
    credentials: Credentials { scrubbed_env: &["OPENAI_API_KEY", "CODEX_API_KEY"] },

    // 6 — config and credential isolation (C17). The measurement that renamed this
    // checkpoint: `CODEX_HOME` carries configuration *and* login, so there is no
    // separate credential variable and the credential does not follow `HOME`. The
    // private `HOME` is still given — the Fence wants it for `~/.ssh` and shell
    // profiles — it is simply not load-bearing for authentication.
    isolation: ConfigAndCredentialIsolation {
        config_env: "CODEX_HOME",
        credential_env: None,
        // **`false` here too, and for a different reason than Claude Code's**
        // (C73): codex's `auth.json` is found through `CODEX_HOME`, which fleetor
        // sets, so the operator's store is not behind a `HOME`-derived search list
        // the way a login keychain is. C6 measured it — a fabricated `HOME` with
        // the real `CODEX_HOME` stayed logged in.
        operator_store_follows_home: false,
        private_home: true,
        // Nothing: codex was not measured writing an installation into `HOME`
        // (D-082 measured Claude Code only).
        fenced_env: &[],
        seeds_from_operator: true,
    },

    // 7 — write-guardrail install (C4, and #31 measured it). Codex has a real
    // pre-edit event, so D-065 ports rather than needing M12's "the sandbox stands
    // in" argument. The settings file is the same `config.toml` as everything
    // else, which is exactly why C32 named the installer as the thing that becomes
    // a `Harness` method — see `CodexCli::install_guardrail`.
    //
    // **The event name is `PreToolUse`, not `pre_tool_use`.** C4 recorded the
    // snake_case set and that spelling is real, but it is the one codex uses in a
    // *hook trust key*; the `config.toml` table is keyed PascalCase, and a hook
    // registered under the snake_case name loads without error and never fires.
    // That is this arc's signature failure exactly, and it is why this row was
    // measured rather than carried over.
    guardrail: GuardrailInstall {
        settings_file: CONFIG_FILE,
        hook_event: "PreToolUse",
        // **Codex normalizes its tool names to Claude Code's in a hook payload,
        // and that is measured rather than assumed.** On the wire this build
        // advertises `exec_command`, `write_stdin`, `view_image` and the rest; a
        // captured `PreToolUse` stdin for a call the model side named
        // `exec_command` carried `"tool_name": "Bash"` with Claude Code's own
        // `{"command": "…"}` input shape. A list of codex's *wire* names would
        // therefore have matched nothing and refused nothing — installed,
        // well-formed and silent, which is this arc's signature failure and very
        // nearly what shipped here.
        //
        // **The normalization is partial, which is why both halves are here.**
        // Only `exec_command` is renamed, and it is renamed to `Bash`.
        // `apply_patch` arrives *verbatim* — `"tool_name": "apply_patch"`, with
        // the raw patch text under `command` — and is **not** mapped to `Edit` or
        // `Write`. So a list of Claude Code's five names alone would have let
        // every codex file edit through. Both spellings, measured, both carried.
        write_tools: &["Bash", "Write", "Edit", "MultiEdit", "NotebookEdit", "apply_patch"],
        read_tools: &[],
        hook_file: crate::guardrail::HOOK_FILE,
        settings_in_worktree: false,
        guards_the_operators_seat: false,
    },

    // 8 — outbound reachability (C5). Codex confines its pane in a real seatbelt —
    // `echo x > $HOME/probe` under it was refused with no file created — and a
    // unix-socket connect is refused by default. One key lifts it, and the narrow
    // alternatives (`network.unix_sockets`,
    // `network.dangerously_allow_all_unix_sockets`, `--enable network_proxy`) were
    // tried and do not: they configure the network-proxy layer, not the seatbelt.
    // `socket_reachable` is `true` because it is reachable *as fleetor configures
    // it*; the key that makes it so is #28's, alongside the rest of the trio.
    outbound: Outbound {
        sandboxed: true,
        socket_reachable: true,
        // **One key, and it is all-or-nothing** (#28, C5). `true` is the boolean
        // rather than the word, by codex's own `-c key=value` rule (C39) — the
        // dotted path becomes a `[sandbox_workspace_write]` table on the way in.
        //
        // This is the second key that is fleetor's rather than inherited, and it
        // is load-bearing for messaging rather than for comfort: an operator who
        // narrowed their sandbox's network access would get a fleet of panes that
        // cannot reach the fleet socket, which is a pane that looks alive and
        // cannot talk.
        //
        // **Orch's lever only, since D-232.** A worker's `fleet` permission profile
        // supersedes the trio, reaches the socket through `unix_sockets`, and has
        // this key removed (`install_permission_profile`). The profile's paths are
        // per pane, so like D-115's commit roots it is not a spec row, and the gate's
        // posture rows read back orch's trio. Measured on 0.167.0, `doctor` resolves
        // the profile to the same three words plus `denied-read rules`.
        reachability_keys: &[("sandbox_workspace_write.network_access", "true")],
    },

    // Bring-up (#42). A fresh pane opens on a splash that ends on a keypress and
    // discards what it is sent until then, so it is woken before it is announced.
    bring_up: super::harness::BringUp::AfterWaking { ready: READY },

    // 9 — typing profile (C22, C26; #32). A bracketed paste followed by CR into a
    // real pty submits the turn, and **one paste is one turn**: a three-line body
    // delivered into a woken pane reaches the model in a *single* request carrying
    // every line, which is what `bracketed_paste` is a field to buy — unbracketed,
    // the first newline submits and one message becomes three.
    //
    // **The gap is measured now and it is Claude Code's 30.** C22's 6 s/0.6 s
    // failure and 12 s/1.5 s success used fixed sleeps that conflated a startup
    // wait with the post-paste gap, so #24 withdrew any claim about which was
    // load-bearing (C37). #32 submits at **30 ms** — twenty times shorter than the
    // gap in C22's *failing* row — on a pane #42 woke, so the post-paste gap was
    // never the discriminator and there is no codex number to encode. It stays at
    // 30 because that is what was measured to work, not because it was inherited.
    //
    // **`submit_bytes` is load-bearing, and that is a control rather than an
    // assumption:** codex ships a `disable_paste_burst` key, so a TUI that
    // submitted on `paste_end` alone would read identically. The same paste framed
    // with no submit byte paints into the composer and never reaches the wire —
    // which is exactly the lie this seam refuses (Tier 1.5, D-034).
    //
    // **There is no startup wait here and there is no field for one** (C26). A
    // codex pane's readiness is `bring_up` above, on the spawn path, before the
    // pane is announced — a mechanism, not a number. `tests/codex_typing.rs` is
    // the evidence for this checkpoint; `tests/codex_bringup.rs` is that one's.
    typing: TypingProfile {
        bracketed_paste: true,
        paste_start: b"\x1b[200~",
        paste_end: b"\x1b[201~",
        submit_bytes: b"\r",
        submit_gap_ms: 30,
    },

    // 10 — command-channel spellings (C10). `codex` carries `/clear` and
    // `/compact` under the fleet's own names, so M7's open question closes with
    // identical rows. It also carries `/model` and `/review`, and neither gets a
    // row: checkpoint 10 refuses a spelling for a word the fleet does not allow,
    // because a row nothing will ever type is a promise nobody checks. Widening
    // `ALLOWED_COMMANDS` is Tier 2 and comes first.
    commands: CommandChannel { spellings: &[("/clear", "/clear"), ("/compact", "/compact")] },

    // 11 — gauge source and window. Codex publishes `context_window` per model in
    // its own catalog, which is strictly better than the fleet asserting one, so
    // there is no window to export and no variable to export it through (D-054).
    //
    // **C12's open question is closed and the answer was "not where we looked"**
    // (#38, C61). Per-turn usage is not in the thread store checkpoint 13 names —
    // no column, no `item_json` field, no migration in this build that would add
    // one — but it *is* on disk twice in the same `CODEX_HOME`, written by the
    // vendor. So `reads_transcript` stays `true`: there is a reader, and it is
    // [`Harness::read_usage`] below rather than the transcript sampler. Both
    // window fields stay `None` because the numbers this harness divides by are
    // its own — the `model_context_window` it reports per turn, and its catalog
    // behind that — and neither is a constant the fleet could export to a pane.
    gauge: GaugeSource { reads_transcript: true, window_tokens: None },

    // 12 — orphan-sweep names (C11). A native binary, so one word — no interpreter
    // to match around.
    orphans: OrphanNames { comm_suffixes: &["codex"] },

    // 13 — transcript location and format (C12). `thread_history_1.sqlite` inside
    // the pane's own `CODEX_HOME`, with `thread_items` and `thread_turns` tables
    // under an `_sqlx_migrations`-managed schema. The generation number in the
    // filename is codex's own compatibility signal and is what the manifest
    // records. **`transport` is `SqliteBackup` and that is the load-bearing
    // field** (#39): it is WAL-mode, so archiving it is `VACUUM INTO` and never
    // `cp` and never a rename — `run-rotation-notes.md` measured the torn-copy
    // failure for the fleet's own store and the same physics applies here. The
    // field was `file_move_is_safe: false` until #39 gave the harvest the
    // mechanism; a negative said what the archive must not do and left it to
    // guess what it should.
    //
    // **`subdir` is the empty string, and that is an answer rather than a gap**:
    // the store sits in `CODEX_HOME` itself, so there is no per-project directory
    // to name — which is also why C54's naming gap costs this harness nothing.
    transcript: Transcript {
        subdir: "",
        file_ext: "sqlite",
        format: "codex-thread-history-1-sqlite",
        transport: Transport::SqliteBackup,
        depth: 1,
    },

    // 14 — project identity and trust seeding (C16, C17). The key canonicalizes
    // exactly as Claude Code's does and for the same macOS reason. **`trust_file`
    // is the same document as the seed file**, so one read-modify-write covers
    // both checkpoints.
    //
    // `exact_path_match` is `true`, and **that is now measured rather than
    // assumed** (#25, C34). The open question was C16's: the operator's own config
    // carries `[projects."/Users/…/harness"]`, a *parent* of the repository, which
    // suggested codex might resolve trust by repository root. It does not. There
    // is no ancestor walk at all — a key for a plain parent trusts nothing below
    // it, with or without git — so an exact match is exactly what this is.
    //
    // What the spike changed is not this field but the **number of keys**: codex
    // matches a directory against *two* exact candidates, the canonicalized cwd
    // and the git root it resolves to, so the seeder writes both. That is
    // `trust_candidates`, and it is a fact about the pane rather than about the
    // harness, which is why it is a computation there and not a field here.
    project_identity: ProjectIdentityAndTrust {
        canonicalize: true,
        exact_path_match: true,
        first_run_gate: true,
        trust_file: CONFIG_FILE,
        trust_keys: &["trust_level"],
    },

    // 15 — reopening a recorded session (WP-27, R6). `codex resume <uuid>` takes
    // the thread id directly and appends to that same thread. Measured in
    // `docs/notes/reopen-spike-notes.md` §1 and §4.
    resume: super::harness::Resume::Supported,
};

impl CodexCli {
    /// Codex's thread store inside a seat directory: the generation-numbered
    /// `thread_history_<n>.sqlite` (C12), told apart from the five other `.sqlite`
    /// files codex keeps beside it (`state_`, `logs_`, `memories_`, `queue_`,
    /// `goals_`) **by name rather than extension** — picking "any `.sqlite`" would
    /// read `goals_1.sqlite`, find no `thread_items`, and report a session that is
    /// really there as absent.
    fn thread_store(dir: &std::path::Path) -> Option<std::path::PathBuf> {
        std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("thread_history_") && n.ends_with(".sqlite"))
        })
    }
}

/// Codex's literals: every distinctive string its spec owns. `program.bin`,
/// `transcript.file_ext` and the command spellings are left to conformance (ordinary
/// words); `PreToolUse` and the paste bytes are Claude Code's needles too.
const NEEDLES: &[Needle] = &[
    ("login.command", "codex login", |s| vec![s.login.command]),
    ("cp 2 — brief.config_key", "model_instructions_file", |s| {
        s.brief.config_key.into_iter().collect()
    }),
    ("cp 3 — posture.model_flag", "--model", |s| s.posture.model_flag.into_iter().collect()),
    ("cp 3 — posture.sandbox_keys", "sandbox_mode", |s| {
        s.posture.sandbox_keys.iter().map(|(k, _)| *k).collect()
    }),
    ("cp 3 — posture.sandbox_keys", "approval_policy", |s| {
        s.posture.sandbox_keys.iter().map(|(k, _)| *k).collect()
    }),
    ("cp 4 — config_dir.env_var", "CODEX_HOME", |s| vec![s.config_dir.env_var]),
    ("cp 4 — config_dir.seed_keys", "sqlite_home", |s| s.config_dir.seed_keys.to_vec()),
    ("cp 5 — credentials.scrubbed_env", "OPENAI_API_KEY", |s| {
        s.credentials.scrubbed_env.to_vec()
    }),
    ("cp 5 — credentials.scrubbed_env", "CODEX_API_KEY", |s| s.credentials.scrubbed_env.to_vec()),
    ("cp 7 — guardrail.write_tools", "apply_patch", |s| s.guardrail.write_tools.to_vec()),
    ("cp 8 — outbound.reachability_keys", "sandbox_workspace_write.network_access", |s| {
        s.outbound.reachability_keys.iter().map(|(k, _)| *k).collect()
    }),
    ("cp 13 — transcript.format", "codex-thread-history-1-sqlite", |s| vec![s.transcript.format]),
    ("cp 14 — project_identity.trust_keys", "trust_level", |s| {
        s.project_identity.trust_keys.to_vec()
    }),
];

impl Harness for CodexCli {
    fn literal_needles(&self) -> &'static [Needle] {
        NEEDLES
    }

    /// **Codex reopens with `codex resume <uuid>`**, a subcommand that must lead
    /// the argv; the vendor takes the thread id directly.
    ///
    /// **`-c tui.resume_cwd=current` is a defence, not an unconditional need**
    /// (WP-27 R16b, correcting a fact the design carried). Measured at 0.153.4:
    /// stock `codex resume` opens the "Choose working directory to resume this
    /// session" picker **only when the launch cwd differs from the one recorded in
    /// the session**; matching cwds resume straight through. R7 puts a reopened
    /// worker back in its own worktree, so cwds normally match — but a worktree
    /// recreated elsewhere would raise a gate that R13 guarantees nobody answers,
    /// and the pane would hang. `current` rather than `session` because the fleet
    /// decides where a pane works; the recorded directory may have moved.
    ///
    /// No brief rides in argv: it would land on `codex resume`'s own `[PROMPT]`
    /// positional. This launch's brief reaches a reopened pane through the
    /// config key instead, because placement re-seeds `config.toml` on every
    /// launch.
    ///
    /// **The seat's posture rides along, because a reopened pane is the pane it
    /// was** (WP-29 gap 1). This method ignored its `Seat` until then, so a
    /// reopened codex worker came back on the operator's default model and,
    /// worse, without [`BYPASS_HOOK_TRUST`] — the argument that makes the fleet's
    /// own `PreToolUse` hook run at all (C46, C48). A pane silently missing its
    /// write guardrail is exactly the shape of failure R13 guarantees nobody in
    /// the pane will report.
    ///
    /// **Both flags are accepted after the subcommand, and that was checked
    /// rather than assumed** — `codex resume --help` at 0.153.4 lists `-m,
    /// --model <MODEL>` and `--dangerously-bypass-hook-trust` among its own
    /// options, not only the top-level ones. A top-level flag appended after a
    /// subcommand clap did not mark global would have failed every reopened codex
    /// pane at spawn.
    fn resume_args(&self, seat: &Seat<'_>, session_id: &str) -> Option<Vec<String>> {
        let spec = self.spec();
        let mut args = vec![
            "resume".to_string(),
            session_id.to_string(),
            "-c".to_string(),
            "tui.resume_cwd=current".to_string(),
        ];
        if let (Some(flag), Some(model)) = (spec.posture.model_flag, seat.model) {
            args.push(flag.to_string());
            args.push(model.to_string());
        }
        if !seat.operators_own_seat {
            args.push(BYPASS_HOOK_TRUST.to_string());
        }
        Some(args)
    }

    /// Codex's resumable id lives **inside** its thread store rather than in a
    /// filename: it is the `thread_id` on a recorded item (C12), the UUID `codex
    /// resume` addresses.
    ///
    /// The **most recently written** thread, because R3 leaves sessions in place
    /// and a lineage's store accumulates one thread per reopen — the id worth
    /// recording for this run is the one it last wrote. Read-only; `None` on any
    /// read failure or an empty store.
    fn session_id(&self, seat_dir: &std::path::Path) -> Option<String> {
        let db = Self::thread_store(seat_dir)?;
        let conn =
            rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .ok()?;
        conn.query_row(
            "SELECT thread_id FROM thread_items ORDER BY created_at_ms DESC LIMIT 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .ok()
    }

    /// Present when any item in the thread store carries `session_id` as its
    /// thread — the column [`Self::session_id`] reads, asked about one id.
    /// Read-only; `false` on any read failure, since a store the gate cannot read
    /// is one `codex resume` cannot either.
    fn has_session(&self, seat_dir: &std::path::Path, session_id: &str) -> bool {
        let Some(db) = Self::thread_store(seat_dir) else { return false };
        let Ok(conn) =
            rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        else {
            return false;
        };
        conn.query_row(
            "SELECT 1 FROM thread_items WHERE thread_id = ?1 LIMIT 1",
            [session_id],
            |_| Ok(()),
        )
        .is_ok()
    }

    fn ask_models(&self, bin: &Path, at: &Installation<'_>) -> Result<Vec<ModelChoice>, String> {
        match run_json(bin, &CATALOG, at, Some(ASK_LIMIT)) {
            Some(report) => report.map(|report| listed_models(&report)),
            None => Err(format!("no `{}` to ask", bin.display())),
        }
    }

    /// **Codex's login is a file inside the directory this module replaces**
    /// (C6, C73) — `auth.json` under the operator's own `CODEX_HOME`.
    ///
    /// This is the read Claude Code's needed a spike for and codex did not: there
    /// is no keychain and no search list, so the credential is reachable by path
    /// and the only question was whether fleetor may take it. `None` on a machine
    /// with no operator `HOME`, and on an operator who has never logged in.
    ///
    /// **Read verbatim and not parsed.** Unlike Claude Code's keychain item, this
    /// file is codex's alone — there is nothing in it belonging to another vendor
    /// to narrow away, and parsing it would be this module inventing an opinion
    /// about a document shape it does not own.
    fn diagnose(&self, facts: &MachineFacts<'_>) -> HarnessReadiness {
        diagnose(&Installation {
            binary: None,
            config_dir: None,
            home: facts.home,
            cwd: None,
            path: Some(facts.path),
        })
    }

    fn read_operator_login(&self, operator_home: Option<&Path>) -> Option<OperatorLogin> {
        let home = operator_home?;
        let path = home.join(OPERATOR_DIR).join(OPERATOR_CREDENTIAL_FILE);
        path.is_file().then(OperatorLogin::new)
    }

    fn spec(&self) -> &'static HarnessSpec {
        &CODEX_SPEC
    }

    /// **Checkpoint 11's behavioural half** (#41, C61, C65): the vendor's own
    /// per-turn accounting, out of the two files in the pane's own `CODEX_HOME`
    /// that hold it — never the thread store, which C61 measured to hold none.
    ///
    /// The reading itself is [`rollout_usage`]; what belongs here is *which files*,
    /// because generation-numbered filenames are this harness's facts and nothing
    /// else should be spelling them.
    ///
    /// Both are inside [`Seed::config_dir`], so this reads nothing outside the
    /// layout placement handed the pane, and neither is the operator's own
    /// `~/.codex`.
    fn read_usage(
        &self,
        source: &crate::context_gauge::TranscriptSource,
    ) -> Option<crate::context_gauge::UsageReading> {
        rollout_usage(&source.config_dir.join(STATE_DB), &source.config_dir.join(MODEL_CATALOG))
    }

    /// `threads.tokens_used` per thread: the vendor's own running total, counting
    /// re-sent context on every call, so not comparable with another harness's
    /// tokens (D-165). Codex writes no price and its per-turn record is not in the
    /// archive, so there is no timeline.
    fn has_chat(&self) -> bool {
        true
    }

    /// The rollout the state db names newest; written from the first message on.
    fn chat_file(&self, source: &crate::context_gauge::TranscriptSource) -> Option<PathBuf> {
        latest_rollout(&source.config_dir.join(STATE_DB))
    }

    fn chat_items(&self, line: &str, id: &str, _cwd: &str) -> Vec<crate::chat::ChatItem> {
        chat_items(line, id)
    }

    fn read_spend(&self, dir: &Path) -> Result<SpendLedger, SpendGap> {
        thread_spend(&dir.join(STATE_DB))
    }

    fn tokens_since(&self, dir: &Path, since_ms: i64) -> Result<TokenCount, SpendGap> {
        responses_since(&dir.join(STATE_DB), since_ms)
    }

    /// The same canonicalization Claude Code uses, and for the same reason: on
    /// macOS `/tmp` and `/var` are symlinks and a child's own cwd comes back
    /// resolved, so an unresolved key would never match.
    ///
    /// **Written out here rather than delegating to `claude_code::project_key`** (C31).
    /// That function is Claude Code's own answer, and two harnesses agreeing
    /// because both call it is precisely the coupling the seam exists to remove —
    /// the day #30 measures that codex resolves trust by repository root, this
    /// body changes and Claude Code's does not.
    fn project_key(&self, cwd: &Path) -> String {
        std::fs::canonicalize(cwd)
            .unwrap_or_else(|_| cwd.to_path_buf())
            .to_string_lossy()
            .into_owned()
    }

    /// Checkpoints 4, 6 and 14 in one call, and the one reader of the three key
    /// lists (C36).
    ///
    /// The order is the order it has to be in:
    ///
    /// 1. **The tree first.** [`SNAPSHOT_ENTRIES`] are copied in before the
    ///    document is transformed, because step 3 re-points a value at the pane's
    ///    own copy only when that copy is already there.
    /// 2. **The base document.** An existing seeded `config.toml` when there is
    ///    one — that is what [`ConfigDir::seed_merges`] means here, and it is what
    ///    keeps the previous target's trust row alive across a target switch — and
    ///    otherwise the operator's own, transformed by [`seeded_document`].
    /// 3. **fleetor's keys last, so they win.** The isolation keys, then
    ///    checkpoint 2's brief file and the key naming it, then the three
    ///    checkpoint key lists in checkpoint order, then the trust record. M10's
    ///    "overlays are additive and deny wins" gains its inverse here (C21): the
    ///    keys fleetor owns overwrite the operator's, because a snapshot that
    ///    could turn the sandbox off would be a snapshot that widens auto-approve.
    /// 4. **The refusal.** [`refuse_home_relative`] before anything is installed.
    /// 5. **Temp file and rename**, because a half-written `config.toml` is a pane
    ///    that dies at spawn.
    fn seed_config_dir(&self, seed: &Seed<'_>) -> Result<Vec<(NoticeLevel, String)>, String> {
        install(self.spec(), &self.project_key(seed.cwd), seed)
    }

    /// **Checkpoint 7, into TOML** (#31, C4, C32).
    ///
    /// The same three writes every time, into the same `config.toml` the seed went
    /// into, in an order that matters:
    ///
    /// 1. **`features.hooks = true`.** Default-on in this build, and written
    ///    anyway: the pane's configuration is a snapshot of the operator's, so an
    ///    operator who had turned hooks off would otherwise get five panes whose
    ///    guardrail is a well-formed table nothing loads. It lands on **every**
    ///    seat including the operator's own, because checkpoint 7 is every pane's.
    /// 2. **The hook table**, and this is where the seat decides (#46, C49). On the
    ///    operator's own seat it is *merged*, exactly as it always was: their
    ///    entries survive and one of ours is left. On a seat fleetor drives, the
    ///    whole `hooks` table is **replaced** by ours alone — see
    ///    [`fleet_owns_the_hook_table`].
    /// 3. **The trust record**, which is the whole reason this ticket had a spike
    ///    in it — see `"<config.toml path>:pre_tool_use:<group>:0"`. Still unwritable, and on a fenced seat no
    ///    longer needed: [`CodexCli::command_args`] carries the bypass instead,
    ///    which is sound only because of what step 2 just did.
    fn install_guardrail(
        &self,
        at: &crate::guardrail::GuardrailPlacement<'_>,
    ) -> Result<Vec<(NoticeLevel, String)>, String> {
        install_guardrail(self.spec(), at)
    }

    /// Checkpoints 1, 2 and 3's behavioural half.
    ///
    /// **The brief does not travel in argv for this harness** — it is
    /// `model_instructions_file`, a config key naming a file — so what this
    /// returns carries no brief, and the file it names is written beside the seed
    /// by [`install_brief`] out of [`Seed::brief`] (#27, C3). The argument is
    /// ignored here rather than at the call site, because which of the two
    /// carriers a harness uses is [`BriefCarrier`]'s answer and not the caller's.
    ///
    /// **The model is an argv flag for this harness, and it is the reason
    /// [`Seat`] exists** (#33). Checkpoint 3 declares two model channels and
    /// Claude Code answers the environment one, so `model_flag` had no call site
    /// through the whole of phase 1 — a harness that names its model in argv could
    /// not have been registered. `--model` is written from
    /// [`Seat::model`], which is `Some` on the fenced seat alone: the operator's
    /// own pane runs the operator's own account and model.
    ///
    /// **There is no permission flag at all** and that is checkpoint 3's other
    /// half: codex's containment is the seatbelt, which is *configured* — the trio
    /// on [`Posture::sandbox_keys`] and [`Outbound::reachability_keys`], written
    /// into the seeded document. [`Seat::permission_mode`] is therefore read and
    /// produces nothing, exactly as [`Seat::brief`] is.
    ///
    /// **The one argument this harness does add is the hook-trust bypass, and only
    /// on a seat fleetor drives** — see [`BYPASS_HOOK_TRUST`] for what makes that
    /// narrow rather than wide, and why it is argv rather than a config key.
    fn pane_env(&self, _seat: &Seat<'_>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn command_args(&self, seat: &Seat<'_>) -> Vec<String> {
        let spec = self.spec();
        let mut args: Vec<String> =
            spec.program.base_args.iter().map(|a| (*a).to_string()).collect();
        if let (Some(flag), Some(model)) = (spec.posture.model_flag, seat.model) {
            args.push(flag.to_string());
            args.push(model.to_string());
        }
        if !seat.operators_own_seat {
            args.push(BYPASS_HOOK_TRUST.to_string());
        }
        args
    }
}

/// The body of [`CodexCli::seed_config_dir`], taking its spec and its project key
/// as arguments.
///
/// **Split out so the three key lists can be exercised against a spec that has
/// some** (C36). `codex`'s own three lists are empty until #28 and #29 fill them,
/// and a reader whose only test is against three empty lists is a reader nobody
/// has run — which is the shape C26 named and C36 authorized this ticket to
/// resolve rather than repeat. The tests below hand this function a stand-in spec
/// whose lists are full, so the mechanism the next three tickets write into is
/// tested now and not when they get there.
fn install(
    spec: &'static HarnessSpec,
    project_key: &str,
    seed: &Seed<'_>,
) -> Result<Vec<(NoticeLevel, String)>, String> {
    let dir = seed.config_dir;
    refuse_operators_dir(dir, seed.operator_home)?;
    let staged = Staged::begin(dir)?;
    match seed_into(spec, project_key, seed, staged.path()) {
        Ok(notices) => {
            staged.commit()?;
            Ok(notices)
        }
        Err(e) => {
            staged.abandon();
            Err(e)
        }
    }
}

/// A fresh private directory beside the final one, so the swap is one rename on one
/// filesystem and no write ever follows a link planted at the final path (#93).
struct Staged {
    final_dir: PathBuf,
    stage: PathBuf,
    aside: Option<PathBuf>,
}

impl Staged {
    fn begin(final_dir: &Path) -> Result<Staged, String> {
        use std::os::unix::fs::DirBuilderExt;
        let parent = final_dir.parent().ok_or("config dir has no parent")?;
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
        let stage = sibling(final_dir, "seed");
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&stage)
            .map_err(|e| format!("create {}: {e}", stage.display()))?;
        let mut staged = Staged { final_dir: final_dir.to_path_buf(), stage, aside: None };
        if let Err(e) = staged.take_existing() {
            staged.abandon();
            return Err(e);
        }
        Ok(staged)
    }

    /// Move an earlier seed out of the way, so what is copied from it is ours alone.
    fn take_existing(&mut self) -> Result<(), String> {
        match std::fs::symlink_metadata(&self.final_dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("stat {}: {e}", self.final_dir.display())),
            Ok(m) if m.file_type().is_symlink() || !m.is_dir() => {
                return Err(format!(
                    "{} is not fleetor's own config dir; refusing to touch it",
                    self.final_dir.display()
                ));
            }
            Ok(_) => {}
        }
        let aside = sibling(&self.final_dir, "old");
        std::fs::rename(&self.final_dir, &aside)
            .map_err(|e| format!("move {} aside: {e}", self.final_dir.display()))?;
        self.aside = Some(aside.clone());
        // Swapped for a link between the check and the move: the link is what moved.
        if std::fs::symlink_metadata(&aside).is_ok_and(|m| !m.file_type().is_dir()) {
            let _ = std::fs::remove_file(&aside);
            self.aside = None;
            return Err(format!(
                "{} is not fleetor's own config dir; refusing to touch it",
                self.final_dir.display()
            ));
        }
        let entries =
            std::fs::read_dir(&aside).map_err(|e| format!("read {}: {e}", aside.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("read {}: {e}", aside.display()))?;
            if entry.file_name() == OPERATOR_CREDENTIAL_FILE {
                continue;
            }
            copy_into(&entry.path(), &self.stage.join(entry.file_name()))?;
        }
        Ok(())
    }

    fn path(&self) -> &Path {
        &self.stage
    }

    fn commit(self) -> Result<(), String> {
        if let Err(e) = std::fs::rename(&self.stage, &self.final_dir) {
            let msg = format!("install {}: {e}", self.final_dir.display());
            self.abandon();
            return Err(msg);
        }
        if let Some(aside) = &self.aside {
            let _ = std::fs::remove_dir_all(aside);
        }
        Ok(())
    }

    fn abandon(self) {
        let _ = std::fs::remove_dir_all(&self.stage);
        if let Some(aside) = &self.aside {
            if std::fs::symlink_metadata(&self.final_dir).is_err() {
                let _ = std::fs::rename(aside, &self.final_dir);
            }
        }
    }
}

fn sibling(dir: &Path, tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    dir.with_file_name(format!(
        ".{name}.{tag}.{}.{nanos}.{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Everything [`install`] writes, into `stage`; paths written into the config name
/// the final dir.
fn seed_into(
    spec: &'static HarnessSpec,
    project_key: &str,
    seed: &Seed<'_>,
    stage: &Path,
) -> Result<Vec<(NoticeLevel, String)>, String> {
    let dir = seed.config_dir;
    let seat = seat_label(dir);
    let mut notices = Vec::new();

    let source = seed.operator_home.map(|home| home.join(OPERATOR_DIR)).filter(|d| d.is_dir());

    // 1. The tree. The same entries on every seat — and the operator's login on
    // theirs alone, because a codex login lives inside the directory this module
    // replaces (C6), so a seat that does not carry it has none at all (#44, C43).
    if let Some(source) = &source {
        for entry in SNAPSHOT_ENTRIES {
            copy_into(&source.join(entry), &stage.join(entry))?;
        }
    }

    // 1b. The operator's login, by link on every seat that runs on it (D-226).
    if seed.operators_own_seat || seed.operator_login.is_some() {
        link_operator_login(stage, seed.operator_home)?;
    } else {
        remove_login(stage)?;
    }

    // 2. The base document.
    let installed = stage.join(spec.config_dir.seed_file);
    let mut doc = match (spec.config_dir.seed_merges, std::fs::read_to_string(&installed)) {
        (true, Ok(text)) => text
            .parse::<DocumentMut>()
            .map_err(|e| format!("parse {}: {e}", installed.display()))?,
        _ => seeded_document(source.as_deref(), dir, stage, seed.operators_own_seat)?,
    };

    // 3. fleetor's keys, last so they win.
    for (key, value) in isolation_keys(spec, dir) {
        set_owned(&mut doc, &[key], Value::from(value), &seat, ISOLATION_WHY, &mut notices);
    }
    if let Some(key) = spec.brief.config_key {
        set_path(&mut doc, &[key], Value::from(install_brief(stage, dir, seed.brief)?));
    }
    for (key, value) in checkpoint_keys(spec) {
        let path: Vec<&str> = key.split('.').collect();
        set_owned(&mut doc, &path, toml_value(value), &seat, CONTAINMENT_WHY, &mut notices);
    }
    // The rows that are the *seat's* rather than the harness's (C9, C21). The
    // orchestrator is the operator's own pane and inherits their provider and
    // their flags untouched; every other seat is one fleetor drives, and
    // `operators_own_seat` defaults to `false` so a seat nobody thought about is
    // fenced rather than trusted.
    if !seed.operators_own_seat {
        for (key, value) in WORKER_FEATURE_OVERRIDES {
            let path: Vec<&str> = key.split('.').collect();
            set_owned(&mut doc, &path, toml_value(value), &seat, FEATURES_WHY, &mut notices);
        }
    }
    let path: Vec<&str> = DIALOG_FEATURE.split('.').collect();
    set_owned(&mut doc, &path, Value::from(false), &seat, DIALOG_WHY, &mut notices);
    set_owned(&mut doc, &[UPDATE_CHECK], Value::from(false), &seat, UPDATE_WHY, &mut notices);
    set_owned(&mut doc, &MODEL_NUDGE_OFF, Value::from(true), &seat, MODEL_NUDGE_WHY, &mut notices);
    if !seed.operators_own_seat {
        set_owned(
            &mut doc,
            &[NO_LOGIN_SHELL],
            Value::from(false),
            &seat,
            LOGIN_SHELL_WHY,
            &mut notices,
        );
    }
    // Per-pane paths, so written here and not as a spec row (D-115).
    if let (false, Some(git)) = (seed.operators_own_seat, &seed.worktree_git) {
        add_writable_roots(&mut doc, &commit_roots(git));
    }
    // The operator's own value is kept (D-116).
    if !doc.contains_key(CONTEXT_WINDOW_KEY) {
        set_path(&mut doc, &[CONTEXT_WINDOW_KEY], Value::from(CONTEXT_WINDOW));
    }
    notices.push(narrowing_notice(spec, &seat, seed.operators_own_seat));
    // Checkpoint 14, and it is **two** rows rather than one (#30, C34). Written
    // with `set_owned` rather than `set_path` because an operator who marked a
    // directory untrusted and then watches a fleet deploy into it is owed the
    // sentence — C21's rule reaches the trust record too, and this is the override
    // most likely to be read as fleetor ignoring them.
    for project in trust_candidates(project_key, seed.main_repository.as_deref()) {
        for key in spec.project_identity.trust_keys {
            set_owned(
                &mut doc,
                &["projects", &project, key],
                Value::from(TRUST_AFFIRMATIVE),
                &seat,
                TRUST_WHY,
                &mut notices,
            );
        }
    }

    // 4. The measured trap, refused rather than installed.
    refuse_home_relative(&doc)?;

    // 5. Temp file, then rename.
    crate::safe_write::replace(&installed, doc.to_string())?;
    Ok(notices)
}

// --- checkpoint 7, into TOML (#31, C4, C32) -------------------------------------

/// The feature flag hooks live behind.
///
/// **Measured, and the measurement is narrower than it first looked:** `hooks` is
/// enabled by *default* on `codex-cli 0.153.4` — `doctor`'s resolved feature list
/// carries it with no `[features]` table at all — and setting it to `false`
/// removes it. So this key is not what makes the guardrail load on an ordinary
/// machine; it is what stops **one operator's `hooks = false` from producing a
/// fleet of five unguarded panes**, since checkpoint 6 seeds every codex pane from
/// the operator's own configuration (C6, C39). Written unconditionally for the
/// reason fleetor writes the sandbox trio unconditionally (C41(a)): a key that is
/// load-bearing for containment is not left to a default that an inherited
/// document can overturn.
///
/// **Turning a feature *on* is new, and it is the only one.** C21's four overrides
/// all turn a default-on feature off; this is the inverse.
const HOOKS_FEATURE: &str = "features.hooks";

/// Why the operator is told, when they had turned hooks off.
const HOOKS_WHY: &str =
    "every pane gets the fleet's write guardrail, and codex loads no hook at all with this \
     off — an unguarded pane is not a seat fleetor may place";

/// The handler keys codex reads for a `type = "command"` hook, camelCase in TOML
/// and measured against the binary's own schema rather than guessed.
const HANDLER_TYPE: &str = "command";

/// Seconds. The guardrail is a `python3` process that reads stdin, resolves a few
/// paths and exits; a second would do. This is codex's own default and is set
/// explicitly so a vendor that changes it cannot change what a pane may write.
const HANDLER_TIMEOUT: i64 = 30;

/// The body of [`CodexCli::install_guardrail`], taking its spec so the tests can
/// drive it the way [`install`] is driven.
fn install_guardrail(
    spec: &'static HarnessSpec,
    at: &crate::guardrail::GuardrailPlacement<'_>,
) -> Result<Vec<(NoticeLevel, String)>, String> {
    let install = &spec.guardrail;
    let seat = seat_label(at.config_dir);
    let mut notices = Vec::new();

    let mut doc = crate::guardrail::existing_document(install, at)
        .unwrap_or_default()
        .parse::<DocumentMut>()
        .map_err(|e| format!("parse {} for the guardrail: {e}", install.settings_file))?;

    // **The operator's own seat gets no hook of ours** (D-452). codex runs a hook
    // only with a trust record fleetor cannot write, and 0.167.0 stops an untrusted
    // one at `Hooks need review`, which a waking pane cannot answer. A stale entry
    // from an earlier launch is removed; the operator's own hooks and their
    // `features.hooks` are left as they wrote them.
    if at.operators_own_seat {
        let theirs: Vec<Value> = existing_hook_entries(&doc, install)
            .into_iter()
            .filter(|entry| !entry_is_ours(entry, install))
            .collect();
        if theirs.is_empty() {
            if let Some(hooks) = doc.get_mut("hooks").and_then(Item::as_table_like_mut) {
                hooks.remove(install.hook_event);
            }
        } else {
            set_path(
                &mut doc,
                &["hooks", install.hook_event],
                Value::Array(theirs.into_iter().collect()),
            );
        }
        notices.push((NoticeLevel::Warn, unguarded_notice(&seat)));
    } else {
        // The feature. Default-on today; written so that an inherited `false`
        // cannot make the hook below decoration.
        let (command, prepared) = crate::guardrail::prepare(install, at)?;
        notices.extend(prepared);
        let path: Vec<&str> = HOOKS_FEATURE.split('.').collect();
        set_owned(&mut doc, &path, Value::from(true), &seat, HOOKS_WHY, &mut notices);
        notices.extend(fleet_owns_the_hook_table(&mut doc, install, &command, &seat));
    }
    if let Some(sandbox) = at.sandbox {
        install_permission_profile(&mut doc, sandbox, &seat, &mut notices);
    }

    crate::guardrail::install_document(install, at, &doc.to_string())?;
    Ok(notices)
}

// --- a worker's permission profile (D-232) ------------------------------------

/// Codex's API host, which every worker's profile allows (D-233).
const API_HOST: &str = "api.openai.com";

/// The profile a worker's commands run under. It supersedes `sandbox_mode`.
const PROFILE: &str = "fleet";

/// Without it codex ignores the profile's domain list, silently.
const NETWORK_PROXY_FEATURE: [&str; 2] = ["features", "network_proxy"];

const PROFILE_WHY: &str =
    "a worker's commands run under the fleet's permission profile, which denies your \
     credentials and allowlists hosts (D-232)";

/// Write the `fleet` profile and make it the default (D-232, D-233). The socket
/// is reached through `unix_sockets`, so `network_access` goes. Git writes are
/// D-115's four commit roots: measured on 0.167.0, the whole `.git` fails the
/// commit and opens `hooks/` and `config`.
fn install_permission_profile(
    doc: &mut DocumentMut,
    sandbox: &crate::guardrail::WorkerSandbox,
    seat: &str,
    notices: &mut Vec<(NoticeLevel, String)>,
) {
    set_owned(doc, &["default_permissions"], Value::from(PROFILE), seat, PROFILE_WHY, notices);
    set_owned(doc, &NETWORK_PROXY_FEATURE, Value::from(true), seat, PROFILE_WHY, notices);
    let [table, _] = WRITABLE_ROOTS;
    if let Some(sww) = doc.get_mut(table).and_then(Item::as_table_like_mut) {
        sww.remove("network_access");
    }

    let path = |p: &PathBuf| p.to_string_lossy().into_owned();
    let mut filesystem = Table::new();
    filesystem.insert(":minimal", toml_edit::value("read"));
    filesystem.insert(":root", toml_edit::value("read"));
    // The operator's HOME is closed but for what the seat needs; the more specific path wins (D-336).
    if let Some(home) = &sandbox.home_fence {
        filesystem.insert(&path(home), toml_edit::value("deny"));
    }
    for open in &sandbox.read_allow {
        filesystem.insert(&path(open), toml_edit::value("read"));
    }
    for denied in sandbox.deny_dirs.iter().chain(&sandbox.deny_files) {
        filesystem.insert(&path(denied), toml_edit::value("deny"));
    }
    let commit = sandbox.worktree_git.as_ref().map(commit_roots).unwrap_or_default();
    for root in commit.iter().chain(&sandbox.shell_writable()).chain(&sandbox.allow) {
        filesystem.insert(&path(root), toml_edit::value("write"));
    }
    // A build writes temp files (clang, the linker); opencode's profile allows the same.
    filesystem.insert(":tmpdir", toml_edit::value("write"));
    filesystem.insert(":slash_tmp", toml_edit::value("write"));
    let mut workspace = Table::new();
    workspace.insert(".", toml_edit::value("write"));
    filesystem.insert(":workspace_roots", Item::Table(workspace));

    let mut domains = Table::new();
    for host in sandbox.hosts_with(API_HOST) {
        domains.insert(&host, toml_edit::value("allow"));
    }
    let mut sockets = Table::new();
    sockets.insert(&path(&sandbox.socket), toml_edit::value("allow"));
    let mut network = Table::new();
    network.insert("enabled", toml_edit::value(true));
    network.insert("allow_local_binding", toml_edit::value(false));
    network.insert("domains", Item::Table(domains));
    network.insert("unix_sockets", Item::Table(sockets));

    let mut profile = Table::new();
    profile.set_implicit(true);
    profile.insert("filesystem", Item::Table(filesystem));
    profile.insert("network", Item::Table(network));
    let permissions = doc.entry("permissions").or_insert_with(|| {
        let mut fresh = Table::new();
        fresh.set_implicit(true);
        Item::Table(fresh)
    });
    if !permissions.is_table() {
        *permissions = Item::Table(Table::new());
    }
    permissions.as_table_mut().expect("just made it a table").insert(PROFILE, Item::Table(profile));
}

// --- fleetor owns a worker's hook table (#46, C49) ------------------------------

/// The sub-table of `hooks` that is not an event: codex files its trust records
/// under `hooks.state."<key>"` (`"<config.toml path>:pre_tool_use:<group>:0"`).
const HOOK_STATE_TABLE: &str = "state";

/// **The argument that makes the guardrail fire, and the measurement that says it
/// has to be an argument.**
///
/// C49's order of attack named `bypass_hook_trust` — the *config twin* — so that
/// the bypass would land in the seeded document beside every other key fleetor
/// owns. **Measured against `codex-cli 0.153.4` and it does not exist there.**
/// Four spellings were driven through `hook_probe.py`'s loopback provider, each
/// with a real `exec_command` and the filesystem as witness, and all four left the
/// hook skipped and the out-of-worktree write on disk: `bypass_hook_trust = true`
/// in `config.toml`, the same key as `-c bypass_hook_trust=true`, and the nested
/// `hooks.bypass_hook_trust` and `features.bypass_hook_trust`. None *errored* —
/// they are accepted and ignored, which is the failure mode this arc keeps
/// meeting. The literal is real; the binary's own string is `` `bypass_hook_trust`
/// override must be a boolean `` and it sits in `app-server/`, so it is a
/// **newThread override for the app-server protocol**, not a config key the TUI a
/// fleet pane runs reads. Two document-resident trust routes were measured in the
/// same run and also failed: `hooks.state."<key>" = { state = "managed" }` and the
/// same with `"trusted"` and no hash. The positive control — this flag — fired and
/// denied in that same run, which is what makes the four readings measurements
/// rather than a broken instrument.
///
/// **So it ships as argv, and what makes that narrow rather than wide is
/// [`fleet_owns_the_hook_table`]**, which runs first. The flag trusts every hook in
/// the document; on a seat fleetor drives, every hook in the document is
/// fleetor's. The vendor's own help for it reads *"Intended only for automation
/// that already vets hook sources"* — vetting the sources is precisely what owning
/// the table does, and it is why C46's surviving objection does not apply here.
///
/// **Never on the operator's own seat.** Their hooks are inherited untouched
/// there, so this would trust something fleetor did not write.
const BYPASS_HOOK_TRUST: &str = "--dangerously-bypass-hook-trust";

/// **On a seat fleetor drives, the `hooks` table is the fleet's outright** — the
/// asymmetry C7 applies to the sandbox keys, C21 to the four features, C9 to the
/// provider and C43 to the credential strike, applied to hooks (#46, C49).
///
/// The whole table is replaced rather than merged into: our one `PreToolUse`
/// entry, and nothing else. That covers three things a merge would have left
/// behind, all of which [`BYPASS_HOOK_TRUST`] would then have executed unverified —
/// the operator's own `PreToolUse` entries, their hooks on *other* events
/// (`SessionStart` and the rest, which the bypass trusts just the same), and any
/// [`HOOK_STATE_TABLE`] record their snapshot carried in, whose keys name their
/// `config.toml` and mean nothing in a pane.
///
/// **This narrows the pane's executable surface and does not widen it**, which is
/// the property C49 said to check rather than assume: before this, a fenced pane's
/// document could name an operator hook fleetor never read; after it, every hook a
/// fenced pane can run is one this file wrote. Tier 1.7 is untouched — no root
/// moves, and the command line still comes from
/// [`crate::guardrail::GuardrailPlacement::roots`].
///
/// **The one thing that does newly execute, said plainly rather than glossed:** the
/// fleet's own guardrail. Before #46 the document named hooks and codex ran *none*
/// of them, ours included; now it names one and runs it. That is a capability
/// removed rather than added — the script's only power is to **refuse** a tool call
/// (D-065), it has been on disk unrun since #31, and it is the same artifact a
/// Claude Code pane has run all along. Nothing an operator's hook could have done
/// is reachable from a fenced pane any more.
///
/// **The cost is real and is said out loud** (C21's rule): an operator's own
/// `PreToolUse` hook does not run on a worker, and they are told so by name.
fn fleet_owns_the_hook_table(
    doc: &mut DocumentMut,
    install: &GuardrailInstall,
    command: &str,
    seat: &str,
) -> Vec<(NoticeLevel, String)> {
    let dropped = inherited_hooks(doc, install);

    let mut hooks = toml_edit::Table::new();
    hooks.insert(
        install.hook_event,
        Item::Value(Value::Array([our_hook_entry(command)].into_iter().collect())),
    );
    doc.as_table_mut().insert("hooks", Item::Table(hooks));

    let mut notices = vec![(
        NoticeLevel::Info,
        format!(
            "{seat}: fleetor owns this pane's `hooks` table — it runs exactly one hook, the \
             fleet's write guardrail, and codex is told to run it without a persisted trust \
             record ({BYPASS_HOOK_TRUST}). That is not a wider pane: the bypass trusts every \
             hook in the document, and every hook in this document is one fleetor wrote. Your \
             own pane is the exception and keeps your hooks and your trust decisions.",
        ),
    )];
    if !dropped.is_empty() {
        notices.push((
            NoticeLevel::Warn,
            format!(
                "{seat}: your codex hooks did not apply here — {} — because a fenced pane runs \
                 only hooks the fleet authored, and trusting the document is what makes the \
                 write guardrail fire at all. They are untouched on your own seat and in your \
                 `~/.codex`.",
                dropped.join(", "),
            ),
        ));
    }
    notices
}

/// The operator's own hooks in this document, as `event (count)`, for the line
/// that tells them what a fenced pane dropped.
///
/// **Ours are not counted**, because a relaunch re-reads a document this function
/// already owns and an operator told "PreToolUse (1) did not apply" about the
/// fleet's own guardrail would be told a falsehood.
fn inherited_hooks(doc: &DocumentMut, install: &GuardrailInstall) -> Vec<String> {
    let Some(hooks) = doc.as_table().get("hooks").and_then(Item::as_table_like) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (event, item) in hooks.iter() {
        if event == HOOK_STATE_TABLE {
            continue;
        }
        let entries: Vec<Value> = match item {
            Item::ArrayOfTables(tables) => {
                tables.iter().map(|t| Value::InlineTable(t.clone().into_inline_table())).collect()
            }
            Item::Value(Value::Array(array)) => array.iter().cloned().collect(),
            _ => continue,
        };
        let theirs = entries.iter().filter(|entry| !entry_is_ours(entry, install)).count();
        if theirs > 0 {
            found.push(format!("{event} ({theirs})"));
        }
    }
    found
}

/// Every entry already under `hooks.<event>`, in order, whether the operator wrote
/// them as `[[hooks.PreToolUse]]` blocks or as an inline array.
///
/// **Both spellings, because the operator's document is theirs.** `toml_edit`
/// models the two forms as different items, and a merge that understood only one
/// of them would silently delete the other — which is D-062's invitation to put
/// your own configuration here, answered by throwing it away.
fn existing_hook_entries(doc: &DocumentMut, install: &GuardrailInstall) -> Vec<Value> {
    let Some(hooks) = doc.as_table().get("hooks").and_then(Item::as_table_like) else {
        return Vec::new();
    };
    match hooks.get(install.hook_event) {
        Some(Item::ArrayOfTables(tables)) => {
            tables.iter().map(|t| Value::InlineTable(t.clone().into_inline_table())).collect()
        }
        Some(Item::Value(Value::Array(array))) => array.iter().cloned().collect(),
        _ => Vec::new(),
    }
}

/// Is this entry one of ours, from a previous launch?
///
/// Looks for the hook file's name in any handler's `command`, which is
/// [`crate::guardrail::is_our_command`]'s rule read through codex's nesting.
fn entry_is_ours(entry: &Value, install: &GuardrailInstall) -> bool {
    entry.as_inline_table().and_then(|t| t.get("hooks")).and_then(Value::as_array).is_some_and(
        |handlers| {
            handlers.iter().any(|handler| {
                handler
                    .as_inline_table()
                    .and_then(|h| h.get(HANDLER_TYPE))
                    .and_then(Value::as_str)
                    .is_some_and(|c| crate::guardrail::is_our_command(c, install))
            })
        },
    )
}

/// One entry, in codex's shape: a matcher group holding one command handler.
///
/// **No `matcher` key, and that is a decision rather than an omission.** Codex's
/// matcher syntax is its own and was not measured; leaving it out registers the
/// hook for every tool, and `write_guardrail.py` then permits by name everything
/// that is not on `write_tools`. The cost is stated where it is felt: for this
/// harness "a read never reaches the hook" is the script's rule rather than a
/// property of the wiring. The benefit is that a tool codex adds later arrives at
/// a guardrail that has heard of it, instead of past a matcher that has not.
fn our_hook_entry(command: &str) -> Value {
    let mut handler = toml_edit::InlineTable::new();
    handler.insert("type", Value::from(HANDLER_TYPE));
    handler.insert(HANDLER_TYPE, Value::from(command));
    handler.insert("timeout", Value::from(HANDLER_TIMEOUT));

    let mut entry = toml_edit::InlineTable::new();
    entry.insert("hooks", Value::Array([Value::InlineTable(handler)].into_iter().collect()));
    Value::InlineTable(entry)
}

/// **The trust record — C4's named unknown, measured, and the answer is that
/// this does not ship working.**
///
/// C4 recorded hook trust as unverified and named the risk exactly: the binary
/// carries `--dangerously-bypass-hook-trust`, which implies a persisted trust
/// record a fleet-spawned pane will not have, and an installed-but-silent hook is
/// decoration that fails by looking healthy. **It is all true**, and the vendor
/// says so in its own words. Booting a real `codex` TUI on a real pty against a
/// `CODEX_HOME` holding one `PreToolUse` hook and no trust record renders:
///
/// ```text
/// Hooks need review
/// 1 hook is new or changed. Hooks can run outside the sandbox after you trust them.
///   1. Review hooks
///   2. Trust all and continue
///   3. Continue without trusting (hooks won't run)
/// ```
///
/// An untrusted hook is **skipped silently and the tool call proceeds** — measured
/// both ways against the same `CODEX_HOME` with only the record differing. There is
/// no warning to the pane and nothing in the transcript.
///
/// Approving that prompt makes codex write the record itself, and its shape is
/// known exactly (`"<config.toml path>:pre_tool_use:<group>:0"`). What is **not** known is how
/// `trusted_hash` is computed: it is a `sha256:` over something wider than the
/// declaration, and it did not reproduce as the command, the command plus a
/// newline, the script's contents, or any of ~200 JSON and TOML renderings of the
/// handler — including for a command as short as `/bin/true`. Codex will hand the
/// value over at runtime (`hooks/list` reports `currentHash`), but that is a live
/// call to the vendor binary and **`placement`'s one rule is that nothing in it
/// reads the process** — a per-pane hash is not a machine fact and cannot live on
/// `Host` the way C8's gate probe does.
///
/// **So fleetor writes no record, and refuses to pretend.** Three things were
/// deliberately not done:
///
///  - **`--dangerously-bypass-hook-trust` was not reached for.** It is Tier 1.7's
///    to decide, not a builder's (`building.md` §9.2), and it is also the wrong
///    shape: it would trust *every* hook in the document, including one an
///    operator's own snapshot carried in, where a record trusts exactly the line
///    fleetor wrote. **Decided since, and the shape objection is answered rather
///    than waived** (#46, C49): on a seat fleetor drives, every hook in the
///    document is one fleetor wrote, because [`fleet_owns_the_hook_table`] made it
///    so. See [`BYPASS_HOOK_TRUST`]. On the operator's own seat the objection still
///    stands in full and nothing below has changed there.
///  - **A guessed hash was not written.** A wrong one reads back as `modified`,
///    which is the vendor's word for *tampered with* rather than *unreviewed*.
///  - **The install was not skipped.** The entry, the script and the feature are
///    all correct and in place, so the day the hash is known this is one function.
///
/// On the operator's own seat fleetor now installs no hook at all (D-452) and
/// says so with [`unguarded_notice`]. Before that it shipped an
/// `Error` on the Activity feed saying the guardrail will not fire. That is the
/// module's own existing rule for the missing interpreter — *a guardrail that
/// quietly does nothing is worse than no guardrail, because the operator believes
/// in it* — and it turns this arc's signature failure from a silent one into a loud
/// one. A fenced seat no longer carries it, because there the guardrail genuinely
/// fires: measured against both binaries in
/// `tests/vendor_binary_tier.rs::a_fleet_seeded_codex_worker_is_refused_a_write_outside_its_worktree`,
/// with the bypass removed from the argv as the negative control.
const UNTRUSTED_WHY: &str = "codex will not run a hook it has no trust record for";

/// The `Warn` the operator's own codex pane carries: it has no write guardrail
/// (D-452), and the operator is told rather than left to assume one.
fn unguarded_notice(seat: &str) -> String {
    format!(
        "{seat}: no write guardrail on a codex orchestrator — {UNTRUSTED_WHY}, fleetor cannot \
         compute one, and codex stops at `Hooks need review` on an untrusted hook (D-452). \
         This pane can write anywhere you can, as it always could."
    )
}

/// Codex, by name. **Not in the registry, and no longer for a reason**: #33
/// flipped it in, ran the conformance suite over both harnesses, and found that
/// checkpoint 13 refuses a harness whose transcript is a live database until the
/// harvest has a mechanism for one (C53). #39 landed that mechanism and re-ran
/// the flip — all fourteen checkpoints pass for this harness — then reverted it,
/// because a registration is an operator's gesture and a registry that widened as
/// a side effect of the ticket that unblocked it is worse than a deferred one
/// (C54).
///
/// `pub(super)` on the static, so that the follow-up adds this entry to
/// [`registered`](super::harness::registered) rather than a second unit struct
/// that happens to be equal to it.
pub fn codex() -> &'static dyn Harness {
    &CODEX
}

pub(super) static CODEX: CodexCli = CodexCli;

// --- the snapshot --------------------------------------------------------------

/// The operator's `config.toml`, made safe to be a pane's own.
///
/// Three transforms, in this order, and each one is a measurement:
///
/// 1. **The credential comes out on a fenced seat** (C9, C43). Every
///    `[model_providers.*]` table loses [`PROVIDER_CREDENTIAL_KEYS`], and
///    `auth.json` is not among the entries a fenced seat's snapshot carries. On
///    the operator's own seat neither happens: that pane is their own, on their
///    own login, and `operators_own_seat` is the one question deciding both halves
///    (#44).
/// 2. **Tildes are expanded against the operator's `HOME`.** This is the trap: a
///    `~` resolves against the *pane's* private home at spawn, so
///    `model_catalog_json = "~/.codex/models.json"` names a file that is not
///    there and the pane dies with a configuration-load error.
/// 3. **Paths into the operator's installation are re-pointed at the pane's own
///    copy**, when the snapshot carried that file in. This is what makes "never
///    written back" true by mechanism rather than by promise: after seeding, a
///    value the vendor might write through names a file inside the pane's
///    `CODEX_HOME` and not one inside `~/.codex`. A path into the operator's
///    installation that was *not* copied — a plugin cache, say — keeps its
///    absolute form, which is a read the vendor was going to do anyway.
///
/// `None` for the source is a real machine, not a test convenience: a host with no
/// operator `HOME`, or an operator who has never run codex. The pane gets a clean
/// document, which is a working pane without the operator's preferences rather
/// than a fleet that refuses to start.
fn seeded_document(
    source: Option<&Path>,
    pane_dir: &Path,
    stage: &Path,
    operators_own_seat: bool,
) -> Result<DocumentMut, String> {
    let Some(source) = source else {
        return Ok(DocumentMut::new());
    };
    let file = source.join(CONFIG_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Ok(DocumentMut::new());
    };
    let mut doc = text
        .parse::<DocumentMut>()
        .map_err(|e| format!("parse the operator's {}: {e}", file.display()))?;

    if !operators_own_seat {
        strike_provider_credentials(&mut doc);
    }

    let operator_home = source.parent().map(Path::to_path_buf);
    rewrite_item(doc.as_item_mut(), &|raw| {
        relocate(raw, operator_home.as_deref(), source, pane_dir, stage)
    });

    Ok(doc)
}

/// Every `[model_providers.*]` table loses the keys that carry or reach the
/// operator's credential. The provider itself stays: C2 says it is inherited and
/// displayed, and #29 is what gives a worker seat the fleet's own instead.
///
/// **Called on a fenced seat only** (#44, C43) — the caller branches, rather than
/// this function taking the seat, so the one place a seat is read stays
/// [`install`] and `seeded_document`'s three transforms and this function's one
/// job each keep a single subject.
fn strike_provider_credentials(doc: &mut DocumentMut) {
    let Some(providers) = doc.get_mut("model_providers").and_then(Item::as_table_like_mut) else {
        return;
    };
    let names: Vec<String> = providers.iter().map(|(name, _)| name.to_string()).collect();
    for name in names {
        let Some(provider) = providers.get_mut(&name).and_then(Item::as_table_like_mut) else {
            continue;
        };
        for key in PROVIDER_CREDENTIAL_KEYS {
            provider.remove(key);
        }
    }
}

/// One value's new spelling, or `None` to leave it exactly as it was.
///
/// The two rules, in order: expand a leading `~` against the operator's real
/// `HOME`, then — whether or not that fired — re-point anything inside the
/// operator's installation at the pane's own copy of it, if the snapshot brought
/// that copy in.
fn relocate(
    raw: &str,
    operator_home: Option<&Path>,
    operator_dir: &Path,
    pane_dir: &Path,
    stage: &Path,
) -> Option<String> {
    let expanded = match (raw.strip_prefix("~/"), raw == "~", operator_home) {
        (Some(rest), _, Some(home)) => Some(home.join(rest)),
        (None, true, Some(home)) => Some(home.to_path_buf()),
        _ if Path::new(raw).is_absolute() => Some(PathBuf::from(raw)),
        _ => None,
    }?;

    let relocated = expanded
        .strip_prefix(operator_dir)
        .ok()
        .filter(|rest| stage.join(rest).exists())
        .map(|rest| pane_dir.join(rest))
        .unwrap_or(expanded);

    let text = relocated.to_string_lossy().into_owned();
    (text != raw).then_some(text)
}

/// Copy one snapshot entry, file or directory, and say nothing when it is absent —
/// an operator with no `prompts/` is an ordinary operator.
fn copy_into(from: &Path, to: &Path) -> Result<(), String> {
    let Ok(meta) = std::fs::symlink_metadata(from) else {
        return Ok(());
    };
    if meta.is_file() {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        crate::safe_write::copy(from, to)?;
        return Ok(());
    }
    if !meta.is_dir() {
        // A symlink to somewhere outside the operator's installation is a reach
        // this snapshot does not make on a pane's behalf.
        return Ok(());
    }
    std::fs::create_dir_all(to).map_err(|e| format!("create {}: {e}", to.display()))?;
    let entries = std::fs::read_dir(from).map_err(|e| format!("read {}: {e}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read {}: {e}", from.display()))?;
        copy_into(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}

// --- the keys fleetor writes ---------------------------------------------------

/// **Checkpoint 4's `seed_keys`, resolved against this pane's own directory** —
/// the second reader this ticket gives the spec, after the three key lists.
///
/// Every one of them is set to the pane's own `CODEX_HOME`, which is what makes it
/// one function rather than a table: for this harness the seed keys are *paths
/// that must be the pane's*, and a later key that is not one is a sign it belongs
/// on a checkpoint key list instead.
///
/// **Both are checkpoint 6 wearing checkpoint 4's clothes**, which is why they are
/// this ticket's and not another's: `sqlite_home` is where the pane's thread
/// history and state stores land, and `log_dir` is where its logs do. Codex
/// defaults both to `CODEX_HOME` — but an operator who has pointed either
/// somewhere shared has, without knowing it, put four panes' thread history in one
/// file, which is exactly the arrangement C6 rejected and the one that would make
/// checkpoint 13's harvest a query instead of a read.
///
/// **Stated at the level it was measured at.** Both are real `ConfigToml` fields,
/// read off the vendor binary's own schema, and a seed carrying them is accepted
/// by `codex-cli 0.153.4` (`tests/vendor_binary_tier.rs`). That the vendor
/// *relocates* its stores when they are set is the vendor's documented meaning
/// and is **not** separately measured here — no zero-token instrument was found
/// that opens the thread store. #40 reads that store for the gauge and is the
/// ticket that will observe it either way.
///
/// They are absolute, and that is not decoration: an absolute path is the only
/// spelling that cannot resolve against the pane's private `HOME`.
fn isolation_keys(spec: &'static HarnessSpec, pane_dir: &Path) -> Vec<(&'static str, String)> {
    let here = pane_dir.to_string_lossy().into_owned();
    spec.config_dir.seed_keys.iter().map(|key| (*key, here.clone())).collect()
}

/// **Checkpoint 2, written** (#27, C3): the pane's brief beside its seed, and the
/// absolute path the carrier key is set to.
///
/// The brief itself is not this module's — it is `fleetor-core::brief`'s rendered
/// `orch.md` / `worker.md`, byte-identical to what a Claude Code pane of the same
/// seat is handed, because D-042 holds across every harness and only the carrier
/// varies. What is this module's is *where it lands and how it is named*, and the
/// answer is the pane's own `CODEX_HOME`: nothing is written into the pane's
/// checkout, so there is no `.git/info/exclude` line and no story about keeping
/// `git status` honest.
///
/// **An empty brief is refused rather than installed**, for the reason
/// [`refuse_home_relative`] exists: a codex pane whose carrier key is absent runs
/// on the vendor's built-in 17,730-character prompt — it renders a prompt, accepts
/// a paste and answers, having never been told it is part of a fleet. That is this
/// arc's signature failure and it is invisible from the outside, so the last place
/// that can see it says so.
///
/// Temp file and rename, for `install`'s reason one line down: the vendor reads
/// this file at startup and again after a `/clear` (C37), and a torn brief is a
/// pane briefed with half a document.
fn install_brief(stage: &Path, dir: &Path, brief: &str) -> Result<String, String> {
    if brief.trim().is_empty() {
        return Err(format!(
            "the codex seed for {} carries no brief. The carrier is a config key naming a \
             file, so an absent brief is not a pane with a shorter prompt — it is a pane \
             running the vendor's own, which looks perfectly healthy and has never been \
             told it is part of a fleet",
            dir.display()
        ));
    }
    crate::safe_write::replace(&stage.join(BRIEF_FILE), brief)?;
    Ok(dir.join(BRIEF_FILE).to_string_lossy().into_owned())
}

/// **The one reader of the key lists** (C36), in checkpoint order.
///
/// Checkpoint 3's sandbox posture and checkpoint 8's reachability lever are two
/// lists of the same shape and one question — *where does this harness's
/// configuration get written* — and they are answered together here so they
/// cannot disagree.
///
/// A later key list is written by adding rows to the spec. Nothing here changes.
fn checkpoint_keys(spec: &'static HarnessSpec) -> Vec<(&'static str, &'static str)> {
    spec.posture.sandbox_keys.iter().chain(spec.outbound.reachability_keys).copied().collect()
}

/// **The two `[projects."…"]` keys one pane's trust record is written under**,
/// worktree first, main repository second (#30, C34).
///
/// Two rather than one, because codex resolves trust by a **two-candidate exact
/// lookup**: a directory is trusted when either its canonicalized cwd or the git
/// root that cwd resolves to appears verbatim as a key, and there is **no ancestor
/// walk**. C16 read the operator's own `[projects."/Users/…/harness"]` — a parent
/// of this repository — as evidence of by-root resolution; C34 falsified that
/// (`~/harness` is not a repository at all, and the entry is there because codex
/// was once run in it), so a key for a plain parent trusts nothing below it.
///
///  - **The cwd key** covers a pane sitting at its worktree root with no git
///    resolution involved at all. One table, and it is the cheap half.
///  - **The main-repository key** is the one that does the work. A key for a
///    *linked worktree* trusts the worktree root and **not one directory below
///    it**; a key for the main repository trusts the worktree and everything under
///    it (C34, rows 10–12). A worker that `cd`s into `src-tauri/` and finds a
///    first-run gate is the exact failure the second row prevents, and it is why
///    [`main_repository`](crate::placement::main_repository) reads
///    `--git-common-dir` rather than `--show-toplevel`.
///
/// **Both resolved, and deduplicated.** An unresolved key is silently ignored
/// (C34, row 5), so the canonicalization is applied here rather than trusted to
/// the caller — the same call [`CodexCli::project_key`] makes, for the same
/// reason. Where the two candidates are the same path (an orchestrator sitting at
/// the top of the main repository) this is one key, and a second identical table
/// would be a second chance for the two to disagree.
fn trust_candidates(project_key: &str, main_repository: Option<&Path>) -> Vec<String> {
    let mut keys = vec![project_key.to_string()];
    if let Some(repo) = main_repository {
        let resolved = std::fs::canonicalize(repo)
            .unwrap_or_else(|_| repo.to_path_buf())
            .to_string_lossy()
            .into_owned();
        if !keys.contains(&resolved) {
            keys.push(resolved);
        }
    }
    keys
}

/// A key list's value, by **codex's own documented rule** for `-c key=value`:
/// parsed as TOML, and the raw string used as a literal when that fails.
///
/// So `"true"` is the boolean, `"4096"` is the integer, `'["a","b"]'` is the
/// array, and `workspace-write` — which is not valid TOML on its own — is the
/// string. A ticket filling one of the three lists writes exactly what it would
/// have typed after `-c`, which is the form every one of those keys was measured
/// through in `codex-spike-notes.md`.
fn toml_value(raw: &str) -> Value {
    raw.parse::<Value>().map(|v| v.decorated(" ", "")).unwrap_or_else(|_| Value::from(raw))
}

// --- what the operator is told (#28, C21, story 23) ----------------------------

/// Why the two isolation keys are fleetor's, in the operator's own terms.
const ISOLATION_WHY: &str =
    "a pane's thread history and logs are its own — a shared store puts four panes' \
     history in one file, which is the arrangement the fenced config directory exists to \
     prevent";

/// Why the sandbox trio is fleetor's on **every** codex pane.
const CONTAINMENT_WHY: &str =
    "a codex pane's containment is the fleet's on every seat: a pane fleetor did not fence \
     is not a worker, and one whose sandbox cannot reach the fleet socket is a pane that \
     looks alive and cannot talk";

/// Why fleetor's trust record wins over an operator's own, on the one key where
/// they can disagree (#30, C21, C34).
///
/// **A judgement, said out loud rather than squashed.** An operator who wrote
/// `trust_level = "untrusted"` for a directory meant it, and fleetor overrules
/// them — because a codex pane with no trust record parks on a modal first-run
/// dialog that nothing on this side of the pty can answer, while `fleet send`
/// keeps reporting `accepted` (L1, D-034). Both of those are bad; only one of them
/// is a fleet that cannot run. So the override stands and the sentence explains
/// itself, which is the whole difference between overriding loudly and overriding
/// silently.
///
/// The cost is bounded and the sentence says where: the record lives in the pane's
/// **own disposable `CODEX_HOME`**, the operator's `~/.codex` is never written
/// (C6), and what a trusted project may actually *do* is still the seatbelt's
/// answer rather than this key's — so this is not a widening of Tier 1.7.
const TRUST_WHY: &str =
    "a codex pane with no trust record parks on a first-run dialog nothing can answer from \
     this side of the pty, and every `fleet send` into it reports `accepted` while the pane \
     reads nothing. fleetor records trust in this pane's own disposable CODEX_HOME only — \
     your `~/.codex` is untouched, and what the pane may write is still bounded by the \
     sandbox, not by this key";

/// Why these features are off, and the one seat they are not off on.
const FEATURES_WHY: &str =
    "the sandbox bounds the filesystem and the network, and it does not bound a pane \
     driving a browser or a desktop, reaching the vendor's connected apps, leaving a \
     daemon running after it is killed, or fanning out into threads the run manifest \
     never sees. Your orchestrator keeps this flag — it is your own pane";

/// The pane this seed is for, by name.
///
/// **The configuration directory's own last segment**, which is the pane's name by
/// construction: [`Layout::pane_config`](crate::placement::Layout::pane_config) is
/// `pane-config/<pane>`. The seeder is deliberately not handed a `PaneId` as well
/// as [`Seed::operators_own_seat`] — the seat is *one* question, and two fields
/// answering it is two chances for them to disagree. The full path is the fallback
/// because a label that could be empty is worse than a long one.
fn seat_label(dir: &Path) -> String {
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.display().to_string())
}

/// Set one key fleetor owns, and say so **only if it replaced an answer the
/// operator actually gave**.
///
/// This is [`crate::prompts`]'s rule in the seeder: an override that loads is
/// announced, and an ordinary machine with nothing to say stays quiet. The
/// condition is what makes the line worth reading — "my setting did not apply" is
/// a mystery only for an operator who had a setting, and a feed that says the same
/// nine things every run is a feed nobody reads the tenth line of.
///
/// A **`Warn`** rather than an `Info`, and that is the same judgement `prompts.rs`
/// makes when it refuses a broken override: the operator wrote something down and
/// it is not in effect. Nothing is wrong, but they are owed the sentence.
fn set_owned(
    doc: &mut DocumentMut,
    segments: &[&str],
    value: Value,
    seat: &str,
    why: &str,
    notices: &mut Vec<(NoticeLevel, String)>,
) {
    let before = value_at(doc, segments);
    let after = rendered(&value);
    set_path(doc, segments, value);
    let Some(before) = before.filter(|before| *before != after) else {
        return;
    };
    notices.push((
        NoticeLevel::Warn,
        format!(
            "{seat}: your codex `{}` = {before} did not apply — fleetor sets it to {after}, \
             because {why}.",
            segments.join("."),
        ),
    ));
}

/// The one line every codex pane gets, whether or not it overrode anything.
///
/// **Unconditional, and the four features are why.** Codex's 47 feature flags are
/// on by *default* rather than by a line in anyone's `config.toml`, so
/// [`set_owned`] has nothing to compare against and would say nothing at all —
/// yet turning four of them off is the most consequential thing this seeder does
/// to a pane. An operator debugging why a codex worker will not drive a browser
/// deserves to find the answer in the feed rather than in this file.
///
/// The containment half is read back off the spec rather than spelled here, so a
/// row added to [`Posture::sandbox_keys`] or [`Outbound::reachability_keys`]
/// appears in the sentence without anyone remembering to edit it.
fn narrowing_notice(
    spec: &'static HarnessSpec,
    seat: &str,
    operators_own_seat: bool,
) -> (NoticeLevel, String) {
    let containment = checkpoint_keys(spec)
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(", ");
    let tail = if operators_own_seat {
        "Your codex provider, login and feature flags travel with this seat — it is your own \
         pane, and it runs on your own credential. The snapshot is still never written back, \
         so nothing here reaches your `~/.codex`."
            .to_string()
    } else {
        format!(
            "This pane runs on your own codex login, so it spends your plan, and its commands run \
             under the fleet permission profile in place of the sandbox mode and network key (D-232). Four \
             default-on features are off here — {} — because the \
             sandbox does not bound a pane driving a browser or a desktop, or one fanning out \
             into threads the run manifest never sees.",
            WORKER_FEATURE_OVERRIDES
                .iter()
                .map(|(key, _)| key.trim_start_matches("features."))
                .collect::<Vec<_>>()
                .join(", "),
        )
    };
    (NoticeLevel::Info, format!("{seat}: codex containment is fleetor's — {containment}. {tail}"))
}

/// One value as it will read in the seeded document, for a notice that quotes it.
fn rendered(value: &Value) -> String {
    value.to_string().trim().to_string()
}

/// What is at a dotted path today, or `None` when nothing is.
fn value_at(doc: &DocumentMut, segments: &[&str]) -> Option<String> {
    let mut item: &Item = doc.as_item();
    for segment in segments {
        item = item.as_table_like()?.get(segment)?;
    }
    item.as_value().map(rendered)
}

/// Set one dotted path, creating the tables on the way down.
///
/// The segments arrive **already split**, so a key that is itself a path — the
/// project key in `projects."/Users/me/work"` is a real one — is one segment and
/// stays one segment. Splitting on `.` is the caller's decision because only the
/// caller knows whether it is holding a dotted *path* or a literal *name*.
///
/// Intermediate tables are implicit, so a document that sets only
/// `sandbox_workspace_write.network_access` renders the header rather than an
/// empty `[sandbox_workspace_write]` above it.
fn set_path(doc: &mut DocumentMut, segments: &[&str], value: Value) {
    let Some((last, parents)) = segments.split_last() else {
        return;
    };
    let mut table: &mut Table = doc.as_table_mut();
    for segment in parents {
        let entry = table.entry(segment).or_insert_with(|| {
            let mut fresh = Table::new();
            fresh.set_implicit(true);
            Item::Table(fresh)
        });
        if !entry.is_table() {
            *entry = Item::Table(Table::new());
        }
        table = entry.as_table_mut().expect("just made it a table");
    }
    table.insert(last, Item::Value(value));
}

const CONTEXT_WINDOW_KEY: &str = "model_context_window";

/// Assumed for every model, not looked up (D-116).
const CONTEXT_WINDOW: i64 = 872_000;

/// The table and key codex reads extra writable roots from.
const WRITABLE_ROOTS: [&str; 2] = ["sandbox_workspace_write", "writable_roots"];

/// The four roots a worker needs to commit in a linked worktree — never the
/// whole `.git` (D-115).
fn commit_roots(git: &WorktreeGit) -> Vec<PathBuf> {
    git.commit_paths()
}

/// Append to `writable_roots`, keeping what is there and skipping duplicates.
/// Nothing is replaced, so nothing is announced.
fn add_writable_roots(doc: &mut DocumentMut, roots: &[PathBuf]) {
    let [table, key] = WRITABLE_ROOTS;
    let mut merged = doc
        .get(table)
        .and_then(Item::as_table_like)
        .and_then(|t| t.get(key))
        .and_then(Item::as_array)
        .cloned()
        .unwrap_or_default();
    for root in roots {
        let root = root.to_string_lossy();
        if !merged.iter().any(|have| have.as_str() == Some(root.as_ref())) {
            merged.push(root.as_ref());
        }
    }
    set_path(doc, &WRITABLE_ROOTS, Value::Array(merged));
}

// --- the refusal ---------------------------------------------------------------

/// **The measured trap, refused at the point of production** (C6).
///
/// A `~` inside a configuration value resolves against the pane's private `HOME`
/// rather than the operator's, and the pane dies at spawn with `Error loading
/// configuration: No such file or directory`. Loud — but only if something is
/// looking, and the seeder is the last place that can look before the pane exists.
///
/// This is a guard rather than a test because the two are not the same promise: a
/// test says *the seed we happened to produce today was clean*, and this says *no
/// seed that is not clean is ever installed*. A tilde reaching here means an
/// operator value the rewrite did not know how to resolve — no operator `HOME` on
/// this machine, say — and a refused placement naming the key is a better morning
/// than a pane that boots into an error the operator has to read the vendor's
/// source to understand.
fn refuse_home_relative(doc: &DocumentMut) -> Result<(), String> {
    let mut offenders = BTreeMap::new();
    collect_home_relative(doc.as_item(), &mut String::new(), &mut offenders);
    match offenders.into_iter().next() {
        None => Ok(()),
        Some((key, value)) => Err(format!(
            "the seeded codex configuration would carry {key} = {value:?}, whose leading `~` \
             resolves against the pane's private HOME rather than the operator's — the pane \
             would die at spawn with a configuration-load error"
        )),
    }
}

fn collect_home_relative(item: &Item, at: &mut String, found: &mut BTreeMap<String, String>) {
    match item {
        Item::Value(value) => collect_home_relative_value(value, at, found),
        Item::Table(table) => {
            for (key, child) in table.iter() {
                descend(at, key, |at| collect_home_relative(child, at, found));
            }
        }
        Item::ArrayOfTables(tables) => {
            for (index, table) in tables.iter().enumerate() {
                for (key, child) in table.iter() {
                    descend(at, &format!("{index}.{key}"), |at| {
                        collect_home_relative(child, at, found)
                    });
                }
            }
        }
        Item::None => {}
    }
}

fn collect_home_relative_value(
    value: &Value,
    at: &mut String,
    found: &mut BTreeMap<String, String>,
) {
    match value {
        Value::String(text) => {
            let raw = text.value();
            if raw == "~" || raw.starts_with("~/") {
                found.insert(at.clone(), raw.to_string());
            }
        }
        Value::Array(array) => {
            for (index, element) in array.iter().enumerate() {
                descend(at, &index.to_string(), |at| {
                    collect_home_relative_value(element, at, found)
                });
            }
        }
        Value::InlineTable(table) => {
            for (key, element) in table.iter() {
                descend(at, key, |at| collect_home_relative_value(element, at, found));
            }
        }
        _ => {}
    }
}

fn descend(at: &mut String, key: &str, body: impl FnOnce(&mut String)) {
    let was = at.len();
    if !at.is_empty() {
        at.push('.');
    }
    at.push_str(key);
    body(at);
    at.truncate(was);
}

// --- walking the document ------------------------------------------------------

fn rewrite_item(item: &mut Item, relocate: &impl Fn(&str) -> Option<String>) {
    match item {
        Item::Value(value) => rewrite_value(value, relocate),
        Item::Table(table) => {
            for (_, child) in table.iter_mut() {
                rewrite_item(child, relocate);
            }
        }
        Item::ArrayOfTables(tables) => {
            for table in tables.iter_mut() {
                for (_, child) in table.iter_mut() {
                    rewrite_item(child, relocate);
                }
            }
        }
        Item::None => {}
    }
}

fn rewrite_value(value: &mut Value, relocate: &impl Fn(&str) -> Option<String>) {
    match value {
        Value::String(text) => {
            if let Some(new) = relocate(text.value()) {
                let decor = text.decor().clone();
                let mut replacement = Value::from(new);
                *replacement.decor_mut() = decor;
                *value = replacement;
            }
        }
        Value::Array(array) => {
            for element in array.iter_mut() {
                rewrite_value(element, relocate);
            }
        }
        Value::InlineTable(table) => {
            for (_, element) in table.iter_mut() {
                rewrite_value(element, relocate);
            }
        }
        _ => {}
    }
}

// --- the diagnostic probe (WP-25 #34; C8, C14, C47) -----------------------------

/// The vendor's diagnostic, and the flag that makes it machine-readable.
///
/// **Measured, not guessed** (C8): it returns in about 1.4 s with `schemaVersion`,
/// `codexVersion`, `overallStatus` and a `checks` map. One call answers the login
/// state, the account shape, the provider and the resolved posture.
const DOCTOR: [&str; 2] = ["doctor", "--json"];

/// **The diagnostic, asked about the configuration fleetor writes rather than the
/// one the operator's shell happens to carry** (WP-25 #37; C8).
///
/// **The gap this closes, and it is the whole of #37's design.** #34's probe ran
/// bare, so what it read back was the posture the *operator's* `~/.codex` resolves.
/// fleetor does not write there — it writes the trio into each pane's own
/// `CODEX_HOME` — so comparing that reading against [`Posture::sandbox_keys`] would
/// have compared two different machines and refused every fleet on earth. Measured:
/// a bare `doctor` on the machine this was written on reports `OnRequest` and a
/// `restricted` network, and neither is what a pane runs under.
///
/// **`-c` is the vendor's own override, and it is what makes the reading a pane's.**
/// A pane's `config.toml` is a snapshot of the operator's with these exact keys
/// written over it; `-c` applies the same keys over the same base document in the
/// same resolution order. Measured on `0.153.4`: the trio moves `approval policy` to
/// `Never` and `network sandbox` to `enabled` while `auth.credentials` goes on
/// reading the operator's real `~/.codex/auth.json` — which is the reason this rides
/// the existing call instead of needing a second one against a fabricated home, and
/// the reason C14's login reading is untouched by it.
///
/// **Still no extra vendor call** (acceptance criterion 5). This is the same two
/// `doctor` invocations C47 already required, with argv in front of them. Zero
/// tokens: overriding a sandbox key asks for no completion.
///
/// **And a retired key stays visible rather than becoming an error.** Measured: an
/// unknown `-c` key leaves `doctor` emitting an ordinary report and silently drops
/// the override, so the row falls back to whatever the base document said — which
/// is exactly the disagreement [`HarnessReadiness::posture_disagreements`] fires on,
/// and exactly what a pane seeded with that key would have done in silence.
fn doctor_resolving_what_fleetor_writes() -> Vec<String> {
    checkpoint_keys(&CODEX_SPEC)
        .iter()
        .flat_map(|(key, value)| {
            // The spelling the seeder writes into the document, rendered back
            // through the vendor's own flag — `toml_value` is `seeded_document`'s,
            // so `"true"` is the boolean and `workspace-write` is the quoted string,
            // and neither is respelled here.
            ["-c".to_string(), format!("{key}={}", toml_value(value).to_string().trim())]
        })
        .chain(DOCTOR.iter().map(|arg| (*arg).to_string()))
        .collect()
}

/// The vendor's own catalog resolution.
///
/// **`debug models`, never `models.json`** (C2). The operator's own configuration
/// may point `model_catalog_json` at a file of theirs, and that value may carry a
/// `~` which resolves against whichever `HOME` the process is running under (the
/// tilde trap, `docs/notes/codex-spike-notes.md`). Asking the vendor is the only
/// way a picker's options are what the harness would actually accept; reading the
/// file would mean reimplementing both of those rules and being wrong quietly.
/// Measured at **18 ms**, so it is free beside `doctor`.
const CATALOG: [&str; 2] = ["debug", "models"];

/// **Read what codex reports about this machine** (WP-25 #34; C8, C14, C47).
///
/// **The gate's probe, and never the spawn path's.** `doctor` makes a live provider
/// *reachability* request, so a spawn path that called this would put a network
/// round trip between a click and a pty — a different product. Its one production
/// caller is [`Host::discover_for_the_gate`](super::Host::discover_for_the_gate),
/// and `tests/placement_reads_nothing.rs` asserts that placement's own bring-up
/// sequence never reaches it.
///
/// **Both readings, per C47.** The `codex` on this machine's PATH is a wrapper that
/// injects flags, and this is a measurement of *resolved configuration* — exactly
/// the class where #31 found the two disagreeing absolutely. So the probe runs once
/// through the name, reads the vendor binary out of the report's own
/// `runtime.provenance`, and runs again through that absolute path. What the gate
/// displays is the second reading; whether the two agreed is
/// [`HarnessReadiness::readings_agree`], which the operator is told about because
/// they are the only one who can do anything about a wrapper.
///
/// **Zero tokens.** `doctor` requests no completion, and its reachability probe is
/// a connection rather than a turn.
///
/// A machine with no codex answers [`HarnessReadiness::not_installed`] rather than
/// failing: not having a vendor installed is an ordinary state of an ordinary
/// machine, and the gate's job is to say so.
pub fn diagnose(at: &Installation<'_>) -> HarnessReadiness {
    let invoked: PathBuf =
        at.binary.map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(CODEX_SPEC.program.bin));

    let doctor = doctor_resolving_what_fleetor_writes();
    let Some(through_path) = run_json(&invoked, &doctor, at, None) else {
        return HarnessReadiness::not_installed(&CODEX_SPEC);
    };
    let through_path = match through_path {
        Ok(report) => report,
        Err(why) => return unreadable(&invoked, why),
    };

    // The vendor names its own executable, which is how the absolute path is
    // resolved without this code owning a PATH walker or a hard-coded prefix — and
    // how it keeps working on a machine whose `codex` is the real binary.
    let resolved = detail(&through_path, "runtime.provenance", "current executable")
        .map(PathBuf::from)
        .filter(|p| p != &invoked && p.is_file());

    // The authoritative reading is the vendor binary's where there is one, because
    // that is what a pane's process becomes. The wrapper's reading is kept only to
    // compare.
    let (reading, from) = match &resolved {
        Some(vendor) => match run_json(vendor, &doctor, at, None) {
            Some(Ok(report)) => (report, vendor.clone()),
            // A resolved binary that will not answer is not a reason to refuse the
            // machine: the name on PATH already answered, and that is what the
            // operator's shell would run too.
            _ => (through_path.clone(), invoked.clone()),
        },
        None => (through_path.clone(), invoked.clone()),
    };

    let posture = ResolvedPosture {
        filesystem: detail(&reading, "sandbox.helpers", "filesystem sandbox"),
        network: detail(&reading, "sandbox.helpers", "network sandbox"),
        approval: detail(&reading, "sandbox.helpers", "approval policy"),
        // The stamp on the document the three rows above were read out of, so the
        // gate can refuse a shape it has never seen rather than trust three
        // readings taken from it. A number in the report and a string here, per
        // `Posture::verified_against_schema`.
        schema: schema_version(&reading),
    };
    let provider = detail(&reading, "network.websocket_reachability", "provider name")
        .or_else(|| detail(&reading, "config.load", "model provider"));
    let login = login_state(&reading, provider.as_deref());
    let version = reading["codexVersion"].as_str().map(str::to_string);

    // Two readings agree when they agree about everything the gate shows. Not a
    // whole-document comparison: `doctor` stamps a generated-at time and a
    // per-invocation temporary path, so byte equality would report a disagreement
    // on every machine and mean nothing.
    let readings_agree = resolved.is_some()
        && login_state(&through_path, provider.as_deref()) == login
        && detail(&through_path, "sandbox.helpers", "filesystem sandbox") == posture.filesystem
        && detail(&through_path, "sandbox.helpers", "network sandbox") == posture.network
        && detail(&through_path, "sandbox.helpers", "approval policy") == posture.approval
        && detail(&through_path, "config.load", "model") == detail(&reading, "config.load", "model")
        && through_path["codexVersion"].as_str() == reading["codexVersion"].as_str()
        // A wrapper whose report is a different *shape* is the loudest possible
        // disagreement, and it would otherwise be invisible: every field read above
        // could match while the two documents mean different things by them.
        && schema_version(&through_path) == posture.schema;

    HarnessReadiness {
        harness: &CODEX_SPEC,
        invoked: invoked.display().to_string(),
        resolved,
        readings_agree,
        version,
        login,
        provider,
        models: offered_models(&CODEX_SPEC, CodexCli.ask_models(&from, at)),
        posture,
    }
}

/// The three shapes, read off the vendor's own `auth.credentials` check (C14).
///
/// **The order of the arms is the measurement.** Each shape has a distinct reading
/// on `codex-cli 0.153.4`, all three exercised by the vendor tier's
/// `the_operators_own_seat_authenticates_and_a_fenced_seat_holds_nothing_of_the_operators`:
///
///  - a subscription plan is `stored auth mode = chatgpt`;
///  - a stored key is `stored auth mode = api_key`;
///  - a named custom provider names the variable it authenticates through, as
///    `provider auth env var = "X (present)"`.
///
/// A provider whose variable is *missing* reads `"X (missing)"` and the check fails,
/// which is why the third arm tests for the presence suffix rather than for the key
/// being there at all — the difference between those two strings is the whole
/// refusal.
///
/// **Two further readings are folded into the three rather than becoming a fourth
/// shape.** An ambient `OPENAI_API_KEY`/`CODEX_API_KEY` with no stored file is an
/// API key (`auth env vars present`), and a provider that needs no credential at
/// all — measured: it reports *"OpenAI auth is not required for the active model
/// provider"* and passes — is a custom provider with no variable. Inventing a
/// fourth shape for either would put a word on the gate that the vendor never uses.
fn login_state(report: &serde_json::Value, provider: Option<&str>) -> LoginState {
    let check = &report["checks"]["auth.credentials"];
    let status = check["status"].as_str().unwrap_or_default();
    let summary = check["summary"].as_str().unwrap_or("the vendor reported no credential");
    let stored = detail(report, "auth.credentials", "stored auth mode");
    let env_var = detail(report, "auth.credentials", "provider auth env var");
    let ambient = detail(report, "auth.credentials", "auth env vars present");

    match stored.as_deref() {
        Some("chatgpt") => {
            return LoginState::LoggedIn(AccountShape::SubscriptionPlan {
                // Codex 0.153.4 reports the shape and not the tier; see the field's own
                // note. Read here so a release that starts naming one needs a line
                // rather than a redesign.
                plan: detail(report, "auth.credentials", "stored ChatGPT plan"),
            });
        }
        Some("api_key") => return LoginState::LoggedIn(AccountShape::ApiKey),
        _ => {}
    }
    if let Some(named) = env_var.as_deref().filter(|v| v.ends_with("(present)")) {
        let variable = named.trim_end_matches("(present)").trim().to_string();
        return LoginState::LoggedIn(AccountShape::CustomProvider {
            name: provider.unwrap_or("an unnamed provider").to_string(),
            env_var: Some(variable),
        });
    }
    // **The same reading, the other suffix** (#51). `"X (missing)"` is the refusal
    // the arm above tests the presence half of, and until this ticket the variable's
    // name was read and then dropped — so the gate refused the seat and could not
    // say what would fix it. It is carried rather than turned into a fifth state:
    // the seat is refused identically either way, and only the *next action*
    // differs, which is a login command in one case and no command at all in this
    // one (#29 — a named provider key has no ambient fallback).
    let provider_key =
        env_var.as_deref().and_then(|v| v.trim().strip_suffix("(missing)")).map(|v| ProviderKey {
            provider: provider.unwrap_or("an unnamed provider").to_string(),
            env_var: v.trim().to_string(),
        });
    if status == "fail" {
        return LoginState::NoCredential { summary: summary.to_string(), provider_key };
    }
    if ambient.as_deref().is_some_and(|v| !v.is_empty() && v != "none") {
        return LoginState::LoggedIn(AccountShape::ApiKey);
    }
    if status == "ok" {
        return LoginState::LoggedIn(AccountShape::CustomProvider {
            name: provider.unwrap_or("an unnamed provider").to_string(),
            env_var: None,
        });
    }
    LoginState::NoCredential { summary: summary.to_string(), provider_key }
}

/// The filter and the order, apart from the subprocess that fetches the document —
/// so the rule can be asserted on a machine with no codex on it.
fn listed_models(report: &serde_json::Value) -> Vec<ModelChoice> {
    let Some(models) = report["models"].as_array() else {
        return Vec::new();
    };
    let mut listed: Vec<(i64, ModelChoice)> = models
        .iter()
        .filter(|m| m["visibility"].as_str() != Some("hide"))
        .filter_map(|m| {
            let slug = m["slug"].as_str()?.to_string();
            let display_name = m["display_name"].as_str().unwrap_or(&slug).to_string();
            Some((m["priority"].as_i64().unwrap_or(i64::MAX), ModelChoice { slug, display_name }))
        })
        .collect();
    listed.sort_by_key(|(priority, _)| *priority);
    listed.into_iter().map(|(_, choice)| choice).collect()
}

/// One `codex` subcommand, its stdout parsed as JSON.
///
/// Three outcomes and they are three different facts: `None` is *no such binary*,
/// `Some(Err)` is *it ran and said something this cannot read*, `Some(Ok)` is a
/// report. Collapsing the first two would turn a machine with no codex on it into a
/// broken installation.
///
/// **The exit status is deliberately ignored.** `doctor` exits non-zero whenever any
/// check fails — an unreachable provider, an update warning — and every one of those
/// is a report worth reading. Gating on the status would discard exactly the reports
/// the gate exists to show.
fn run_json(
    binary: &Path,
    args: &[impl AsRef<std::ffi::OsStr> + std::fmt::Display],
    at: &Installation<'_>,
    limit: Option<std::time::Duration>,
) -> Option<Result<serde_json::Value, String>> {
    let mut command = std::process::Command::new(binary);
    command.args(args);
    if let Some(dir) = at.config_dir {
        command.env(CODEX_SPEC.config_dir.env_var, dir);
    }
    if let Some(home) = at.home {
        command.env("HOME", home);
    }
    if let Some(cwd) = at.cwd {
        command.current_dir(cwd);
    }
    if let Some(path) = at.path {
        command.env("PATH", path);
    }
    let ran = match limit {
        Some(limit) => output_within(&mut command, "", limit),
        None => command.output(),
    };
    let out = match ran {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(Err(format!("could not run `{}`: {e}", binary.display()))),
    };
    Some(serde_json::from_slice(&out.stdout).map_err(|e| {
        let said = String::from_utf8_lossy(&out.stderr);
        let argv = args.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        format!(
            "`{} {argv}` did not emit JSON ({e}){}",
            binary.display(),
            match said.trim() {
                "" => String::new(),
                text => format!(": {}", text.lines().next().unwrap_or(text)),
            }
        )
    }))
}

/// The report's own schema stamp, as a string.
///
/// **Read through both spellings on purpose.** `0.153.4` emits `"schemaVersion": 1`
/// as a JSON number; a vendor that starts emitting `"1"` or `"2.0"` has not changed
/// its schema by doing so, and a reader that saw only one spelling would report a
/// schema change that had not happened — refusing every fleet, at the gate, for a
/// quoting difference. `None` is a report with no stamp at all, which is itself a
/// shape this arc did not measure and is refused as such.
fn schema_version(report: &serde_json::Value) -> Option<String> {
    match &report["schemaVersion"] {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// One `details` field off one check, or `None` — the shape of every reading above.
fn detail(report: &serde_json::Value, check: &str, field: &str) -> Option<String> {
    report["checks"][check]["details"][field].as_str().map(str::to_string)
}

/// A probe that ran and could not be read — not a refusal, for the reason
/// [`LoginState::Unreadable`] gives.
fn unreadable(invoked: &Path, why: String) -> HarnessReadiness {
    HarnessReadiness {
        invoked: invoked.display().to_string(),
        login: LoginState::Unreadable { why },
        ..HarnessReadiness::not_installed(&CODEX_SPEC)
    }
}

// --- checkpoints 4, 6 and 14, directly ------------------------------------------

// --- the usage reader: the vendor's own number, joined out of its own files ------

/// **Codex's answer to [`Harness::read_usage`](super::harness::Harness::read_usage)**
/// (#41, closing C12's spike through C61): the per-turn `token_usage_record`
/// the vendor wrote into its own rollout, and the `model_context_window` the
/// vendor reported for that same turn.
///
/// **This is not the estimate C24 and M22 refuse.** Those refuse a figure
/// synthesized from the prompt fleetor assembled. Both numbers here were
/// written to disk by codex about its own turn, which is the same class of act
/// as reading `thread_items` for the transcript — and #38 spent the one
/// authorised turn establishing exactly that.
///
/// **The join, and why it is a join.** C61 measured that the thread store
/// checkpoint 13 names holds *no* usage field — not a column, not inside any
/// `item_json`, and not under any of the seven `CREATE TABLE`/`ALTER TABLE`
/// statements this build ships. The number lives in a rollout JSONL somewhere
/// under `sessions/<yyyy>/<mm>/<dd>/`, and `state_5.sqlite`'s `threads` row
/// carries the absolute `rollout_path` to it. So the vendor is asked which file
/// to read rather than the directory layout being reconstructed from a date.
/// The database is opened **read-only**: this module's observer-only promise is
/// a flag here, not a claim.
///
/// **What is deliberately not read, and it is the trap.** `threads.tokens_used`
/// sits in the very row this reads `rollout_path` out of, and it is a *running
/// total for the thread* — after enough turns it exceeds the window while the
/// pane's actual context is small. A running total standing in for occupancy is
/// the number that looks right and is wrong, so the numerator comes from the
/// per-turn record and `tokens_used` is never touched. `thread_token_usage`,
/// the same quantity inside the rollout, is refused for the same reason.
///
/// **This reads a live file, and the archive will not contain it** (#41, C66).
/// C54's harvest takes checkpoint 13's transcript — the thread store — by
/// `VACUUM INTO`, and the rollout JSONL is a different file it does not walk.
/// Extending the harvest to take a second file per harness is a change to
/// checkpoint 13's contract with its own conformance obligations, and it belongs
/// to the harvest's ticket rather than being smuggled in behind a gauge. The
/// consequence is stated rather than discovered: **an archived codex run carries
/// its transcript without its per-turn usage**, so a reader of one cold has
/// the turns and not the accounting. `state_5.sqlite` happens to travel already,
/// because the walk filters by extension — but it carries only the thread's
/// running total, which is the one figure this function refuses to use.
///
/// **Believed, not verified** (`docs/notes/codex-usage-notes.md`). The one
/// measured turn had `cached_input_tokens = 0`, so whether codex's
/// `input_tokens` is inclusive of cached input is unmeasured. `total_tokens` is
/// taken verbatim because it is the field the vendor itself printed as "tokens
/// used" and stored in `threads.tokens_used`; a hand-rolled sum over the six
/// usage fields would be this module asserting an accounting model the vendor
/// never stated, which is nearer to reconstruction than to reading. If a codex
/// pane's gauge is ever seen to *drop* across a turn the way Claude Code's
/// `input_tokens` alone did, that is the measurement to redo.
fn rollout_usage(
    state_db: &Path,
    model_catalog: &Path,
) -> Option<crate::context_gauge::UsageReading> {
    let rollout = std::fs::read_to_string(latest_rollout(state_db)?).ok()?;
    Some(crate::context_gauge::UsageReading {
        used_tokens: last_turn_total_tokens(&rollout)?,
        window_tokens: reported_context_window(&rollout)
            .or_else(|| catalog_context_window(model_catalog)),
    })
}

/// Every thread's `tokens_used`, read-only.
fn thread_spend(state_db: &Path) -> Result<SpendLedger, SpendGap> {
    if !state_db.is_file() {
        return Err(SpendGap::Unavailable("this seat wrote no thread store".into()));
    }
    let unreadable = |e: rusqlite::Error| SpendGap::Unreadable(e.to_string());
    let conn = rusqlite::Connection::open_with_flags(
        state_db,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(unreadable)?;
    let mut stmt = conn.prepare("SELECT id, tokens_used FROM threads").map_err(unreadable)?;
    let rows = stmt
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))
        .map_err(unreadable)?;
    let mut sessions = Vec::new();
    for row in rows {
        let (id, used) = row.map_err(unreadable)?;
        sessions.push(SessionSpend {
            id,
            usd: None,
            note: None,
            tokens: Tokens { total: used.max(0) as u64, ..Tokens::default() },
            compactions: 0,
        });
    }
    if sessions.is_empty() {
        return Err(SpendGap::Unavailable("this seat opened no thread".into()));
    }
    Ok(SpendLedger {
        unit: "tokens used (vendor)",
        priced: false,
        note: Some("counts re-sent context on every call"),
        sessions,
    })
}

/// The rollout the vendor last wrote to, out of the paths its own state database
/// names. Most-recently-modified wins, for the same reason
/// [`latest_transcript`] picks that way: a `/clear` may open a second thread in
/// a pane's home and the ordering columns that would say which is current are
/// not among the ones C61 measured. Only `rollout_path` is — so only
/// `rollout_path` is read.
fn latest_rollout(state_db: &Path) -> Option<PathBuf> {
    rollouts(state_db)
        .ok()?
        .into_iter()
        .filter(|p| p.is_file())
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

/// Every thread's rollout, subagents' included.
fn rollouts(state_db: &Path) -> rusqlite::Result<Vec<PathBuf>> {
    let conn = rusqlite::Connection::open_with_flags(
        state_db,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mut stmt = conn.prepare("SELECT rollout_path FROM threads")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    Ok(rows.filter_map(Result::ok).map(PathBuf::from).collect())
}

/// Every response a rollout recorded since `since_ms`, once by its id. The running
/// totals beside them restart when codex compacts, so they are not read.
fn responses_since(state_db: &Path, since_ms: i64) -> Result<TokenCount, SpendGap> {
    if !state_db.is_file() {
        return Err(SpendGap::Unavailable("this seat wrote no thread store".into()));
    }
    let files = rollouts(state_db).map_err(|e| SpendGap::Unreadable(e.to_string()))?;
    let mut count = TokenCount::default();
    let mut seen = std::collections::HashSet::new();
    for file in files.iter().filter(|f| f.is_file() && touched_since(f, since_ms)) {
        let text = std::fs::read_to_string(file)
            .map_err(|e| SpendGap::Unreadable(format!("{}: {e}", file.display())))?;
        for line in text.lines().filter(|l| l.contains("\"token_usage_record\"")) {
            let Ok(entry) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            let at = entry["timestamp"].as_str().and_then(super::claude_code::iso_ms);
            if entry["type"] != "token_usage_record" || at.is_none_or(|at| at < since_ms) {
                continue;
            }
            if let Some(id) = entry["payload"]["response_id"].as_str() {
                if !seen.insert(id.to_string()) {
                    continue;
                }
            }
            let n = |k: &str| entry["payload"]["usage"][k].as_u64().unwrap_or(0);
            let cached = n("cached_input_tokens");
            count += TokenCount {
                input: n("input_tokens").saturating_sub(cached),
                cached,
                output: n("output_tokens"),
            };
        }
    }
    Ok(count)
}

/// The plan windows codex last reported to this pane: the newest rollout's last
/// `rate_limits`, written on every `token_count` event (codex-cli 0.167.0).
pub(crate) fn plan_usage(config_dir: &Path) -> Option<crate::plan_usage::PlanUsage> {
    let rollout = std::fs::read_to_string(latest_rollout(&config_dir.join(STATE_DB))?).ok()?;
    plan_usage_in(&rollout)
}

fn plan_usage_in(rollout: &str) -> Option<crate::plan_usage::PlanUsage> {
    use crate::plan_usage::{PlanUsage, PlanWindow};
    rollout.lines().rev().find_map(|line| {
        if !line.contains("\"rate_limits\"") {
            return None;
        }
        let entry: serde_json::Value = serde_json::from_str(line).ok()?;
        let limits = entry.pointer("/payload/rate_limits")?;
        let window = |key: &str| {
            let w = limits.get(key)?;
            let minutes = w.get("window_minutes")?.as_u64()?;
            Some(PlanWindow {
                label: if minutes == 300 {
                    "5 h".into()
                } else if minutes == 10080 {
                    "week".into()
                } else {
                    format!("{minutes} min")
                },
                used_percent: w.get("used_percent")?.as_f64()?,
                resets_at_ms: w.get("resets_at").and_then(|v| v.as_i64()).map(|s| s * 1000),
            })
        };
        Some(PlanUsage {
            harness: "codex".into(),
            plan: limits.get("plan_type").and_then(|v| v.as_str()).map(str::to_string),
            windows: ["primary", "secondary"].iter().filter_map(|k| window(k)).collect(),
            reached: limits.get("rate_limit_reached_type").is_some_and(|v| !v.is_null()),
        })
    })
}

/// The last model call's `total_tokens`, scanning from the end — the record's
/// own `usage`, which is one call's prompt plus its reply.
///
/// **Never `turn_token_usage`.** It is a running sum over every call in the turn,
/// and each call re-sends the context: measured on 437 records, it equals `usage`
/// on a turn's first call and the sum of the calls after that, so a 12-call turn
/// read 178,781 where the context held 18,294. `thread_token_usage` accumulates
/// further still.
fn last_turn_total_tokens(rollout: &str) -> Option<u32> {
    rollout.lines().rev().find_map(|line| {
        let entry: serde_json::Value = serde_json::from_str(line).ok()?;
        if entry.get("type")?.as_str()? != "token_usage_record" {
            return None;
        }
        let payload = entry.get("payload")?;
        Some(payload.get("usage")?.get("total_tokens")?.as_u64()? as u32)
    })
}

/// The window **codex told its own pane about**, off the last `token_count`
/// event — `payload.info.model_context_window`.
///
/// This is what the rail divides by, and C61 is why: the catalog publishes
/// 1048576 and this reports 996147 for the same model in the same run. The
/// operator can see the vendor's own percentage; a rail computed against the
/// other figure disagrees with it by 5% and is therefore wrong on screen even
/// though every number in it is real.
fn reported_context_window(rollout: &str) -> Option<u32> {
    rollout.lines().rev().find_map(|line| {
        let entry: serde_json::Value = serde_json::from_str(line).ok()?;
        if entry.get("type")?.as_str()? != "event_msg" {
            return None;
        }
        let payload = entry.get("payload")?;
        if payload.get("type")?.as_str()? != "token_count" {
            return None;
        }
        Some(payload.get("info")?.get("model_context_window")?.as_u64()? as u32)
    })
}

/// The fallback: the window the harness's **own published catalog** states, out
/// of the `models.json` the pane's `model_catalog_json` points at — never a
/// fleetor constant, which is the acceptance criterion this satisfies.
///
/// **Unanimity or nothing.** [`TranscriptSource`] does not carry which model the
/// seat runs, so a catalog whose entries disagree cannot be resolved to this
/// pane's window and this answers `None`. A catalog that publishes one window
/// for every model it offers publishes this pane's window whatever it runs —
/// which is what C61 observed across all three of the operator's models — and
/// that is the only case this returns a number in. Guessing an entry would be
/// the number that looks right and is wrong.
///
/// **Believed, not verified.** The field name is C61's; the enclosing shape —
/// a top-level `models` array of objects — is inferred from the fixtures in
/// `placement::codex`, not measured character-for-character against a real
/// catalog. It fails safe in either direction: a shape this does not recognize
/// yields `None`, which is `unavailable`, never a wrong denominator. It is also
/// a fallback for a case not yet observed to occur, since the measured run wrote
/// `token_count` one line after `token_usage_record`.
fn catalog_context_window(model_catalog: &Path) -> Option<u32> {
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(model_catalog).ok()?).ok()?;
    let mut agreed: Option<u32> = None;
    for model in doc.get("models")?.as_array()? {
        let window = model.get("context_window")?.as_u64()? as u32;
        match agreed {
            None => agreed = Some(window),
            Some(seen) if seen == window => {}
            Some(_) => return None,
        }
    }
    agreed
}

/// **Codex's own tests, not a conformance pass** (C25).
///
/// The conformance suite is one pass per *registered* harness and codex is not
/// registered — #33 is the single moment it joins the registry, because a
/// half-implemented harness that compiles quietly is the failure story 55 names
/// and registering early turns the suite red between phase-2 tickets. So this
/// checkpoint lands with a direct test of its own, which is the pattern every
/// phase-2 ticket follows.
///
/// **Nothing here touches the operator's real `~/.codex`.** Every test fabricates
/// an operator installation under a scratch root and hands its path down on
/// [`Seed::operator_home`] — which is possible at all because that value arrives
/// from [`Host`](crate::placement::Host) rather than being read from the process,
/// and is the mechanism half of "the operator's installation is never written
/// to". [`the_operators_installation_is_never_written_to`] is the assertion half.
#[cfg(test)]
mod tests {

    #[test]
    fn plan_usage_reads_the_last_rate_limits_event() {
        let older = r#"{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":1.0,"window_minutes":300,"resets_at":10},"secondary":null,"plan_type":"team","rate_limit_reached_type":null}}}"#;
        let newer = r#"{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":42.5,"window_minutes":300,"resets_at":1000},"secondary":{"used_percent":7.0,"window_minutes":10080,"resets_at":2000},"plan_type":"team","rate_limit_reached_type":null}}}"#;
        let u = plan_usage_in(&format!("{older}\n{{\"type\":\"other\"}}\n{newer}\n"))
            .expect("a reading");
        assert_eq!(u.plan.as_deref(), Some("team"));
        assert_eq!(u.windows.len(), 2);
        assert_eq!((u.windows[0].label.as_str(), u.windows[0].used_percent), ("5 h", 42.5));
        assert_eq!(u.windows[0].resets_at_ms, Some(1_000_000));
        assert_eq!(u.windows[1].label, "week");
        assert!(!u.reached);
        let at_limit = newer
            .replace("\"rate_limit_reached_type\":null", "\"rate_limit_reached_type\":\"primary\"");
        assert!(plan_usage_in(&at_limit).expect("a reading").reached);
        assert!(plan_usage_in("{\"type\":\"other\"}").is_none());
    }
    use super::*;
    use crate::placement::harness::registered;

    /// What a pane is briefed with when a test is not about the brief. Short and
    /// recognisable rather than a rendered `worker.md` — the tests that care that
    /// it is the *real* brief render one and say so.
    const A_BRIEF: &str = "SENTINEL-BRIEF\nYou are a fleetor worker pane.";

    /// One fabricated machine: an operator installation, a pane's config dir, and
    /// a pane cwd, all under one scratch root that is removed on drop.
    struct Machine {
        root: PathBuf,
    }

    impl Machine {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "fleetor-codex-{name}-{}-{:?}",
                fleetor_core::time::now_ms(),
                std::thread::current().id()
            ));
            std::fs::create_dir_all(root.join("operator").join(OPERATOR_DIR)).expect("operator");
            std::fs::create_dir_all(root.join("work")).expect("cwd");
            Self { root }
        }

        fn operator_home(&self) -> PathBuf {
            self.root.join("operator")
        }

        fn operator_dir(&self) -> PathBuf {
            self.operator_home().join(OPERATOR_DIR)
        }

        /// Write one file into the fabricated operator installation.
        fn operator_file(&self, rel: &str, body: &str) -> PathBuf {
            let at = self.operator_dir().join(rel);
            std::fs::create_dir_all(at.parent().expect("a parent")).expect("operator subdir");
            std::fs::write(&at, body).expect("operator file");
            at
        }

        fn pane_dir(&self, name: &str) -> PathBuf {
            self.root.join("panes").join(name)
        }

        fn cwd(&self) -> PathBuf {
            self.root.join("work")
        }

        /// Seed one pane the way `place` does.
        fn seed(&self, pane: &str) -> Result<PathBuf, String> {
            self.seed_at(pane, &self.cwd())
        }

        /// The Activity feed lines one ordinary (fenced) seat's seeding produced.
        fn notices(&self, pane: &str) -> Vec<(NoticeLevel, String)> {
            let dir = self.pane_dir(pane);
            let home = self.operator_home();
            codex()
                .seed_config_dir(&Seed::new(&dir, &self.cwd(), Some(&home)).with_brief(A_BRIEF))
                .expect("seed")
        }

        /// The same, for the operator's own seat.
        fn notices_for_the_operator(&self, pane: &str) -> Vec<(NoticeLevel, String)> {
            let dir = self.pane_dir(pane);
            let home = self.operator_home();
            codex()
                .seed_config_dir(
                    &Seed::new(&dir, &self.cwd(), Some(&home))
                        .with_brief(A_BRIEF)
                        .for_the_operator(),
                )
                .expect("seed")
        }

        /// Seed one pane as the operator's own — the orchestrator's arm.
        fn seed_for_the_operator(&self, pane: &str) -> Result<PathBuf, String> {
            self.notices_for_the_operator(pane);
            Ok(self.pane_dir(pane))
        }

        fn seed_at(&self, pane: &str, cwd: &Path) -> Result<PathBuf, String> {
            self.seed_briefed(pane, cwd, A_BRIEF)
        }

        /// Seed one pane whose cwd is told which repository it belongs to (#30).
        ///
        /// The fabricated half of checkpoint 14's second key: it reaches the
        /// two-candidate branch without building a repository, so the tests that
        /// are about *what is written* stay separate from the one that is about
        /// *where the path comes from*.
        fn seed_in(&self, pane: &str, cwd: &Path, repo: &Path) -> Result<PathBuf, String> {
            let dir = self.pane_dir(pane);
            let home = self.operator_home();
            codex().seed_config_dir(
                &Seed::new(&dir, cwd, Some(&home)).in_repository(repo).with_brief(A_BRIEF),
            )?;
            Ok(dir)
        }

        /// The same seeding, with this pane's brief spelled out — the seam #27
        /// added, and the reason every other test here can stay about the
        /// snapshot: a codex seed with no brief is refused, so the brief is
        /// stated once here rather than at fourteen call sites.
        fn seed_briefed(&self, pane: &str, cwd: &Path, brief: &str) -> Result<PathBuf, String> {
            let dir = self.pane_dir(pane);
            let home = self.operator_home();
            codex().seed_config_dir(&Seed::new(&dir, cwd, Some(&home)).with_brief(brief))?;
            Ok(dir)
        }

        /// The pane's installed brief.
        fn brief(&self, pane: &str) -> String {
            std::fs::read_to_string(self.pane_dir(pane).join(BRIEF_FILE))
                .expect("the pane's brief file")
        }

        /// The seeded `config.toml`, parsed.
        fn seeded(&self, pane: &str) -> DocumentMut {
            std::fs::read_to_string(self.pane_dir(pane).join(CONFIG_FILE))
                .expect("the seed file")
                .parse()
                .expect("the seeded config is valid TOML")
        }
    }

    impl Drop for Machine {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.root).ok();
        }
    }

    /// One git command in `dir`, with identity, signing and hooks pinned per
    /// command so a result never depends on the machine's own git configuration.
    fn git_in(dir: &Path, args: &[&str]) {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.email=scratch@fleetor.test"])
            .args(["-c", "user.name=Scratch"])
            .args(["-c", "commit.gpgsign=false"])
            .args(["-c", "core.hooksPath=/dev/null"])
            .args(args)
            .output()
            .expect("git must be on PATH for these tests");
        assert!(
            output.status.success(),
            "git {args:?} in {} failed: {}",
            dir.display(),
            String::from_utf8_lossy(&output.stderr),
        );
    }

    /// A real repository with one commit — what `git worktree add` needs before it
    /// will succeed.
    ///
    /// **Real rather than fabricated**, because the fact under test is what git
    /// itself reports for `--git-common-dir` inside a *linked worktree*, and a
    /// hand-built `.git` would be a test of this file's idea of a worktree.
    fn init_repo(dir: &Path) {
        std::fs::create_dir_all(dir).expect("a repository root");
        std::fs::write(dir.join("README.md"), "scratch\n").expect("something to commit");
        git_in(dir, &["init", "-q", "-b", "main"]);
        git_in(dir, &["add", "-A"]);
        git_in(dir, &["commit", "-q", "-m", "first"]);
    }

    /// Every file under `at`, by relative path, with its bytes — the handle a test
    /// needs to say "this directory did not change".
    fn contents(at: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut found = BTreeMap::new();
        fn walk(at: &Path, prefix: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
            let Ok(entries) = std::fs::read_dir(at) else { return };
            for entry in entries.flatten() {
                let path = entry.path();
                let rel = path.strip_prefix(prefix).expect("under the prefix");
                if path.is_dir() {
                    into.insert(format!("{}/", rel.display()), Vec::new());
                    walk(&path, prefix, into);
                } else {
                    into.insert(
                        rel.display().to_string(),
                        std::fs::read(&path).unwrap_or_default(),
                    );
                }
            }
        }
        walk(at, at, &mut found);
        found
    }

    /// Every string value in a document, keyed by its dotted path.
    fn strings(doc: &DocumentMut) -> BTreeMap<String, String> {
        fn walk(item: &Item, at: &mut String, into: &mut BTreeMap<String, String>) {
            match item {
                Item::Value(Value::String(s)) => {
                    into.insert(at.clone(), s.value().to_string());
                }
                Item::Value(Value::InlineTable(t)) => {
                    for (key, value) in t.iter() {
                        descend(at, key, |at| {
                            walk(&Item::Value(value.clone()), at, into);
                        });
                    }
                }
                Item::Table(t) => {
                    for (key, child) in t.iter() {
                        descend(at, key, |at| walk(child, at, into));
                    }
                }
                _ => {}
            }
        }
        let mut found = BTreeMap::new();
        walk(doc.as_item(), &mut String::new(), &mut found);
        found
    }

    /// The operator's real installation, spelled the way it actually is on the
    /// machine this was written on — every arm below seeds from a fabricated copy
    /// of this, never from `~/.codex` itself.
    const OPERATOR_CONFIG: &str = r#"
model = "operator-model"
model_provider = "gateway"
model_catalog_json = "~/.codex/models.json"
notify = "~/bin/tell-me.sh"

[projects."/Users/operator/harness"]
trust_level = "trusted"

[model_providers.gateway]
name = "gateway"
base_url = "https://gateway.operator.invalid/"
wire_api = "responses"
experimental_bearer_token = "sk-OPERATORS-OWN-KEY"
env_key = "OPERATORS_SHELL_KEY"

[mcp_servers.notes]
command = "note-server"
args = ["--root", "~/notes"]
"#;

    /// A fabricated operator installation carrying everything the snapshot has an
    /// opinion about: preferences, the catalog, skills, and the three things that
    /// must not travel.
    fn a_full_installation(machine: &Machine) {
        machine.operator_file(CONFIG_FILE, OPERATOR_CONFIG);
        machine.operator_file("models.json", r#"{"models":[{"id":"operator-model"}]}"#);
        machine.operator_file("skills/reviewing/SKILL.md", "how this operator reviews");
        machine.operator_file("prompts/handoff.md", "the operator's own prompt");
        // The three that must not.
        machine.operator_file("auth.json", r#"{"OPENAI_API_KEY":"sk-OPERATORS-OWN-KEY"}"#);
        machine.operator_file("thread_history_1.sqlite", "SQLite format 3\u{0}");
        machine.operator_file("packages/standalone/current/bin/codex", "a 275 MB binary");
    }

    /// **The pin that says "not yet", and #33 established exactly what "yet"
    /// costs** (C25, C53).
    ///
    /// Through #26–#32 this held phase 1's exit condition as a standing invariant
    /// so that registration would be a real test of the seam rather than a
    /// formality. It was: #33 flipped the registry to two, ran the suite over both
    /// harnesses, and the flip surfaced six checkpoint assertions shaped around
    /// the one harness they were written against — every one of them reshaped and
    /// landed — plus one that is not a reshape. Checkpoint 13 refused a harness
    /// whose transcript is a live database, because the harvest took transcripts
    /// with a plain rename and a WAL database is `db` + `-wal` + `-shm`: renaming
    /// the `.sqlite` alone leaves committed transactions behind. That refusal was
    /// correct and the mechanism was #39's, so the flip was reverted and this pin
    /// stayed.
    ///
    /// **#39 landed it, and the thing C53 recorded as not established now is**
    /// (C54): the harvest reads a `Transport` and takes this harness's transcript
    /// with `VACUUM INTO`, the flip was made a second time, and checkpoint 13
    /// passed for codex along with the other thirteen. What is left is the two
    /// lines — `harness::REGISTERED` and this test — and nothing in front of
    /// them.
    #[test]
    fn codex_is_registered_beside_the_others() {
        assert_eq!(registered().len(), 3);
        assert!(
            registered().iter().any(|h| h.spec().name == CODEX_SPEC.name),
            "codex is registered — the pin is inverted rather than deleted, so a later \
             ticket that drops codex back out of the registry fails here rather than \
             quietly shrinking the suite to one pass",
        );
        assert!(
            registered().iter().any(|h| h.spec().name == "claude-code"),
            "and Claude Code stays — a suite that swapped one sole harness for another \
             would be a description again rather than a suite",
        );
        assert_eq!(codex().spec(), &CODEX_SPEC);
    }

    #[test]
    fn the_snapshot_carries_the_preferences_and_leaves_the_credential_behind() {
        // Checkpoint 6: a layered snapshot of the operator's own, minus the two
        // things C9 says a worker never holds — the credential file and the
        // provider's bearer token — and minus the state stores whose per-pane
        // freshness is the whole secondary reason for a private CODEX_HOME.
        let machine = Machine::new("snapshot");
        a_full_installation(&machine);
        let dir = machine.seed("worker-1").expect("seed");

        assert!(dir.join("models.json").is_file(), "the model catalog travels");
        assert!(dir.join("skills/reviewing/SKILL.md").is_file(), "skills travel");
        assert!(dir.join("prompts/handoff.md").is_file(), "custom prompts travel");

        let seeded = machine.seeded("worker-1");
        assert_eq!(
            seeded["mcp_servers"]["notes"]["command"].as_str(),
            Some("note-server"),
            "MCP settings travel — they live in the same document",
        );
        assert_eq!(
            seeded["model"].as_str(),
            Some("operator-model"),
            "preference-bearing config travels",
        );

        assert!(!dir.join("auth.json").exists(), "the operator's credential file does not");
        assert!(!dir.join("thread_history_1.sqlite").exists(), "nor a WAL-mode state store");
        assert!(!dir.join("packages").exists(), "nor 275 MB of vendor binaries");

        let provider = &seeded["model_providers"]["gateway"];
        assert_eq!(provider["base_url"].as_str(), Some("https://gateway.operator.invalid/"));
        assert!(provider.get("experimental_bearer_token").is_none(), "the bearer token is struck");
        assert!(provider.get("env_key").is_none(), "and so is the pointer at the operator's shell");

        for (rel, bytes) in contents(&dir) {
            let text = String::from_utf8_lossy(&bytes);
            assert!(
                !text.contains("sk-OPERATORS-OWN-KEY"),
                "the operator's key reached the pane through {rel}",
            );
        }
    }

    #[test]
    fn the_operators_own_seat_carries_the_login_a_fenced_seat_is_denied() {
        // **The asymmetry the arc applies at every layer, at the snapshot** (#44,
        // C9, C43). One installation, two seats, and the difference between them
        // is `Seed::operators_own_seat` and nothing else:
        //
        //  - the orchestrator is the operator's own pane on their own login, which
        //    is the entire point of the seat (D-030, D-052, C9, C15) — and a codex
        //    login lives *inside* the directory this module replaces (C6), so a
        //    seat that does not carry it in has none at all;
        //  - the worker is unchanged, and the test above is what says so: it scans
        //    every byte under the pane directory for the operator's key.
        let machine = Machine::new("seat-credential");
        a_full_installation(&machine);
        let worker = machine.seed("worker-1").expect("seed");
        let orch = machine.seed_for_the_operator("orch").expect("seed");

        assert_eq!(
            std::fs::read_to_string(orch.join("auth.json")).ok().as_deref(),
            Some(r#"{"OPENAI_API_KEY":"sk-OPERATORS-OWN-KEY"}"#),
            "the operator's own pane arrived with no login, which is what #44 is",
        );
        assert!(
            !worker.join("auth.json").exists(),
            "a fenced pane holds the fleet's credential and never the operator's (D-062)",
        );

        // The inherited provider keeps the credential that makes it usable — the
        // third auth shape C14 names, and the operator's own installation is that
        // shape (a third-party endpoint with its own bearer token).
        let inherited = machine.seeded("orch");
        let provider = &inherited["model_providers"]["gateway"];
        assert_eq!(
            provider["experimental_bearer_token"].as_str(),
            Some("sk-OPERATORS-OWN-KEY"),
            "the orchestrator's inherited provider was struck of the key it authenticates with",
        );
        assert_eq!(
            provider["env_key"].as_str(),
            Some("OPERATORS_SHELL_KEY"),
            "and of the variable the operator's own shell exports it in — that seat is not \
             scrubbed, so the name still resolves there",
        );
        assert_eq!(
            inherited["model_provider"].as_str(),
            Some("gateway"),
            "the orchestrator inherits and displays its provider; there is no picker (C2, C9)",
        );
    }

    #[test]
    fn no_seeded_value_resolves_against_the_panes_private_home() {
        // **The measured trap** (C6). `model_catalog_json = "~/.codex/models.json"`
        // is the operator's real value, and a `~` resolves against the *pane's*
        // private HOME at spawn: the pane dies with a configuration-load error
        // naming a file inside a home that has no `.codex` in it. Reproduced
        // against the real binary in `tests/vendor_binary_tier.rs`.
        let machine = Machine::new("tilde");
        a_full_installation(&machine);
        let dir = machine.seed("worker-1").expect("seed");
        let seeded = machine.seeded("worker-1");

        for (key, value) in strings(&seeded) {
            assert!(
                value != "~" && !value.starts_with("~/"),
                "the seeded configuration carries {key} = {value:?}, which resolves against \
                 the pane's private HOME",
            );
        }

        // The catalog was carried in, so the value names the pane's own copy —
        // which is how "never written back" survives a vendor that writes through
        // one of its own configured paths.
        assert_eq!(
            seeded["model_catalog_json"].as_str(),
            Some(dir.join("models.json").to_string_lossy().as_ref()),
        );
        // A tilde pointing outside the installation is expanded against the
        // operator's real HOME instead. It is a read the vendor was always going
        // to do, and an absolute path is the only spelling that cannot resolve
        // against the pane's home.
        assert_eq!(
            seeded["notify"].as_str(),
            Some(machine.operator_home().join("bin/tell-me.sh").to_string_lossy().as_ref()),
        );
        // Nested values too — an argument vector inside an MCP server entry is
        // exactly the place a rewrite that only walks the top level would miss.
        assert_eq!(
            seeded["mcp_servers"]["notes"]["args"][1].as_str(),
            Some(machine.operator_home().join("notes").to_string_lossy().as_ref()),
        );
    }

    #[test]
    fn a_home_relative_path_is_refused_rather_than_installed() {
        // The guard is not the same promise as the test above it. That one says
        // the seed produced today was clean; this says an unclean one is never
        // installed — and the file that was already there survives the refusal,
        // because the rename is the last thing that happens.
        let machine = Machine::new("refusal");
        a_full_installation(&machine);
        let dir = machine.seed("worker-1").expect("the first seed");
        let installed = dir.join(CONFIG_FILE);
        let good = std::fs::read_to_string(&installed).expect("the installed seed");

        // A tilde arrives in the merge base — which is where one can still arrive,
        // since the pane's own vendor writes to this file.
        std::fs::write(&installed, format!("{good}\nmodel_instructions_file = \"~/brief.md\"\n"))
            .expect("the pane's vendor wrote to its own config");
        let refused = machine.seed("worker-1").expect_err("a tilde must refuse");
        assert!(
            refused.contains("model_instructions_file"),
            "the refusal names the key: {refused}"
        );
        assert!(refused.contains("private HOME"), "and says why: {refused}");
        assert!(
            std::fs::read_to_string(&installed).expect("still there").contains("~/brief.md"),
            "a refused seed installs nothing, so what was there is what is there",
        );
    }

    /// Checkpoint 15's reader and its presence check agree on one thread, and a
    /// thread the store never held is absent (R19). The store is fabricated with
    /// the two columns both read, not produced by a vendor binary.
    #[test]
    fn codexs_presence_check_finds_the_thread_its_reader_names_and_no_other() {
        let seat = std::env::temp_dir()
            .join(format!("fleetor-codex-has-session-{}", fleetor_core::time::now_ms()));
        std::fs::create_dir_all(&seat).expect("scratch seat");
        let conn = rusqlite::Connection::open(seat.join("thread_history_1.sqlite")).unwrap();
        conn.execute(
            "CREATE TABLE thread_items (thread_id TEXT, created_at_ms INTEGER, item_json TEXT)",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO thread_items VALUES ('thread-old', 1, '{}')", []).unwrap();
        conn.execute("INSERT INTO thread_items VALUES ('thread-new', 2, '{}')", []).unwrap();
        drop(conn);

        let codex =
            crate::placement::harness::by_name(CODEX_SPEC.name).expect("codex is registered");
        let id = codex.session_id(&seat).expect("the reader names the newest thread");
        assert_eq!(id, "thread-new");
        assert!(codex.has_session(&seat, &id));
        assert!(codex.has_session(&seat, "thread-old"), "an older thread is still present");
        assert!(!codex.has_session(&seat, "thread-gone"));
        assert!(!codex.has_session(&seat.join("nowhere"), &id), "a missing seat holds nothing");
        let _ = std::fs::remove_dir_all(&seat);
    }

    #[test]
    fn the_operators_installation_is_never_written_to() {
        // Checkpoint 6's promise, asserted by mechanism and by observation. The
        // mechanism is that seeding is handed `Seed::operator_home` as a value, so
        // a test can point it at a fabricated installation and the code has no
        // other way to find one — there is no `std::env::var("HOME")` in this
        // module. The observation is that four panes' worth of seeding leaves that
        // installation byte for byte identical.
        let machine = Machine::new("read-only");
        a_full_installation(&machine);
        let before = contents(&machine.operator_dir());
        assert!(!before.is_empty(), "the fabricated installation has something in it");

        for slot in 1..=4 {
            machine.seed(&format!("worker-{slot}")).expect("seed");
        }
        // **And the seat that carries the operator's login** (#44, C43). That seat
        // copies `auth.json` *in*, which is the one arm of this module that touches
        // a credential file at all — so it is the arm most able to turn C6's
        // one-way snapshot into a two-way one without anyone noticing.
        machine.seed_for_the_operator("orch").expect("seed");
        assert_eq!(
            before,
            contents(&machine.operator_dir()),
            "seeding wrote into the operator's own installation",
        );
    }

    #[test]
    fn a_config_dir_swapped_for_a_link_is_refused_and_its_target_untouched() {
        let machine = Machine::new("swapped-link");
        a_full_installation(&machine);
        let victim = machine.root.join("victim");
        std::fs::create_dir_all(&victim).expect("victim");
        std::fs::write(victim.join("auth.json"), "SECRET-LOGIN").expect("auth");
        std::fs::write(victim.join("config.toml"), "model = \"mine\"\n").expect("config");
        let before = contents(&victim);
        let pane = machine.pane_dir("worker-1");
        std::fs::create_dir_all(pane.parent().expect("parent")).expect("panes");
        std::os::unix::fs::symlink(&victim, &pane).expect("link");

        let refused = machine.seed("worker-1").expect_err("a linked config dir is refused");
        assert!(refused.contains("refusing"), "{refused}");
        assert_eq!(before, contents(&victim));
    }

    #[test]
    fn reseeding_over_an_existing_real_dir_replaces_it_and_keeps_its_state() {
        let machine = Machine::new("reseed");
        a_full_installation(&machine);
        let dir = machine.seed("worker-1").expect("first seed");
        std::fs::write(dir.join("session.log"), "kept").expect("state");
        std::fs::write(dir.join("stale.txt"), "x").expect("stale");

        machine.seed("worker-1").expect("reseed");
        assert!(dir.join(BRIEF_FILE).is_file());
        assert!(dir.join(CONFIG_FILE).is_file());
        assert_eq!(std::fs::read_to_string(dir.join("session.log")).expect("state"), "kept");
        let leftovers: Vec<_> = std::fs::read_dir(dir.parent().expect("parent"))
            .expect("panes")
            .map(|e| e.expect("entry").file_name())
            .collect();
        assert_eq!(leftovers.len(), 1, "no staging or aside dir remains: {leftovers:?}");
    }

    #[test]
    fn every_pane_gets_its_own_directory_and_its_own_state_store() {
        // The two seed keys are checkpoint 6 wearing checkpoint 4's clothes: they
        // pin the pane's state store and logs inside its own CODEX_HOME, so an
        // operator who has pointed `sqlite_home` somewhere shared does not put
        // four panes' thread history in one file — the arrangement C6 rejected,
        // and the one that would make checkpoint 13's harvest a query.
        let machine = Machine::new("isolation");
        machine.operator_file(CONFIG_FILE, "sqlite_home = \"/tmp/one-store-for-everyone\"\n");
        let one = machine.seed("worker-1").expect("seed");
        let two = machine.seed("worker-2").expect("seed");

        for (pane, dir) in [("worker-1", &one), ("worker-2", &two)] {
            let seeded = machine.seeded(pane);
            for key in CODEX_SPEC.config_dir.seed_keys {
                let value = seeded[*key].as_str().unwrap_or_default().to_string();
                assert_eq!(value, dir.to_string_lossy(), "{pane}: {key} is the pane's own");
                assert!(Path::new(&value).is_absolute(), "{pane}: {key} is absolute");
            }
        }
        assert_ne!(one, two, "two panes, two directories");
    }

    #[test]
    fn the_trust_record_is_keyed_by_the_project_key_and_says_yes_as_a_string() {
        // Checkpoint 14, both halves. The affirmative answer is `"trusted"` and not
        // `true` — which is why `trust_keys` names keys and there is no
        // `seed_values` field for a value that is one vendor's (C31).
        let machine = Machine::new("trust");
        a_full_installation(&machine);
        machine.seed("orch").expect("seed");

        let key = codex().project_key(&machine.cwd());
        assert_eq!(key, std::fs::canonicalize(machine.cwd()).expect("resolved").to_string_lossy());

        let seeded = machine.seeded("orch");
        for name in CODEX_SPEC.project_identity.trust_keys {
            assert_eq!(seeded["projects"][&key][*name].as_str(), Some(TRUST_AFFIRMATIVE));
        }
        // A project key is a path, and a path is one key rather than a dotted one.
        // Round-tripping the document is what proves the quoting is right.
        assert!(
            seeded.to_string().contains(&format!("[projects.{key:?}]")),
            "the project key is quoted as one key:\n{seeded}",
        );
    }

    #[test]
    fn switching_targets_keeps_the_first_targets_trust_row() {
        // `seed_merges` means the same thing here it does for Claude Code: a fleet
        // pointed at a new target re-seeds every pane, and a seed that rebuilds
        // from the operator's snapshot each time works exactly once.
        let machine = Machine::new("merge");
        a_full_installation(&machine);
        let first = machine.cwd();
        machine.seed_at("worker-1", &first).expect("the first target");

        let second = machine.root.join("other-repo");
        std::fs::create_dir_all(&second).expect("a second target");
        machine.seed_at("worker-1", &second).expect("the second target");

        let seeded = machine.seeded("worker-1");
        for cwd in [&first, &second] {
            let key = codex().project_key(cwd);
            assert_eq!(
                seeded["projects"][&key]["trust_level"].as_str(),
                Some(TRUST_AFFIRMATIVE),
                "switching targets clobbered {}",
                cwd.display(),
            );
        }
        // And the operator's own row is still there, inherited with the rest.
        assert_eq!(
            seeded["projects"]["/Users/operator/harness"]["trust_level"].as_str(),
            Some(TRUST_AFFIRMATIVE),
        );
    }

    /// **Checkpoint 14 is two keys, not one** (#30, C34).
    ///
    /// The measurement that decides this ticket: codex trusts a directory when
    /// *either* its canonicalized cwd or the git root it resolves to appears
    /// verbatim as a key, with no ancestor walk. A pane in a linked worktree whose
    /// seed carries only the worktree key parks on the first-run gate the moment
    /// its cwd is one directory below the worktree root — so both go in.
    #[test]
    fn the_trust_record_carries_the_worktree_and_the_main_repository() {
        let machine = Machine::new("trust-two-keys");
        a_full_installation(&machine);

        let repo = machine.root.join("main-repo");
        let deep = machine.root.join("work").join("src").join("deep");
        std::fs::create_dir_all(&repo).expect("a main repository");
        std::fs::create_dir_all(&deep).expect("a pane cwd below its worktree");
        machine.seed_in("worker-1", &deep, &repo).expect("seed");

        let seeded = machine.seeded("worker-1");
        let cwd_key = codex().project_key(&deep);
        let repo_key = codex().project_key(&repo);
        assert_ne!(cwd_key, repo_key, "the fixture has two distinct candidates");
        for key in [&cwd_key, &repo_key] {
            assert_eq!(
                seeded["projects"][key]["trust_level"].as_str(),
                Some(TRUST_AFFIRMATIVE),
                "checkpoint 14 left {key} untrusted:\n{seeded}",
            );
            // Resolved, or it is silently ignored — an entry spelled `/tmp/…` does
            // not match a cwd that resolves to `/private/tmp/…` (C34, row 5).
            assert_eq!(
                Path::new(key),
                std::fs::canonicalize(key).expect("the key resolves").as_path(),
                "{key} is not canonical",
            );
        }
    }

    /// One candidate, one key: an orchestrator sitting at the top of the main
    /// repository is trusted by one table rather than by two identical ones.
    #[test]
    fn the_two_candidates_collapse_to_one_key_when_they_are_the_same_path() {
        let machine = Machine::new("trust-one-key");
        a_full_installation(&machine);
        let cwd = machine.cwd();
        machine.seed_in("orch", &cwd, &cwd).expect("seed");

        let key = codex().project_key(&cwd);
        let seeded = machine.seeded("orch");
        assert_eq!(seeded["projects"][&key]["trust_level"].as_str(), Some(TRUST_AFFIRMATIVE));
        assert_eq!(
            seeded.to_string().matches(&format!("[projects.{key:?}]")).count(),
            1,
            "the same candidate was written twice:\n{seeded}",
        );
    }

    /// **The `--show-toplevel` trap, as an artifact assertion** (#30, C34).
    ///
    /// A real repository and a real linked worktree, with the pane's cwd a
    /// *subdirectory* of the worktree — the shape every fleetor worker runs in.
    /// The key that has to be there is the **main repository**, which is the parent
    /// of `--git-common-dir`; `--show-toplevel` inside that worktree returns the
    /// worktree, and a seed carrying only that gates one directory down.
    ///
    /// The behavioural half of the same claim — that a pane booted here renders no
    /// gate — is `tests/codex_trust_gate.rs`, against the real binary.
    #[test]
    fn the_main_repository_key_is_the_parent_of_the_git_common_dir() {
        let machine = Machine::new("trust-worktree");
        a_full_installation(&machine);

        let repo = machine.root.join("repo");
        init_repo(&repo);
        let worktree = machine.root.join("wt");
        git_in(&repo, &["worktree", "add", "-q", "-b", "fleet/probe", &worktree.to_string_lossy()]);
        let deep = worktree.join("sub").join("deep");
        std::fs::create_dir_all(&deep).expect("a subdirectory of the worktree");

        // No `in_repository` here: this is the discovery path, and the point is
        // that `Seed::new` finds the repository on its own.
        machine.seed_at("worker-1", &deep).expect("seed");

        let seeded = machine.seeded("worker-1");
        let repo_key = codex().project_key(&repo);
        let worktree_key = codex().project_key(&worktree);
        assert_ne!(repo_key, worktree_key, "the fixture really is a linked worktree");
        assert_eq!(
            seeded["projects"][&repo_key]["trust_level"].as_str(),
            Some(TRUST_AFFIRMATIVE),
            "the main-repository key is missing — a pane below the worktree root will gate:\n\
             {seeded}",
        );
        // The worktree's own `--show-toplevel` is *not* what was written as the
        // second key. It is allowed to be absent; what is not allowed is for it to
        // be there *instead*.
        assert!(
            seeded["projects"].as_table_like().and_then(|t| t.get(&worktree_key)).is_none(),
            "the seeder wrote `--show-toplevel`'s answer, which does not cover {}:\n{seeded}",
            deep.display(),
        );
    }

    /// A real repository and a linked worktree, for the D-115 tests.
    fn a_linked_worktree(machine: &Machine) -> (PathBuf, PathBuf) {
        let repo = machine.root.join("repo");
        init_repo(&repo);
        let worktree = machine.root.join("wt");
        git_in(&repo, &["worktree", "add", "-q", "-b", "fleet/probe", &worktree.to_string_lossy()]);
        (repo, worktree)
    }

    fn writable_roots(seeded: &DocumentMut) -> Vec<String> {
        seeded
            .get("sandbox_workspace_write")
            .and_then(Item::as_table_like)
            .and_then(|t| t.get("writable_roots"))
            .and_then(Item::as_array)
            .map(|a| a.iter().map(|v| v.as_str().expect("a string root").to_string()).collect())
            .unwrap_or_default()
    }

    /// What a commit on `fleet/probe` writes (D-339), built from the fixture rather than from git.
    fn the_commit_paths(repo: &Path) -> Vec<String> {
        let git = std::fs::canonicalize(repo).expect("the repo resolves").join(".git");
        [
            "worktrees/wt",
            "objects",
            "refs/heads/fleet/probe",
            "refs/heads/fleet/probe.lock",
            "logs/refs/heads/fleet/probe",
        ]
        .iter()
        .map(|rel| git.join(rel).to_string_lossy().into_owned())
        .collect()
    }

    #[test]
    fn a_worker_in_a_linked_worktree_gets_exactly_its_commit_paths() {
        let machine = Machine::new("commit-roots");
        a_full_installation(&machine);
        let (repo, worktree) = a_linked_worktree(&machine);
        let deep = worktree.join("sub").join("deep");
        std::fs::create_dir_all(&deep).expect("a subdirectory of the worktree");

        machine.seed_at("worker-1", &worktree).expect("seed");
        machine.seed_at("worker-2", &deep).expect("seed");

        let expected = the_commit_paths(&repo);
        for pane in ["worker-1", "worker-2"] {
            let roots = writable_roots(&machine.seeded(pane));
            assert_eq!(roots, expected, "{pane}");
            for made in &roots[..3] {
                assert!(Path::new(made).exists(), "{made} is not a path git made");
            }
        }
    }

    #[test]
    fn the_operators_writable_roots_survive_beside_the_commit_roots() {
        let machine = Machine::new("commit-roots-merge");
        let (repo, worktree) = a_linked_worktree(&machine);
        let mut expected = vec!["/operators/own".to_string()];
        expected.extend(the_commit_paths(&repo));
        // One of the fleet's roots is already the operator's: it is not doubled.
        expected.swap(1, 3);
        let theirs = [&expected[0], &expected[1]];
        machine.operator_file(
            CONFIG_FILE,
            &format!(
                "[sandbox_workspace_write]
writable_roots = [{:?}, {:?}]
                 exclude_tmpdir_env_var = true
",
                theirs[0], theirs[1],
            ),
        );
        let dir = machine.pane_dir("worker-1");
        let home = machine.operator_home();
        let seed = Seed::new(&dir, &worktree, Some(&home)).with_brief(A_BRIEF);

        for round in ["first seed", "re-seed"] {
            let notices = codex().seed_config_dir(&seed).expect("seed");
            let mut roots = writable_roots(&machine.seeded("worker-1"));
            assert_eq!(roots[..2], expected[..2], "{round}: the operator's entries moved");
            roots.sort();
            let mut want = expected.clone();
            want.sort();
            assert_eq!(roots, want, "{round}");
            assert!(
                !notices.iter().any(|(_, text)| text.contains("writable_roots")),
                "{round}: nothing was replaced, so nothing should be announced: {notices:#?}",
            );
        }
        let seeded = machine.seeded("worker-1");
        assert_eq!(
            seeded["sandbox_workspace_write"]["exclude_tmpdir_env_var"].as_bool(),
            Some(true)
        );
        assert_eq!(seeded["sandbox_workspace_write"]["network_access"].as_bool(), Some(true));
    }

    #[test]
    fn the_main_checkout_and_the_operators_own_seat_get_no_commit_roots() {
        let machine = Machine::new("commit-roots-none");
        a_full_installation(&machine);
        let (repo, worktree) = a_linked_worktree(&machine);

        machine.seed_at("worker-1", &repo).expect("seed");
        assert_eq!(writable_roots(&machine.seeded("worker-1")), Vec::<String>::new());

        // Outside git altogether.
        machine.seed("worker-2").expect("seed");
        assert_eq!(writable_roots(&machine.seeded("worker-2")), Vec::<String>::new());

        let dir = machine.pane_dir("orch");
        let home = machine.operator_home();
        codex()
            .seed_config_dir(
                &Seed::new(&dir, &worktree, Some(&home)).with_brief(A_BRIEF).for_the_operator(),
            )
            .expect("seed");
        assert_eq!(writable_roots(&machine.seeded("orch")), Vec::<String>::new());
    }

    #[test]
    fn every_seat_gets_the_assumed_context_window() {
        let machine = Machine::new("context-window");
        a_full_installation(&machine);
        machine.seed("worker-1").expect("seed");
        machine.seed_for_the_operator("orch").expect("seed");
        for pane in ["worker-1", "orch"] {
            assert_eq!(
                machine.seeded(pane)[CONTEXT_WINDOW_KEY].as_integer(),
                Some(872_000),
                "{pane}",
            );
        }
    }

    #[test]
    fn the_operators_own_context_window_survives() {
        let machine = Machine::new("context-window-theirs");
        machine.operator_file(CONFIG_FILE, "model_context_window = 400000\n");
        for round in ["first seed", "re-seed"] {
            let mut notices = machine.notices("worker-1");
            notices.extend(machine.notices_for_the_operator("orch"));
            for pane in ["worker-1", "orch"] {
                assert_eq!(
                    machine.seeded(pane)[CONTEXT_WINDOW_KEY].as_integer(),
                    Some(400_000),
                    "{round}: {pane}",
                );
            }
            assert!(
                !notices.iter().any(|(_, text)| text.contains(CONTEXT_WINDOW_KEY)),
                "{round}: nothing was replaced: {notices:#?}",
            );
        }
    }

    /// **An operator's `untrusted` loses, and is told so** (#30, C21).
    ///
    /// fleetor must seed trust or every pane parks unanswerable, so the override
    /// stands. What this pins is that it is not *silent* — the same rule the
    /// sandbox keys already follow, applied to the one key an operator can have
    /// deliberately set the other way.
    #[test]
    fn an_operators_untrusted_directory_is_overruled_out_loud() {
        let machine = Machine::new("trust-override");
        let cwd = machine.cwd();
        let key = codex().project_key(&cwd);
        machine.operator_file(
            CONFIG_FILE,
            &format!("[projects.{key:?}]\ntrust_level = \"untrusted\"\n"),
        );

        let notices = machine.notices("worker-1");
        let told = notices
            .iter()
            .find(|(level, text)| {
                *level == NoticeLevel::Warn && text.contains("trust_level") && text.contains(&key)
            })
            .unwrap_or_else(|| {
                panic!("the operator's `untrusted` was overruled in silence: {notices:#?}")
            });
        assert!(
            told.1.contains("untrusted") && told.1.contains(TRUST_AFFIRMATIVE),
            "the line says neither what they set nor what it became: {}",
            told.1,
        );
        // And it did override — the announcement is not an excuse to leave the
        // pane parked.
        assert_eq!(
            machine.seeded("worker-1")["projects"][&key]["trust_level"].as_str(),
            Some(TRUST_AFFIRMATIVE),
        );
    }

    /// A machine whose operator never wrote a trust row hears nothing about one.
    ///
    /// `set_owned`'s conditional shape, on the key that is written for *every*
    /// pane: an unconditional line here would be one more sentence in every feed,
    /// every run, saying nothing an operator did not already expect.
    #[test]
    fn a_machine_with_no_trust_opinion_is_not_told_about_trust() {
        let machine = Machine::new("trust-quiet");
        a_full_installation(&machine);
        let notices = machine.notices("worker-1");
        let told: Vec<&String> = notices
            .iter()
            .filter(|(level, text)| *level == NoticeLevel::Warn && text.contains("trust_level"))
            .map(|(_, text)| text)
            .collect();
        assert!(told.is_empty(), "an ordinary machine was told about trust anyway: {told:#?}");
    }

    #[test]
    fn a_machine_with_no_operator_installation_still_gets_a_working_seed() {
        // `Host::operator_home` is `Option` because a machine nobody looked at is a
        // real machine. A pane with none of the operator's
        // preferences is a working pane; refusing to place would be a fleet that
        // cannot start because a preference file is missing.
        let machine = Machine::new("bare");
        let dir = machine.pane_dir("worker-1");
        let cwd = machine.cwd();
        codex()
            .seed_config_dir(&Seed::new(&dir, &cwd, None).with_brief(A_BRIEF))
            .expect("seed against nothing");

        let seeded: DocumentMut = std::fs::read_to_string(dir.join(CONFIG_FILE))
            .expect("a seed file all the same")
            .parse()
            .expect("valid TOML");
        assert_eq!(
            seeded["projects"][codex().project_key(&cwd)]["trust_level"].as_str(),
            Some(TRUST_AFFIRMATIVE),
        );
    }

    // --- checkpoints 3 and 8, directly (#28; C5, C7, C21) -----------------------

    /// Every `(key, value)` fleetor writes into a seat's own document, whichever
    /// list it came from — the handle a containment test needs, so a row that
    /// stopped being written cannot pass by being asserted somewhere else.
    fn fleetor_owned(seat_is_the_operators: bool) -> Vec<(String, String)> {
        let mut rows: Vec<(String, String)> = checkpoint_keys(&CODEX_SPEC)
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        if !seat_is_the_operators {
            rows.extend(
                WORKER_FEATURE_OVERRIDES.iter().map(|(k, v)| (k.to_string(), v.to_string())),
            );
        }
        rows
    }

    #[test]
    fn the_sandbox_trio_lands_on_every_codex_pane() {
        // **Checkpoint 3 and checkpoint 8, which are one measurement** (C5, C7).
        // The three rows were measured together on `0.153.4` and only make sense
        // together, so they are asserted together even though two of them live on
        // `posture` and the third on `outbound`.
        //
        // What this test can and cannot prove is the whole reason
        // `tests/vendor_binary_tier.rs` has an arm of its own: this says fleetor
        // *wrote* the keys. Only the real seatbelt can say the vendor honoured
        // them, and a checkpoint that fails by looking healthy has to be measured
        // rather than inferred.
        let machine = Machine::new("trio");
        a_full_installation(&machine);
        machine.seed("worker-1").expect("seed");
        machine.seed("orch-seat").expect("seed");

        for pane in ["worker-1", "orch-seat"] {
            let seeded = machine.seeded(pane);
            assert_eq!(
                seeded["sandbox_mode"].as_str(),
                Some("workspace-write"),
                "{pane}: the fence itself",
            );
            assert_eq!(
                seeded["approval_policy"].as_str(),
                Some("never"),
                "{pane}: `on-request` lets the model decide when to ask a human, and a \
                 worker has no human — it would park looking perfectly healthy",
            );
            assert_eq!(
                seeded["sandbox_workspace_write"]["network_access"].as_bool(),
                Some(true),
                "{pane}: the socket lever, and `true` is the boolean rather than the word",
            );
        }
    }

    #[test]
    fn the_operators_own_sandbox_answers_are_replaced_and_the_operator_is_told() {
        // Two keys are fleetor's rather than inherited, and both are load-bearing
        // for messaging: an operator who enabled the sandbox months ago for
        // unrelated reasons, or narrowed its network access, would otherwise get a
        // fleet whose panes cannot talk. So the snapshot's own answers lose — and
        // the operator gets the sentence, the way `prompts.rs` announces a loaded
        // override (C21, story 23).
        let machine = Machine::new("replaced");
        machine.operator_file(
            CONFIG_FILE,
            "sandbox_mode = \"read-only\"\n\
             approval_policy = \"on-request\"\n\
             [sandbox_workspace_write]\nnetwork_access = false\n",
        );
        let notices = machine.notices("worker-1");

        let seeded = machine.seeded("worker-1");
        assert_eq!(seeded["sandbox_mode"].as_str(), Some("workspace-write"));
        assert_eq!(seeded["approval_policy"].as_str(), Some("never"));
        assert_eq!(seeded["sandbox_workspace_write"]["network_access"].as_bool(), Some(true));

        for key in ["sandbox_mode", "approval_policy", "sandbox_workspace_write.network_access"] {
            let told = notices
                .iter()
                .find(|(level, text)| *level == NoticeLevel::Warn && text.contains(key))
                .unwrap_or_else(|| panic!("nothing on the Activity feed named {key}: {notices:?}"));
            assert!(
                told.1.contains("did not apply"),
                "the line has to say the operator's answer lost, not merely mention the key: {}",
                told.1,
            );
            assert!(told.1.contains("worker-1"), "and which pane it was: {}", told.1);
        }
    }

    #[test]
    fn an_operator_who_set_none_of_it_is_not_warned_about_any_of_it() {
        // The other half of `prompts.rs`'s rule, and the one that keeps the feed
        // worth reading: "my setting did not apply" is a mystery only for an
        // operator who had a setting. A default installation gets the one Info
        // line saying what fleetor narrowed, and no warnings at all.
        let machine = Machine::new("quiet");
        machine.operator_file(CONFIG_FILE, "model = \"operator-model\"\n");
        let notices = machine.notices("worker-1");

        assert!(
            !notices.iter().any(|(level, _)| *level == NoticeLevel::Warn),
            "an operator who overrode nothing was warned anyway: {notices:?}",
        );
        assert_eq!(notices.len(), 1, "one line per pane, not one per key: {notices:?}");
    }

    #[test]
    fn the_fenced_features_are_off_on_a_worker_and_untouched_on_the_orchestrator() {
        // **C21, both halves.** The sandbox bounds the filesystem and the network;
        // it does not bound a pane driving a browser or a desktop, and it does not
        // bound a pane fanning out into threads the run manifest never sees — the
        // sharpest of the four, because D-029/D-030 deleted headless supervision
        // deliberately and a worker re-growing it is a regression wearing a
        // feature flag.
        //
        // The orchestrator is the operator's own pane, so it inherits their flags
        // untouched. That asymmetry is the product, and it is the only thing
        // `Seed::operators_own_seat` exists to say.
        let machine = Machine::new("features");
        a_full_installation(&machine);
        machine.seed("worker-1").expect("seed");
        machine.seed_for_the_operator("orch").expect("seed");

        let worker = machine.seeded("worker-1");
        let orch = machine.seeded("orch");
        for (key, _) in WORKER_FEATURE_OVERRIDES {
            let name = key.trim_start_matches("features.");
            assert_eq!(
                worker["features"][name].as_bool(),
                Some(false),
                "a worker can still reach past the fence through `{key}`",
            );
            assert!(
                orch.get("features").and_then(|f| f.get(name)).is_none(),
                "the orchestrator is the operator's own pane and `{key}` is theirs to set",
            );
        }
        // C21's four (five rows: `browser_use` carries its full-CDP companion),
        // plus the six 0.167.0 enables by default (D-448).
        assert_eq!(WORKER_FEATURE_OVERRIDES.len(), 11);
    }

    #[test]
    fn every_seat_pins_the_question_dialog_off_over_the_operators_enable() {
        let machine = Machine::new("dialog");
        machine.operator_file(CONFIG_FILE, "[features]\ndefault_mode_request_user_input = true\n");
        let notices = machine.notices("worker-1");
        machine.seed_for_the_operator("orch").expect("seed");

        for seat in ["worker-1", "orch"] {
            let features = &machine.seeded(seat)["features"];
            assert_eq!(
                features["default_mode_request_user_input"].as_bool(),
                Some(false),
                "{seat}"
            );
        }
        assert!(
            notices
                .iter()
                .any(|(level, text)| *level == NoticeLevel::Warn && text.contains(DIALOG_FEATURE)),
            "{notices:?}",
        );
    }

    #[test]
    fn every_seat_turns_the_startup_update_prompt_off() {
        let machine = Machine::new("update-check");
        machine.operator_file(CONFIG_FILE, "check_for_update_on_startup = true\n");
        machine.seed("worker-1").expect("seed");
        machine.seed_for_the_operator("orch").expect("seed");
        for seat in ["worker-1", "orch"] {
            assert_eq!(machine.seeded(seat)[UPDATE_CHECK].as_bool(), Some(false), "{seat}");
        }
    }

    #[test]
    fn no_seat_is_offered_a_cheaper_model_near_its_plan_limit() {
        let machine = Machine::new("model-nudge");
        machine.operator_file(CONFIG_FILE, "[notice]\nhide_rate_limit_model_nudge = false\n");
        machine.seed("worker-1").expect("seed");
        machine.seed_for_the_operator("orch").expect("seed");
        let [table, key] = MODEL_NUDGE_OFF;
        for seat in ["worker-1", "orch"] {
            assert_eq!(machine.seeded(seat)[table][key].as_bool(), Some(true), "{seat}");
        }
    }

    #[test]
    fn a_worker_runs_commands_without_a_login_shell_and_the_orchestrator_keeps_the_default() {
        let machine = Machine::new("login-shell");
        a_full_installation(&machine);
        machine.seed("worker-1").expect("seed");
        machine.seed_for_the_operator("orch").expect("seed");

        assert_eq!(machine.seeded("worker-1")[NO_LOGIN_SHELL].as_bool(), Some(false));
        assert!(machine.seeded("orch").get(NO_LOGIN_SHELL).is_none());
    }

    #[test]
    fn a_feature_the_operator_turned_on_by_hand_is_turned_off_and_announced() {
        // The features are on by *default* rather than by a line in anyone's
        // config, so `set_owned` usually has nothing to compare against and the
        // unconditional line is what carries them. An operator who wrote one down
        // is the case where both fire, and they should.
        let machine = Machine::new("explicit-feature");
        machine.operator_file(CONFIG_FILE, "[features]\nmulti_agent = true\n");
        let notices = machine.notices("worker-1");

        assert_eq!(machine.seeded("worker-1")["features"]["multi_agent"].as_bool(), Some(false));
        assert!(
            notices.iter().any(|(level, text)| *level == NoticeLevel::Warn
                && text.contains("features.multi_agent")
                && text.contains("did not apply")),
            "the operator wrote it down and it is not in effect: {notices:?}",
        );
    }

    #[test]
    fn every_codex_pane_is_told_what_fleetor_narrowed_even_with_nothing_to_override() {
        // The unconditional line, and why it is unconditional: turning four
        // default-on features off is the most consequential thing this seeder does
        // to a pane, and no operator file records a default. An operator debugging
        // why a codex worker will not drive a browser should find the answer in the
        // feed rather than in this file.
        let machine = Machine::new("narrowing");
        a_full_installation(&machine);

        let worker = machine.notices("worker-1");
        let line = worker
            .iter()
            .find(|(level, _)| *level == NoticeLevel::Info)
            .expect("every codex pane gets one");
        // The containment rows are quoted as `key=value`, read off the spec so a row
        // added to either list appears without anyone editing the sentence.
        for (key, value) in checkpoint_keys(&CODEX_SPEC) {
            let named = format!("{key}={value}");
            assert!(line.1.contains(&named), "the line does not name {named}: {}", line.1);
        }
        // The four features are named by their bare vendor name.
        for (key, _) in WORKER_FEATURE_OVERRIDES {
            let named = key.trim_start_matches("features.");
            assert!(line.1.contains(named), "the line does not name {named}: {}", line.1);
        }
        // Whose credential a worker spends is named in prose, not as a row.
        assert!(
            line.1.contains("spends your plan")
                && !line.1.contains("cannot spend your plan")
                && !line.1.contains("fleet's key"),
            "the line has to state that a worker spends the operator's plan: {}",
            line.1,
        );

        let orch = machine.notices_for_the_operator("orch");
        let line = orch
            .iter()
            .find(|(level, _)| *level == NoticeLevel::Info)
            .expect("the orchestrator gets one too — the trio is still fleetor's");
        assert!(
            line.1.contains("your own pane") && line.1.contains("your own credential"),
            "the orchestrator's line has to say the provider, the flags and the login on this \
             seat are the operator's (#44, C43): {}",
            line.1,
        );
        assert!(
            line.1.contains("never written back"),
            "and that carrying the login in did not turn C6's one-way snapshot into a \
             two-way one: {}",
            line.1,
        );
        for (key, _) in WORKER_FEATURE_OVERRIDES {
            assert!(
                !line.1.contains(key.trim_start_matches("features.")),
                "the orchestrator's line names a feature it does not disable: {}",
                line.1,
            );
        }
    }

    #[test]
    fn the_operators_other_answers_survive_including_the_ones_that_deny() {
        // fleetor overwrites the keys it owns and nothing else, which is how an
        // operator's explicit deny rules stay honoured: they are not on any of
        // fleetor's lists, so the snapshot carries them through untouched. M10's
        // "overlays are additive and deny wins" holds, with C21's inverse applying
        // only to the rows above.
        let machine = Machine::new("denies");
        machine.operator_file(
            CONFIG_FILE,
            "[sandbox_workspace_write]\n\
             writable_roots = []\n\
             exclude_tmpdir_env_var = true\n\
             [mcp_servers.notes]\ncommand = \"note-server\"\nenabled = false\n",
        );
        machine.seed("worker-1").expect("seed");
        let seeded = machine.seeded("worker-1");

        assert!(
            seeded["sandbox_workspace_write"]["writable_roots"]
                .as_array()
                .is_some_and(|a| a.is_empty()),
            "an operator's narrowing of the sandbox's writable roots was dropped",
        );
        assert_eq!(
            seeded["sandbox_workspace_write"]["exclude_tmpdir_env_var"].as_bool(),
            Some(true)
        );
        assert_eq!(seeded["mcp_servers"]["notes"]["enabled"].as_bool(), Some(false));
        // And fleetor's own row is in the same table, beside them rather than
        // instead of them.
        assert_eq!(seeded["sandbox_workspace_write"]["network_access"].as_bool(), Some(true));
    }

    #[test]
    fn the_newer_permission_profile_generation_is_not_written() {
        // Deliberately not used (C7). It is where the vendor is visibly heading —
        // a `.sandbox_migration` marker exists in a default install — but nothing
        // about it was measured, and the binary carries an explicit "derived
        // permission profile cannot be represented as a legacy sandbox policy;
        // falling back to read-only" path. That is a worker that spawns clean and
        // silently cannot write, which is the exact failure class C7 and C21 exist
        // to prevent. The legacy keys ship; #37's gate tripwire is what makes that
        // survivable.
        let machine = Machine::new("legacy");
        a_full_installation(&machine);
        machine.seed("worker-1").expect("seed");
        let seeded = machine.seeded("worker-1");

        assert!(seeded.get("permissions").is_none(), "the newer generation was written");
        assert!(seeded.get("default_permissions").is_none(), "and so was its selector");
        for (key, _) in fleetor_owned(false) {
            assert!(
                !key.starts_with("permissions"),
                "a key list reached for the unmeasured generation: {key}",
            );
        }
    }

    #[test]
    fn the_narrow_socket_lever_is_not_reached_for_again() {
        // Found, tried in three variations including `--enable network_proxy`, and
        // it does not work: `network.unix_sockets` and
        // `network.dangerously_allow_all_unix_sockets` configure the network-*proxy*
        // layer, not the seatbelt profile, and all three left the refusal in place
        // (C5). Recorded as *tried* rather than *unconsidered*, in the one form
        // that survives someone skimming this file — a red test.
        for (key, _) in fleetor_owned(false) {
            assert!(
                !key.starts_with("network."),
                "`{key}` reads like a targeted unix-socket allowance. It was measured and it \
                 does not lift the seatbelt's refusal — see C5 before spending an afternoon \
                 on it. The all-or-nothing `sandbox_workspace_write.network_access` is the \
                 only lever there is.",
            );
        }
    }

    // --- the reader the next three tickets write into ---------------------------

    /// A stand-in harness whose key lists are **full**, so the one reader C36 puts
    /// here is exercised.
    ///
    /// Its rows are spelled exactly as they would be typed after `codex -c`, which
    /// is the form every one of them was measured through.
    static BOTH_KEY_LISTS: HarnessSpec = HarnessSpec {
        posture: Posture {
            sandbox_keys: &[("sandbox_mode", "workspace-write"), ("approval_policy", "never")],
            ..CODEX_SPEC.posture
        },
        outbound: Outbound {
            reachability_keys: &[("sandbox_workspace_write.network_access", "true")],
            ..CODEX_SPEC.outbound
        },
        ..CODEX_SPEC
    };

    #[test]
    fn the_key_lists_have_one_reader_and_it_writes_both_of_them() {
        // **The load-bearing test for #28 and #30** (C36). Checkpoint 3's sandbox
        // posture and checkpoint 8's reachability lever are two lists of the same
        // shape answering one question, and they are read together here so they
        // cannot disagree about where a harness's config keys get written.
        let machine = Machine::new("key-lists");
        a_full_installation(&machine);
        let dir = machine.pane_dir("worker-1");
        let cwd = machine.cwd();
        install(
            &BOTH_KEY_LISTS,
            "/a/project",
            &Seed::new(&dir, &cwd, Some(&machine.operator_home())).with_brief(A_BRIEF),
        )
        .expect("seed with both lists full");

        let seeded: DocumentMut =
            std::fs::read_to_string(dir.join(CONFIG_FILE)).expect("seed").parse().expect("TOML");

        // Checkpoint 3 — and Tier 1.7 reads this: what a harness puts here narrows
        // what a pane may do, so it has to have landed where the pane will read it.
        assert_eq!(seeded["sandbox_mode"].as_str(), Some("workspace-write"));
        assert_eq!(seeded["approval_policy"].as_str(), Some("never"));
        // Checkpoint 8 — a dotted path becomes a nested table, the way `-c` does,
        // and `true` is the boolean, not the word.
        assert_eq!(
            seeded["sandbox_workspace_write"]["network_access"].as_bool(),
            Some(true),
            "a TOML-parseable value is written as that value, which is codex's own \
             documented rule for `-c key=value`",
        );
    }

    #[test]
    fn a_key_lists_value_follows_codexs_own_parse_rule() {
        // Quoted from `codex --help`: "The `value` portion is parsed as TOML. If it
        // fails to parse as TOML, the raw string is used as a literal."
        assert_eq!(toml_value("true").as_bool(), Some(true));
        assert_eq!(toml_value("4096").as_integer(), Some(4096));
        assert_eq!(toml_value("\"quoted\"").as_str(), Some("quoted"));
        assert_eq!(toml_value("workspace-write").as_str(), Some("workspace-write"));
        assert!(toml_value("[\"a\", \"b\"]").as_array().is_some());
    }

    #[test]
    fn the_spec_leaves_none_of_the_four_lists_phase_two_owed() {
        // A reminder in test form, so #33 cannot register codex while a checkpoint
        // is still empty: the conformance suite refuses an empty `scrubbed_env` and
        // an empty `seed_keys`. #26 wrote this pinning **four** empty lists, #28
        // filled two and #29 filled the last two — so the pin inverts rather than
        // being deleted, and now says the thing worth saying next: none of the four
        // may go back to empty. An empty `sandbox_keys` is an unfenced pane, an
        // empty `reachability_keys` is a mute one, and an empty `scrubbed_env` is a fenced
        // pane holding the operator's own credential.
        assert!(!CODEX_SPEC.credentials.scrubbed_env.is_empty(), "#29 filled the scrub");
        assert!(!CODEX_SPEC.posture.sandbox_keys.is_empty(), "#28 filled the sandbox trio");
        assert!(!CODEX_SPEC.outbound.reachability_keys.is_empty(), "#28 filled the socket lever");
        // Everything else is answered from a measurement.
        assert_eq!(CODEX_SPEC.config_dir.env_var, "CODEX_HOME");
        assert_eq!(CODEX_SPEC.isolation.config_env, CODEX_SPEC.config_dir.env_var);
        const { assert!(CODEX_SPEC.isolation.seeds_from_operator, "checkpoint 6 is a snapshot") };
        const {
            assert!(
                !CODEX_SPEC.isolation.operator_store_follows_home,
                "and codex's own credential store is CODEX_HOME's, not HOME's (C6, C73)"
            )
        };
        const { assert!(CODEX_SPEC.isolation.private_home, "the Fence still wants one") };
        const {
            assert!(
                matches!(CODEX_SPEC.transcript.transport, Transport::SqliteBackup),
                "WAL-mode: the backup path, never `cp` and never a rename",
            )
        };
        assert!(!CODEX_SPEC.config_dir.seed_keys.is_empty());
    }

    // --- checkpoint 5 (#29, C2, C9, C27, C30, D-062) ---------------------------

    /// One fabricated operator installation with a **real credential in it**, for
    /// the tests that have to prove none of it reaches a fenced pane.
    ///
    /// The sentinels are distinct strings that appear nowhere else in this file, so
    /// a test asserting their absence is asserting about the operator's credential
    /// and not about a substring some unrelated value happens to contain. The shape
    /// is the operator's real one, read off the spike: a third-party provider with
    /// its own bearer token, selected by `model_provider`, plus an `env_key`
    /// naming a variable out of their shell profile.
    const OPERATORS_TOKEN: &str = "sk-operator-CREDENTIAL-SENTINEL";
    const OPERATORS_KEY_VAR: &str = "OPERATORS_OWN_SHELL_KEY_SENTINEL";
    const OPERATORS_PROVIDER: &str = "operators-gateway";

    fn with_the_operators_credential(machine: &Machine) {
        machine.operator_file(
            CONFIG_FILE,
            &format!(
                "model_provider = \"{OPERATORS_PROVIDER}\"\n\
                 [model_providers.{OPERATORS_PROVIDER}]\n\
                 name = \"the operator's own\"\n\
                 base_url = \"https://gateway.operator.invalid/\"\n\
                 wire_api = \"responses\"\n\
                 experimental_bearer_token = \"{OPERATORS_TOKEN}\"\n\
                 env_key = \"{OPERATORS_KEY_VAR}\"\n",
            ),
        );
    }

    /// **The criterion that fails by looking healthy** (#29's acceptance criterion
    /// 2): nothing anywhere under a worker's configuration directory carries the
    /// operator's credential.
    ///
    /// A seeded pane with the operator's bearer token in it boots, reaches its
    /// prompt, answers, and is spending the operator's plan from inside the Fence —
    /// there is no symptom to notice. So the assertion is over the **whole
    /// directory as bytes**, not over the keys the seeder happens to know about: a
    /// snapshot entry added later that carried a credential in would go red here
    /// without anyone remembering that this test exists.
    ///
    /// Both sentinels matter and for different reasons. The token is the credential
    /// itself. The variable *name* is not a secret — following it is (L2), and a
    /// surviving `env_key` points a fenced pane straight at whatever the operator
    /// exported in their shell profile.
    #[test]
    fn a_workers_seeded_directory_carries_no_credential_of_the_operators() {
        let machine = Machine::new("no-operator-credential");
        with_the_operators_credential(&machine);
        // Something the snapshot *does* carry, so a green result cannot come from a
        // seeding that copied nothing at all.
        machine.operator_file("models.json", "{\"models\":[]}");

        let dir = machine.seed("worker-1").expect("seed");
        assert!(dir.join("models.json").is_file(), "the snapshot ran");

        for (name, bytes) in contents(&dir) {
            let text = String::from_utf8_lossy(&bytes);
            assert!(
                !text.contains(OPERATORS_TOKEN),
                "{name} in a fenced pane's config dir carries the operator's own key. This is \
                 the failure with no symptom: the pane boots, answers, and spends their plan.",
            );
            assert!(
                !text.contains(OPERATORS_KEY_VAR),
                "{name} names the variable the operator's key is exported in, so the vendor \
                 will read the key out of the pane's inherited environment (L2).",
            );
        }

        // The strike is not a deletion of the provider *table* — the pane keeps the
        // operator's preferences, minus the credential — so assert the thing that
        // would make the two indistinguishable is not what happened.
        let seeded = machine.seeded("worker-1");
        assert!(
            value_at(&seeded, &["model_providers", OPERATORS_PROVIDER, "base_url"]).is_some(),
            "the operator's provider row survived; only its credential fields are struck",
        );
    }

    /// **The scrub, asserted as removal rather than as absence** (C27, C30).
    ///
    /// `env_remove` deletes a `CommandBuilder` entry rather than marking it, so on
    /// the finished command a name that was scrubbed and a name this machine never
    /// exported are the same observation — which is exactly why `Placed::scrubbed`
    /// exists. The list comes back from the call that performed the removal, so it
    /// cannot claim a scrub the command did not get, and asserting it needs nothing
    /// in the process environment.
    ///
    /// **Both names are codex's own**: `doctor` reports them under `auth env vars
    /// present`, so an operator with either in a shell profile is an operator whose
    /// personal credential would authenticate a fenced pane.
    ///
    /// The attended half is the asymmetry made observable (D-030, D-052, D-062):
    /// `spawn` builds a worker's command through the one function that scrubs and
    /// returns a `Worker`, and the three attended seats through functions that
    /// return a bare command and carry `Placed::scrubbed = &[]` — so an attended
    /// codex seat has nothing removed and nothing to report.
    #[test]
    fn a_fenced_codex_worker_reports_the_scrub_and_an_attended_seat_has_none_to_report() {
        use crate::prompts::PaneContext;

        let context = PaneContext::baked();
        let worker = crate::placement::spawn::worker_command_with(
            codex(),
            1,
            Path::new("/tmp"),
            Path::new("/tmp/home"),
            Path::new("/tmp/cfg"),
            Path::new("/tmp/s.sock"),
            None,
            None,
            &context,
            None,
            None,
            "/usr/bin",
            &[],
        );

        assert_eq!(
            worker.scrubbed, CODEX_SPEC.credentials.scrubbed_env,
            "the names reported are the names checkpoint 5 declares, from the one call that \
             removed them",
        );
        assert!(
            !worker.scrubbed.is_empty(),
            "a scrub that removes nothing is checkpoint 5 stubbed"
        );

        let orch = crate::placement::spawn::orch_command_with(
            codex(),
            None,
            Path::new("/tmp"),
            Path::new("/tmp/s.sock"),
            Path::new("/tmp/integration"),
            Path::new("/tmp/cfg-orch"),
            &context,
            None,
            None,
            "/usr/bin",
        );
        for name in CODEX_SPEC.credentials.scrubbed_env {
            assert!(
                orch.get_env(name).is_none(),
                "{name} was set on an attended seat's command; the attended seats set nothing \
                 and remove nothing",
            );
        }
    }

    // --- checkpoint 2 (#27, C3, C37) ------------------------------------------

    /// The brief lands **beside the seed**, and the carrier names it by absolute
    /// path.
    ///
    /// The absolute path is not decoration: `CODEX_HOME` is not the pane's cwd, and
    /// a relative `model_instructions_file` would resolve against whichever
    /// directory the pane happens to be started in — a brief that is found in
    /// testing and missing in a worktree.
    #[test]
    fn the_brief_lands_beside_the_seed_and_the_carrier_names_it() {
        let machine = Machine::new("brief-file");
        let dir = machine.seed("worker-1").expect("seed");

        assert_eq!(machine.brief("worker-1"), A_BRIEF, "the brief is written verbatim");

        let key = CODEX_SPEC.brief.config_key.expect("codex carries its brief in a config key");
        let named =
            machine.seeded("worker-1")[key].as_str().expect("the carrier is set").to_string();
        assert_eq!(
            named,
            dir.join(BRIEF_FILE).to_string_lossy(),
            "the carrier names the file that was just written, absolutely",
        );
        assert!(Path::new(&named).is_file(), "and that file is there before the pane is");
        assert!(!dir.join(BRIEF_FILE.to_string() + ".tmp").exists(), "no temp file survives");
    }

    /// **D-042, asserted rather than assumed:** a codex pane's brief is the *same
    /// rendered text* a Claude Code pane of the same seat is handed. One
    /// `worker.md`, one `orch.md`, every harness — only the carrier varies.
    #[test]
    fn a_codex_pane_gets_the_same_rendered_brief_a_claude_code_pane_gets() {
        use fleetor_core::pane::PaneId;

        let machine = Machine::new("same-brief");
        let cwd = machine.cwd();
        let me = PaneId::Worker(2);
        // What `place_worker` renders and hands to `Seed::with_brief` — and, for a
        // Claude Code pane, what it hands to `--system-prompt` instead.
        let rendered = fleetor_core::brief::worker_brief(
            me,
            &PaneId::roster(&[1, 2, 3]),
            &cwd.to_string_lossy(),
            "fleet/codex-test-0000",
        );
        machine.seed_briefed("worker-2", &cwd, &rendered).expect("seed");

        assert_eq!(machine.brief("worker-2"), rendered, "byte-identical, not a codex dialect");

        // And the same text is what Claude Code's carrier would have carried, so
        // the two harnesses differ in transport and in nothing else.
        let cc = registered()[0];
        let flag = cc.spec().brief.argv_flag.expect("Claude Code briefs through argv");
        let seat = Seat::new(&rendered).with_permission_mode("acceptEdits");
        let argv = cc.command_args(&seat);
        let at = argv.iter().position(|a| a == flag).expect("the flag is there");
        assert_eq!(argv[at + 1], rendered);
        assert!(
            codex().command_args(&seat).iter().all(|a| a != &rendered),
            "and codex's argv carries no brief at all — its carrier is the config key",
        );
    }

    /// **The two fragments survive into the rendered codex brief** (`building.md`
    /// §4). The delivery contract is the only reason a model can tell a failed send
    /// from a good one; the broadcast rule is the only mitigation left for
    /// amplification after the rate limiter was removed (D-031).
    ///
    /// Asserted against **literals from the fragment files**, not against the
    /// placeholder or the fragment constants: a test that checked `{broadcast_rule}`
    /// was gone would pass on a template that dropped the placeholder entirely.
    #[test]
    fn the_two_fragments_survive_into_the_rendered_codex_brief() {
        use fleetor_core::pane::PaneId;

        let machine = Machine::new("fragments");
        let cwd = machine.cwd();
        let rendered = fleetor_core::brief::worker_brief(
            PaneId::Worker(1),
            &PaneId::roster(&[1, 2, 3]),
            &cwd.to_string_lossy(),
            "fleet/codex-test-0000",
        );
        machine.seed_briefed("worker-1", &cwd, &rendered).expect("seed");
        let installed = machine.brief("worker-1");

        for (fragment, clause) in [
            ("delivery-contract.md", "did **not** deliver"),
            ("broadcast-rule.md", "Never reply to a broadcast unless it names you"),
        ] {
            assert!(
                installed.contains(clause),
                "{fragment}'s clause is missing from the brief a codex pane will run on",
            );
        }
        assert!(
            !installed.contains("{delivery_contract}") && !installed.contains("{broadcast_rule}"),
            "the placeholders were composed into the brief, not carried into it",
        );
        assert!(installed.contains("fleet send"), "and the verbs reached the pane");
    }

    /// **Nothing is written into the pane's checkout** — the whole of M5's cost
    /// that C3 says does not transfer. No brief file in the worktree, so no
    /// `.git/info/exclude` line and no story about keeping `git status` honest.
    #[test]
    fn the_brief_is_not_written_into_the_panes_checkout() {
        let machine = Machine::new("no-worktree-file");
        let cwd = machine.cwd();
        std::fs::write(cwd.join("README.md"), "the operator's own\n").expect("a checkout");
        let before = contents(&cwd);

        machine.seed("worker-1").expect("seed");

        assert_eq!(contents(&cwd), before, "the pane's checkout is untouched by seeding");
        const { assert!(!CODEX_SPEC.brief.writes_into_worktree) };
        const { assert!(CODEX_SPEC.brief.replaces_system_prompt, "D-043 — replace, not append") };
        const { assert!(CODEX_SPEC.brief.argv_flag.is_none(), "and it never travels in argv") };
    }

    /// **Neither rejected carrier is reached for** (C3), asserted against the
    /// seeded document rather than against this module's source.
    ///
    /// `base_instructions` in a custom `model_catalog_json` is a *descriptor* — the
    /// built-in prompt is sent anyway — and an `AGENTS.md` in the pane's cwd
    /// arrives as a `user` message, in-band, re-injected on every clear (C37).
    #[test]
    fn neither_rejected_carrier_is_reached_for() {
        let machine = Machine::new("rejected-carriers");
        let cwd = machine.cwd();
        let dir = machine.seed("worker-1").expect("seed");

        let seeded = machine.seeded("worker-1").to_string();
        assert!(
            !seeded.contains("base_instructions"),
            "the model catalog's instruction field is not honoured — it is not a carrier",
        );
        assert!(
            !cwd.join("AGENTS.md").exists(),
            "an AGENTS.md would be in-band, as a user message"
        );
        assert!(!dir.join("AGENTS.md").exists());
        assert!(
            !seeded.contains("experimental_instructions_file"),
            "that key does not exist in the recorded build",
        );
    }

    /// **A seed with no brief is refused rather than installed.**
    ///
    /// This is the signature failure of the whole arc: a codex pane whose carrier
    /// key is absent runs the vendor's built-in prompt, renders a prompt, accepts a
    /// paste and answers — having never been told it is part of a fleet. Nothing
    /// downstream can see it, so the seeder is the last place that can.
    #[test]
    fn a_seed_carrying_no_brief_is_refused() {
        let machine = Machine::new("no-brief");
        let cwd = machine.cwd();

        let why =
            machine.seed_briefed("worker-1", &cwd, "").expect_err("an empty brief is refused");
        assert!(why.contains("no brief"), "the refusal says what is missing: {why}");
        assert!(
            !machine.pane_dir("worker-1").join(CONFIG_FILE).exists(),
            "and nothing is installed — a half-seeded pane is the thing being prevented",
        );
        assert!(
            machine.seed_briefed("worker-2", &cwd, "   \n").is_err(),
            "whitespace is not a brief"
        );
    }

    /// A re-seed rewrites the brief and keeps the carrier pointing at it — the
    /// merge path (`seed_merges`), which is what a target switch goes through.
    #[test]
    fn a_reseed_rewrites_the_brief_and_keeps_the_carrier() {
        let machine = Machine::new("reseed");
        let cwd = machine.cwd();
        machine.seed_briefed("worker-1", &cwd, "the first brief").expect("seed");
        machine.seed_briefed("worker-1", &cwd, "the second brief").expect("re-seed");

        assert_eq!(machine.brief("worker-1"), "the second brief");
        let key = CODEX_SPEC.brief.config_key.expect("a config key");
        assert_eq!(
            machine.seeded("worker-1")[key].as_str(),
            Some(machine.pane_dir("worker-1").join(BRIEF_FILE).to_string_lossy().as_ref()),
            "the carrier survives the merge that keeps the previous target's trust row",
        );
    }
    // --- checkpoint 7, into TOML (#31, C4, C32) ---------------------------------

    impl Machine {
        /// Install a **fenced** pane's guardrail the way `place` does, after
        /// seeding it — the ordinary seat, which is why it is the short name.
        fn guard(&self, pane: &str, roots: &[PathBuf]) -> Vec<(NoticeLevel, String)> {
            self.guard_at(pane, roots, false)
        }

        /// The same, on the operator's own seat (#46, C49).
        fn guard_for_the_operator(
            &self,
            pane: &str,
            roots: &[PathBuf],
        ) -> Vec<(NoticeLevel, String)> {
            self.guard_at(pane, roots, true)
        }

        fn guard_at(
            &self,
            pane: &str,
            roots: &[PathBuf],
            operators_own_seat: bool,
        ) -> Vec<(NoticeLevel, String)> {
            let dir = self.pane_dir(pane);
            codex()
                .install_guardrail(&crate::guardrail::GuardrailPlacement {
                    operators_own_seat,
                    pane: fleetor_core::pane::PaneId::Worker(1),
                    config_dir: &dir,
                    cwd: &dir,
                    roots,
                    policy: &self.root.join("_shell").join("pane-config"),
                    journal: &self.root.join("_shell").join("guardrail.jsonl"),
                    sandbox: None,
                })
                .expect("installing the guardrail")
        }

        /// Every hook entry codex would load, as inline tables.
        fn hook_entries(&self, pane: &str) -> Vec<Value> {
            let doc = self.seeded(pane);
            existing_hook_entries(&doc, &CODEX_SPEC.guardrail)
        }

        /// The command line of the one entry that is ours.
        fn our_command(&self, pane: &str) -> String {
            let ours: Vec<String> = self
                .hook_entries(pane)
                .iter()
                .filter(|e| entry_is_ours(e, &CODEX_SPEC.guardrail))
                .map(|e| {
                    e.as_inline_table().expect("an entry")["hooks"]
                        .as_array()
                        .expect("handlers")
                        .get(0)
                        .expect("one handler")
                        .as_inline_table()
                        .expect("a handler")[HANDLER_TYPE]
                        .as_str()
                        .expect("a command")
                        .to_string()
                })
                .collect();
            assert_eq!(ours.len(), 1, "exactly one of ours: {ours:#?}");
            ours.into_iter().next().expect("just asserted")
        }
    }

    fn a_root(machine: &Machine) -> Vec<PathBuf> {
        crate::guardrail::roots_for(&machine.cwd(), &machine.root.join("_shell"), &[])
    }

    /// **The operator's own seat gets no hook of ours, and is told so** (D-452).
    /// An untrusted hook stops codex 0.167.0 at `Hooks need review`, and on this
    /// seat fleetor can neither write the trust record nor pass the bypass.
    #[test]
    fn the_operators_own_seat_gets_no_hook_and_is_told_it_is_unguarded() {
        let machine = Machine::new("cp7-install");
        machine.seed_for_the_operator("worker-1").expect("seed");
        let notices = machine.guard_for_the_operator("worker-1", &a_root(&machine));

        let dir = machine.pane_dir("worker-1");
        assert!(!dir.join(crate::guardrail::HOOK_FILE).exists(), "no script on this seat");
        assert!(machine.hook_entries("worker-1").is_empty(), "no hook entry on this seat");
        let doc = machine.seeded("worker-1");
        assert!(doc.get("features").and_then(|f| f.get("hooks")).is_none(), "{doc}");
        assert!(notices.iter().all(|(level, _)| *level != NoticeLevel::Error), "{notices:#?}");
        assert!(
            notices
                .iter()
                .any(|(level, text)| *level == NoticeLevel::Warn
                    && text.contains("no write guardrail")),
            "the operator is told the pane is unguarded: {notices:#?}",
        );
    }

    /// **The operator's own hooks survive on their own seat, and so does
    /// everything else they wrote.** D-062 invites them to populate this directory;
    /// a guardrail install that ate their configuration would be the invitation
    /// withdrawn.
    ///
    /// **On their seat, and only there** (#46, C49): a fenced pane's hooks are
    /// fleetor's outright, which is what makes trusting the document narrow rather
    /// than wide. The two arms use the same fabricated operator installation on
    /// purpose, so the difference is the seat and nothing else.
    #[test]
    fn the_operators_own_hooks_and_settings_survive_the_install() {
        let machine = Machine::new("cp7-merge");
        machine.operator_file(
            "config.toml",
            "model = \"gpt-5\"\n\
             [features]\n\
             hooks = false\n\
             [[hooks.PreToolUse]]\n\
             matcher = \"shell\"\n\
             [[hooks.PreToolUse.hooks]]\n\
             type = \"command\"\n\
             command = \"/usr/bin/true\"\n\
             [[hooks.SessionStart]]\n\
             [[hooks.SessionStart.hooks]]\n\
             type = \"command\"\n\
             command = \"/usr/bin/false\"\n",
        );
        machine.seed_for_the_operator("worker-1").expect("seed");
        let notices = machine.guard_for_the_operator("worker-1", &a_root(&machine));

        let doc = machine.seeded("worker-1");
        assert_eq!(doc["model"].as_str(), Some("gpt-5"), "an unrelated setting survived");
        assert!(
            doc["hooks"]["SessionStart"].is_array_of_tables()
                || doc["hooks"]["SessionStart"].is_array(),
            "another event's hooks survived: {doc}",
        );

        let entries = machine.hook_entries("worker-1");
        assert_eq!(entries.len(), 1, "the operator's entry alone: {entries:#?}");
        assert!(!entry_is_ours(&entries[0], &CODEX_SPEC.guardrail), "theirs, unmodified");
        assert_eq!(doc["features"]["hooks"].as_bool(), Some(false), "their setting stands");
        assert!(notices.iter().all(|(_, text)| !text.contains("features.hooks")), "{notices:#?}",);
    }

    /// **The assertion C49 turns on: a fenced pane's `hooks` table holds only
    /// hooks fleetor wrote** (#46).
    ///
    /// The bypass this seat's argv carries trusts *every hook in the document*, so
    /// "the document is ours" is not a nicety — it is the entire reason trusting it
    /// is narrow. The operator installation here is deliberately loud: a
    /// `PreToolUse` hook, a hook on a *second* event that a `PreToolUse`-only merge
    /// would have left behind, and a stale trust record whose key names their own
    /// `config.toml`.
    ///
    /// **The direction is asserted, not assumed.** The same seed on the same
    /// machine is measured before and after, and what a fenced pane may execute
    /// comes out strictly smaller.
    #[test]
    fn a_fenced_seat_runs_only_hooks_the_fleet_wrote_and_therefore_trusts_them() {
        let machine = Machine::new("cp7-owns");
        machine.operator_file(
            "config.toml",
            "model = \"gpt-5\"\n\
             [[hooks.PreToolUse]]\n\
             matcher = \"shell\"\n\
             [[hooks.PreToolUse.hooks]]\n\
             type = \"command\"\n\
             command = \"/usr/bin/true\"\n\
             [[hooks.SessionStart]]\n\
             [[hooks.SessionStart.hooks]]\n\
             type = \"command\"\n\
             command = \"/usr/bin/false\"\n\
             [hooks.state.\"/home/them/.codex/config.toml:pre_tool_use:0:0\"]\n\
             state = \"trusted\"\n",
        );
        machine.seed("worker-1").expect("seed");

        // What the pane could have executed before checkpoint 7 ran: the seed is a
        // snapshot of the operator's, so their two hooks are in it.
        let inherited = inherited_hooks(&machine.seeded("worker-1"), &CODEX_SPEC.guardrail);
        assert_eq!(
            inherited.len(),
            2,
            "the fixture has to actually carry hooks or this test proves nothing: {inherited:#?}",
        );

        let notices = machine.guard("worker-1", &a_root(&machine));
        let doc = machine.seeded("worker-1");

        // **The whole table is ours.** Every entry under every event, not just
        // `PreToolUse`: the bypass does not distinguish between events.
        let hooks = doc.as_table().get("hooks").and_then(Item::as_table_like).expect("a table");
        for (event, _) in hooks.iter() {
            assert_eq!(
                event, CODEX_SPEC.guardrail.hook_event,
                "a fenced pane's hooks table carries only our event: {doc}",
            );
        }
        let entries = machine.hook_entries("worker-1");
        assert_eq!(entries.len(), 1, "exactly one entry, and it is ours: {entries:#?}");
        assert!(entry_is_ours(&entries[0], &CODEX_SPEC.guardrail));
        assert!(machine.our_command("worker-1").contains(crate::guardrail::HOOK_FILE));
        assert!(
            inherited_hooks(&doc, &CODEX_SPEC.guardrail).is_empty(),
            "nothing of theirs is left for the bypass to trust: {doc}",
        );

        // Their stale trust record went with it: its key names *their* config.toml
        // and it would be a record about a hook this pane does not have.
        assert!(
            hooks.get(HOOK_STATE_TABLE).is_none(),
            "the inherited trust record is gone too: {doc}",
        );

        // **The surface narrowed rather than widened**, which is the property C49
        // said to check rather than assume.
        assert!(
            entries.len() < 1 + inherited.len(),
            "a fenced pane may now execute strictly fewer hooks than the seed carried",
        );

        // **No Error, and the reason is that the guardrail now fires** — #31's line
        // is removed because the gap closed, not because it was inconvenient.
        assert!(
            !notices.iter().any(|(level, _)| *level == NoticeLevel::Error),
            "the untrusted Error is gone on this seat: {notices:#?}",
        );
        assert!(
            notices.iter().any(|(level, text)| *level == NoticeLevel::Info
                && text.contains("owns this pane's `hooks` table")
                && text.contains(BYPASS_HOOK_TRUST)),
            "the override gets its Activity feed line, like every other one (C21): {notices:#?}",
        );

        // **And the cost is stated to the operator by name** — their hooks do not
        // run here, and that is a real loss of a real feature.
        assert!(
            notices.iter().any(|(level, text)| *level == NoticeLevel::Warn
                && text.contains("your codex hooks did not apply")
                && text.contains("PreToolUse (1)")
                && text.contains("SessionStart (1)")),
            "the dropped hooks are named: {notices:#?}",
        );

        // The argv half. Without it the table would be owned and still silent.
        assert!(
            codex().command_args(&Seat::new("")).iter().any(|a| a == BYPASS_HOOK_TRUST),
            "a fenced seat's codex is told to run its hooks without a trust record",
        );
    }

    /// **The orchestrator gets no bypass** (#46, C49). It keeps its own trust
    /// decisions because there is a human in it to answer codex's prompt, and
    /// because its hooks are the operator's rather than the fleet's — trusting the
    /// document there would trust something fleetor did not write.
    #[test]
    fn the_operators_own_seat_is_never_handed_the_bypass() {
        assert!(
            codex()
                .command_args(&Seat::new("").for_the_operator())
                .iter()
                .all(|a| a != BYPASS_HOOK_TRUST),
            "the operator's own pane answers hook trust itself",
        );
        // And the asymmetry is the seat's, not the posture's: a seat that carries a
        // permission mode and is not the operator's is one fleetor drives.
        assert!(codex()
            .command_args(&Seat::new("").with_permission_mode("acceptEdits"))
            .iter()
            .any(|a| a == BYPASS_HOOK_TRUST),);
        // **The same asymmetry on a reopen** (WP-29 gap 1). Before the fix this
        // held for the wrong reason: `resume_args` handed nobody the bypass,
        // including the four seats whose guardrail depends on it.
        assert!(
            codex()
                .resume_args(&Seat::new("").for_the_operator(), "SESSION-XYZ")
                .expect("codex resumes")
                .iter()
                .all(|a| a != BYPASS_HOOK_TRUST),
            "the operator's own pane answers hook trust itself on a reopen too",
        );
    }

    /// **A reopened codex pane comes back as the pane it was** (WP-29 gap 1).
    ///
    /// `resume_args` ignored its [`Seat`] entirely until then, so a reopened
    /// worker lost two things a fresh one has: the model the fleet chose for it,
    /// and [`BYPASS_HOOK_TRUST`] — without which the fleet's own `PreToolUse`
    /// hook is silently skipped (C46, C48) and the pane's write guardrail is
    /// gone. R13 guarantees nothing in the pane reports either.
    ///
    /// The flags are asserted here rather than only in conformance because the
    /// *spelling* is this vendor's: both are accepted after the `resume`
    /// subcommand at 0.153.4, checked against `codex resume --help`.
    #[test]
    fn a_reopened_seat_keeps_its_model_and_its_bypass() {
        let argv = codex()
            .resume_args(&Seat::new("BRIEF").with_model("gpt-5-codex"), "SESSION-XYZ")
            .expect("codex resumes");

        // The subcommand still leads, and the id still reaches the vendor.
        assert_eq!(argv.first().map(String::as_str), Some("resume"));
        assert_eq!(argv.get(1).map(String::as_str), Some("SESSION-XYZ"));

        assert!(
            argv.windows(2).any(|w| w[0] == "--model" && w[1] == "gpt-5-codex"),
            "the seat's model rides along: {argv:?}",
        );
        assert!(
            argv.iter().any(|a| a == BYPASS_HOOK_TRUST),
            "a fenced seat's guardrail survives the reopen: {argv:?}",
        );
        // A brief here would land on `codex resume`'s `[PROMPT]` positional.
        assert!(!argv.iter().any(|a| a.contains("BRIEF")), "no brief in a reopen's argv: {argv:?}",);
    }

    /// A relaunch must not accumulate a copy of our hook per launch — every one of
    /// them would run, and the operator would read five identical refusals.
    #[test]
    fn installing_twice_leaves_exactly_one_of_ours() {
        let machine = Machine::new("cp7-twice");
        machine.seed("worker-1").expect("seed");
        for _ in 0..3 {
            machine.guard("worker-1", &a_root(&machine));
        }
        let entries = machine.hook_entries("worker-1");
        assert_eq!(entries.len(), 1, "three installs, one hook: {entries:#?}");
        machine.our_command("worker-1"); // asserts exactly one of ours

        // And a re-seed between installs — the merge path a target switch takes —
        // does not strand a second copy either.
        machine.seed("worker-1").expect("re-seed");
        machine.guard("worker-1", &a_root(&machine));
        assert_eq!(machine.hook_entries("worker-1").len(), 1);

        // **On the operator's own seat, an entry an earlier build left is removed**
        // (D-452).
        machine.seed_for_the_operator("orch").expect("seed");
        machine.guard("orch", &a_root(&machine));
        assert_eq!(machine.hook_entries("orch").len(), 1);
        for _ in 0..3 {
            machine.guard_for_the_operator("orch", &a_root(&machine));
        }
        assert!(machine.hook_entries("orch").is_empty(), "the stale entry is gone");
    }

    /// **Tier 1.7, at the seam that could break it.** The roots are the caller's,
    /// and nothing on the spec or in this module can reach them — so the strongest
    /// available assertion is that the roots which arrive are the roots installed,
    /// and that a worker's do not include the operator's own checkout.
    #[test]
    fn the_installed_roots_are_the_callers_and_the_harness_cannot_widen_them() {
        let machine = Machine::new("cp7-roots");
        machine.seed("worker-1").expect("seed");
        let roots = a_root(&machine);
        machine.guard("worker-1", &roots);

        let command = machine.our_command("worker-1");
        let installed: Vec<&str> = command
            .split(" --root ")
            .skip(1)
            .map(|rest| rest.split(" --").next().unwrap_or(rest).trim_matches('\''))
            .collect();
        assert_eq!(
            installed,
            roots.iter().map(|r| r.to_string_lossy().into_owned()).collect::<Vec<_>>(),
            "every root installed is one the caller computed, in order, and no other",
        );
        assert!(
            !command.contains(&format!("--root '{}'", machine.operator_home().display())),
            "a codex pane may not write in the operator's own home: {command}",
        );
    }

    /// **The decision, through the artifact a real install wrote** — the arm
    /// `tests/write_guardrail.rs` runs for Claude Code, run here for codex because
    /// codex is not registered and `place` cannot produce one of its panes yet.
    ///
    /// No vendor binary and no tokens: the command is pulled out of the installed
    /// `config.toml`, handed to a real `sh`, and fed a real `PreToolUse` payload in
    /// codex's own field names. What it proves is the two acceptance criteria that
    /// do not need `codex` running — a write outside the worktree is refused with a
    /// reason, and the refusal reaches the journal the Activity feed drains.
    #[test]
    fn a_codex_write_outside_the_worktree_is_refused_and_reaches_the_activity_feed() {
        use std::io::Write as _;

        let machine = Machine::new("cp7-decision");
        machine.seed("worker-1").expect("seed");
        std::fs::create_dir_all(machine.root.join("_shell")).expect("a shell dir");
        machine.guard("worker-1", &a_root(&machine));
        let command = machine.our_command("worker-1");
        let journal = machine.root.join("_shell").join("guardrail.jsonl");

        let ask = |tool: &str, input: serde_json::Value| -> Option<String> {
            let payload = serde_json::json!({
                "hook_event_name": "PreToolUse",
                "cwd": machine.cwd().display().to_string(),
                "tool_name": tool,
                "tool_input": input,
            });
            let mut child = std::process::Command::new("sh")
                .arg("-c")
                .arg(&command)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .expect("the installed command must be runnable");
            child
                .stdin
                .take()
                .expect("stdin")
                .write_all(payload.to_string().as_bytes())
                .expect("the payload");
            let out = child.wait_with_output().expect("the hook exits");
            assert!(out.status.success(), "the hook must exit cleanly: {out:?}");
            let answer: serde_json::Value =
                serde_json::from_slice(&out.stdout).expect("the hook must answer JSON");
            answer
                .get("hookSpecificOutput")
                .filter(|h| h["permissionDecision"] == serde_json::json!("deny"))
                .map(|h| h["permissionDecisionReason"].as_str().unwrap_or_default().to_string())
        };

        // Inside its own worktree: allowed. Asserted alongside the refusal for
        // C41(d)'s reason — a guardrail that refused everything would pass the
        // arm below perfectly while shipping a worker that cannot work.
        assert_eq!(
            ask("Bash", serde_json::json!({ "command": "touch newfile.rs" })),
            None,
            "a worker must be able to write in its own worktree",
        );
        // A tool codex has that this guardrail does not police is let through by
        // name rather than guessed at — the hook is registered for every tool.
        assert_eq!(ask("Read", serde_json::json!({ "path": "/etc/hosts" })), None);
        // A codex *wire* name is not a hook name — `exec_command` arrives as
        // `Bash` — so one sent verbatim is unrecognised and permitted, which is
        // the rule rather than an oversight.
        assert_eq!(
            ask("exec_command", serde_json::json!({ "command": "echo x > /Users/somebody/n" })),
            None,
        );

        let why =
            ask("Bash", serde_json::json!({ "command": "echo x > /Users/somebody/notes.txt" }))
                .expect("a write outside every root must be refused");
        assert!(why.contains("/Users/somebody/notes.txt"), "it names the path: {why}");
        assert!(why.contains("worker-1"), "and whose workspace it is outside of: {why}");
        assert!(why.contains("This check is about writes only"), "and what the rule is: {why}");
        assert!(
            !why.trim().is_empty(),
            "codex rejects a denial whose reason is empty, and lets the write through",
        );

        // The structured half: codex's own edit tool names its destination.
        assert!(
            ask("apply_patch", serde_json::json!({ "path": "/Users/somebody/CLAUDE.md" }))
                .is_some(),
            "apply_patch must be refused outside the roots",
        );

        // **And it reached the feed.** The journal is the fleet's one file for
        // every harness, so a codex refusal lands on the Activity view through the
        // same drain a Claude Code refusal does — which is the acceptance criterion
        // that the record does not go quiet for half the fleet.
        let written = std::fs::read_to_string(&journal).expect("the journal the hook was given");
        assert!(written.contains("worker-1"), "{written}");
        assert!(written.contains("notes.txt"), "{written}");
        let notices = crate::guardrail::Journal::fresh(journal.clone());
        drop(notices);
        std::fs::write(&journal, &written).expect("restore");
        let mut feed = crate::guardrail::Journal::fresh(journal.clone());
        std::fs::write(&journal, &written).expect("the run's own lines");
        let lines = feed.drain();
        assert!(
            lines.iter().any(|(level, text)| *level == NoticeLevel::Warn
                && text.contains("worker-1")
                && text.contains("notes.txt")),
            "a codex refusal must become an Activity notice like any other: {lines:#?}",
        );
    }

    // --- the diagnostic probe (WP-25 #34; C8, C14) ------------------------------

    /// One `auth.credentials` reading, in the vendor's own report shape.
    ///
    /// **Recorded from `codex-cli 0.153.4`, not invented.** Every field spelled
    /// here was read off a real `codex doctor --json` against a fabricated
    /// `CODEX_HOME`, which is what lets the three shapes be exercised on a machine
    /// with no codex on it at all — and what lets the vendor tier's arm assert the
    /// *same* readings against the real binary, so a vendor that renames one of
    /// these fails there rather than passing quietly here.
    fn recorded(status: &str, summary: &str, details: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "codexVersion": "0.153.4",
            "checks": {
                "auth.credentials": { "status": status, "summary": summary, "details": details },
                "sandbox.helpers": { "status": "ok", "details": {
                    "filesystem sandbox": "restricted",
                    "network sandbox": "restricted",
                    "approval policy": "OnRequest",
                }},
                "network.websocket_reachability": { "details": { "provider name": "loopback" }},
                "config.load": { "details": { "model provider": "loop", "model": "gpt-5-codex" }},
            }
        })
    }

    /// **All three of C14's auth shapes count as logged in, and each is named.**
    ///
    /// The readings are the vendor tier's
    /// `the_operators_own_seat_authenticates_and_a_fenced_seat_holds_nothing_of_the_operators`
    /// exactly — a subscription plan reads `stored auth mode = chatgpt`, a stored
    /// key reads `api_key`, and a named custom provider names the variable it
    /// authenticates through. That arm proves the vendor produces them; this one
    /// proves the gate reads all three as a login rather than only the shape the
    /// machine it was written on happened to have.
    #[test]
    fn all_three_auth_shapes_count_as_logged_in_and_are_named_individually() {
        let plan = login_state(
            &recorded(
                "ok",
                "auth is configured",
                serde_json::json!({
                    "stored auth mode": "chatgpt", "stored ChatGPT tokens": "true",
                }),
            ),
            Some("loopback"),
        );
        assert_eq!(
            plan,
            LoginState::LoggedIn(AccountShape::SubscriptionPlan { plan: None }),
            "a subscription plan is a login (C14), and 0.153.4 reports no tier",
        );
        assert_eq!(plan.caveat(), Some(super::super::harness::REACHABILITY_NOT_AUTHORIZATION));

        let key = login_state(
            &recorded(
                "ok",
                "auth is configured",
                serde_json::json!({
                    "stored auth mode": "api_key", "stored API key": "true",
                }),
            ),
            Some("loopback"),
        );
        assert_eq!(key, LoginState::LoggedIn(AccountShape::ApiKey), "a stored key is a login");

        let custom = login_state(
            &recorded(
                "ok",
                "auth is provided by the active model provider",
                serde_json::json!({
                    "provider auth env var": "OPERATORS_SHELL_KEY (present)",
                }),
            ),
            Some("the operator's own"),
        );
        assert_eq!(
            custom,
            LoginState::LoggedIn(AccountShape::CustomProvider {
                name: "the operator's own".to_string(),
                env_var: Some("OPERATORS_SHELL_KEY".to_string()),
            }),
            "a named custom provider is a login, and the name is the operator's own (C2, C9)",
        );

        // Three shapes, three sentences. A gate that said "logged in" three times
        // would tell an operator nothing about which credential a click spends.
        let displayed: Vec<String> = [&plan, &key, &custom]
            .iter()
            .map(|state| match state {
                LoginState::LoggedIn(shape) => shape.display(),
                other => panic!("{other:?} is not a login"),
            })
            .collect();
        assert_eq!(
            displayed,
            vec![
                "subscription plan".to_string(),
                "API key".to_string(),
                "the operator's own (custom provider, via $OPERATORS_SHELL_KEY)".to_string(),
            ],
        );
    }

    /// **The one refusal is no usable credential at all** (C14).
    ///
    /// Two readings that must *not* refuse are asserted beside it, because each was
    /// measured as a passing installation on 0.153.4 and each would be refused by
    /// the obvious implementation: an ambient key with no stored file, and a
    /// provider that needs no credential.
    #[test]
    fn the_gate_refuses_only_when_the_vendor_resolved_no_credential_at_all() {
        let none = login_state(
            &recorded("fail", "no Codex credentials were found", serde_json::json!({})),
            Some("loopback"),
        );
        assert_eq!(
            none,
            LoginState::NoCredential {
                summary: "no Codex credentials were found".to_string(),
                provider_key: None
            },
            "the vendor's own sentence is the operator's most actionable line",
        );
        assert_eq!(none.caveat(), None, "there is nothing to caveat about a refusal");

        // A named provider whose variable is *missing* is the same refusal, and the
        // only thing separating it from the login above is the suffix.
        let missing = login_state(
            &recorded(
                "fail",
                "active model provider auth env var is missing",
                serde_json::json!({
                    "provider auth env var": "FLEETOR_CODEX_KEY (missing)",
                }),
            ),
            Some("fleetor"),
        );
        assert!(matches!(missing, LoginState::NoCredential { .. }), "{missing:?}");

        let ambient = login_state(
            &recorded(
                "ok",
                "auth is configured",
                serde_json::json!({
                    "auth env vars present": "CODEX_API_KEY",
                }),
            ),
            None,
        );
        assert_eq!(
            ambient,
            LoginState::LoggedIn(AccountShape::ApiKey),
            "an ambient key with no stored file is a login the vendor honours (#29)",
        );

        let free = login_state(
            &recorded(
                "ok",
                "OpenAI auth is not required for the active model provider",
                serde_json::json!({}),
            ),
            Some("a local endpoint"),
        );
        assert_eq!(
            free,
            LoginState::LoggedIn(AccountShape::CustomProvider {
                name: "a local endpoint".to_string(),
                env_var: None,
            }),
            "a provider that needs no credential is usable, and refusing it would be \
             story 9 at the gate",
        );
    }

    /// **The model list is the vendor's catalog resolution, filtered its way.**
    ///
    /// `visibility` and `priority` are codex's own fields; an entry it marks `hide`
    /// is one it does not offer in its own picker. The fixture is the real shape
    /// `codex debug models` emits, with the ordering deliberately scrambled so the
    /// sort is measured rather than coincidental.
    #[test]
    fn the_model_list_is_what_the_vendor_would_offer_in_the_vendors_own_order() {
        let report = serde_json::json!({ "models": [
            { "slug": "gpt-5.2", "display_name": "GPT-5.2", "visibility": "list", "priority": 29 },
            { "slug": "gpt-6-astra", "display_name": "GPT-6-Astra", "visibility": "list", "priority": 1 },
            { "slug": "gpt-5.4", "display_name": "GPT-5.4", "visibility": "hide", "priority": 16 },
            { "slug": "gpt-5.5", "display_name": "GPT-5.5", "visibility": "list", "priority": 12 },
        ]});
        let listed = listed_models(&report);
        assert_eq!(
            listed.iter().map(|m| m.slug.as_str()).collect::<Vec<_>>(),
            vec!["gpt-6-astra", "gpt-5.5", "gpt-5.2"],
            "the hidden entry is not an option and the vendor's priority is the order",
        );
        assert_eq!(
            listed.iter().map(|m| m.display_name.as_str()).collect::<Vec<_>>(),
            vec!["GPT-6-Astra", "GPT-5.5", "GPT-5.2"],
            "a picker needs the name a human recognises beside the slug the argv takes",
        );
        assert!(listed_models(&serde_json::json!({})).is_empty(), "no catalog is no options");
    }

    /// **A machine with no codex is an ordinary machine**, and the gate says so
    /// rather than reporting a broken installation.
    ///
    /// This runs the production probe against a binary that does not exist, which
    /// is the one arm of `diagnose` that needs no vendor at all — and it is the
    /// arm that would otherwise be discovered by an operator who has never
    /// installed codex.
    #[test]
    fn a_machine_without_the_vendor_reports_not_installed_and_never_a_failure() {
        let nowhere = std::env::temp_dir().join("fleetor-no-such-codex-binary");
        let readiness = diagnose(&Installation { binary: Some(&nowhere), ..Default::default() });
        assert_eq!(readiness.login, LoginState::NotInstalled);
        assert!(readiness.models.is_empty(), "nothing to offer and nothing guessed (M2)");
        assert_eq!(readiness.posture, ResolvedPosture::default());
        assert!(
            std::ptr::eq(readiness.harness, codex().spec()),
            "it is still codex that is absent"
        );

        let lines = readiness.notices();
        assert_eq!(lines.len(), 1, "one sentence, no posture and no caveat: {lines:#?}");
        assert_eq!(lines[0].0, NoticeLevel::Info, "not having a vendor is not a warning");
        assert!(lines[0].1.contains("not installed"), "{}", lines[0].1);
    }

    /// A turn of several model calls: `turn_token_usage` sums them, and only the
    /// last call's own `usage` is what the context holds.
    #[test]
    fn a_codex_turn_of_many_calls_reads_its_last_call_not_their_sum() {
        let call = |this_call: u64, turn_so_far: u64| {
            serde_json::json!({
                "type": "token_usage_record",
                "payload": {
                    "usage": { "total_tokens": this_call },
                    "turn_token_usage": { "total_tokens": turn_so_far },
                    "thread_token_usage": { "total_tokens": turn_so_far }
                }
            })
            .to_string()
        };
        let rollout = [call(15_000, 15_000), call(16_500, 31_500), call(18_294, 49_794)].join("\n");
        assert_eq!(last_turn_total_tokens(&rollout), Some(18_294));
    }

    // --- spend (WP-34, D-165) ---

    fn spend_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-codex-spend-{}-{name}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn thread_store(dir: &Path, rows: &[(&str, i64)]) {
        let conn = rusqlite::Connection::open(dir.join(STATE_DB)).unwrap();
        conn.execute(
            "CREATE TABLE threads (id TEXT PRIMARY KEY, tokens_used INTEGER NOT NULL)",
            [],
        )
        .unwrap();
        for (id, used) in rows {
            conn.execute("INSERT INTO threads VALUES (?1, ?2)", rusqlite::params![id, used])
                .unwrap();
        }
    }

    /// Each thread's own total is the figure, with no price.
    #[test]
    fn codex_spend_is_each_threads_tokens_used_and_never_a_price() {
        let dir = spend_dir("threads");
        thread_store(&dir, &[("t1", 8_102_193), ("t2", 40)]);
        let ledger = CODEX.read_spend(&dir).unwrap();
        let totals: Vec<(String, u64)> =
            ledger.sessions.iter().map(|s| (s.id.clone(), s.tokens.total)).collect();
        assert_eq!(totals, [("t1".to_string(), 8_102_193), ("t2".to_string(), 40)]);
        assert!(ledger.sessions.iter().all(|s| s.usd.is_none()) && !ledger.priced);
        assert_eq!(ledger.unit, "tokens used (vendor)");
    }

    /// Cached input is inside codex's input, a response is one call however many
    /// rollouts hold it, and the total that restarts at a compaction is not read.
    #[test]
    fn tokens_since_sums_each_response_once_across_threads() {
        let dir = spend_dir("since");
        let record = |id: &str, at: &str, input: u64, cached: u64, output: u64| {
            serde_json::json!({ "timestamp": at, "type": "token_usage_record", "payload": {
                "response_id": id, "usage": { "input_tokens": input,
                "cached_input_tokens": cached, "output_tokens": output,
                "reasoning_output_tokens": 1 } } })
            .to_string()
        };
        let at = "2026-12-24T19:50:45.853Z";
        let compacted = r#"{"timestamp":"2026-12-24T19:50:46.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":18560}}}}"#;
        let one = [
            record("r0", "2026-12-24T19:00:00.000Z", 999, 0, 999),
            record("r1", at, 100, 80, 5),
            compacted.to_string(),
        ];
        let two = [record("r1", at, 100, 80, 5), record("r2", at, 50, 0, 6)];
        let conn = rusqlite::Connection::open(dir.join(STATE_DB)).unwrap();
        conn.execute("CREATE TABLE threads (rollout_path TEXT)", []).unwrap();
        for (name, lines) in [("a.jsonl", one.join("\n")), ("b.jsonl", two.join("\n"))] {
            let path = dir.join(name);
            std::fs::write(&path, lines).unwrap();
            conn.execute("INSERT INTO threads VALUES (?1)", [path.to_str().unwrap()]).unwrap();
        }
        let since = crate::placement::claude_code::iso_ms(at).unwrap();
        let count = CODEX.tokens_since(&dir, since).unwrap();
        assert_eq!(count, TokenCount { input: 70, cached: 80, output: 11 });
    }

    #[test]
    fn codex_spend_for_a_seat_with_no_store_or_no_thread_is_unavailable() {
        let none = spend_dir("none");
        assert!(matches!(CODEX.read_spend(&none), Err(SpendGap::Unavailable(_))));
        let empty = spend_dir("empty");
        thread_store(&empty, &[]);
        assert!(matches!(CODEX.read_spend(&empty), Err(SpendGap::Unavailable(_))));
        let junk = spend_dir("junk");
        std::fs::write(junk.join(STATE_DB), b"not a database at all, not even close").unwrap();
        assert!(matches!(CODEX.read_spend(&junk), Err(SpendGap::Unreadable(_))));
    }
}

// --- chat (D-383, docs/notes/chat-view-notes.md) ---------------------------------

/// Chat from a rollout's completed items; cards appear when a call finishes,
/// which is when codex writes them.
fn chat_items(line: &str, id: &str) -> Vec<crate::chat::ChatItem> {
    use crate::chat::{clip, Body, ChatItem};
    use serde_json::Value as Json;
    if !line.contains(r#""type":"event_msg""#) {
        return Vec::new();
    }
    let Ok(entry) = serde_json::from_str::<Json>(line) else { return Vec::new() };
    let payload = &entry["payload"];
    let text_of = |content: &Json| {
        content
            .as_array()
            .map(|parts| {
                parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n")
            })
            .unwrap_or_default()
    };
    match payload["type"].as_str().unwrap_or_default() {
        "turn_aborted" => vec![ChatItem::new(id, Body::Divider { text: "Interrupted".into() })],
        "error" => {
            let text = payload["message"].as_str().unwrap_or("codex reported an error").to_string();
            vec![ChatItem::new(id, Body::Error { text })]
        }
        "item_completed" => {
            let item = &payload["item"];
            let key = item["id"].as_str().map(str::to_string).unwrap_or_else(|| id.to_string());
            match item["type"].as_str().unwrap_or_default() {
                "UserMessage" => {
                    let text = text_of(&item["content"]);
                    if text.starts_with('<') {
                        return Vec::new();
                    }
                    crate::chat::split_frames(&text, &key)
                }
                "AgentMessage" => {
                    let text = text_of(&item["content"]);
                    let text = text.trim();
                    if text.is_empty() {
                        return Vec::new();
                    }
                    vec![ChatItem::new(key, Body::Assistant { text: text.to_string() })]
                }
                "CommandExecution" => {
                    let command = match &item["command"] {
                        Json::Array(parts) => {
                            parts.iter().filter_map(|p| p.as_str()).collect::<Vec<_>>().join(" ")
                        }
                        other => other.as_str().unwrap_or_default().to_string(),
                    };
                    let what = command.lines().next().unwrap_or_default().to_string();
                    let failed = item["status"].as_str() == Some("failed")
                        || item["exit_code"].as_i64().is_some_and(|c| c != 0);
                    let output = clip(item["aggregated_output"].as_str().unwrap_or_default());
                    vec![
                        ChatItem::new(key.clone(), Body::Tool { name: "ran".into(), what }),
                        ChatItem::new(key, Body::ToolDone { failed, output }),
                    ]
                }
                "FileChange" => {
                    let paths: Vec<String> = item["changes"]
                        .as_object()
                        .map(|m| m.keys().cloned().collect())
                        .unwrap_or_default();
                    let what = match paths.len() {
                        0 => String::new(),
                        1 => paths[0].clone(),
                        n => format!("{} +{}", paths[0], n - 1),
                    };
                    let failed = item["status"].as_str() == Some("failed");
                    vec![
                        ChatItem::new(key.clone(), Body::Tool { name: "edited".into(), what }),
                        ChatItem::new(key, Body::ToolDone { failed, output: String::new() }),
                    ]
                }
                // `/compact`, measured on 0.167.0; `/clear` opens a new rollout instead.
                "ContextCompaction" => {
                    vec![ChatItem::new(key, Body::Divider { text: "Context compacted".into() })]
                }
                "CollabAgentToolCall" => {
                    let what = item["tool"].as_str().unwrap_or_default().to_string();
                    let failed = item["status"].as_str() == Some("failed");
                    vec![
                        ChatItem::new(key.clone(), Body::Tool { name: "agent".into(), what }),
                        ChatItem::new(key, Body::ToolDone { failed, output: String::new() }),
                    ]
                }
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod chat_tests {
    use super::chat_items;
    use crate::chat::Body;

    fn bodies(line: &str) -> Vec<(String, Body)> {
        chat_items(line, "7").into_iter().map(|i| (i.id, i.body)).collect()
    }

    #[test]
    fn completed_items_become_chat_items() {
        assert_eq!(
            bodies(
                r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","id":"u1","content":[{"type":"text","text":"[fleet · orch] take #3"}]}}}"#
            ),
            vec![(
                "u1:f0".into(),
                Body::Fleet { from: "orch".into(), to_all: false, text: "take #3".into() }
            )]
        );
        assert_eq!(
            bodies(
                r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"AgentMessage","id":"a1","content":[{"type":"Text","text":"Done."}]}}}"#
            ),
            vec![("a1".into(), Body::Assistant { text: "Done.".into() })]
        );
        assert_eq!(
            bodies(
                r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"CommandExecution","id":"c1","command":["cargo","test"],"exit_code":101,"status":"completed","aggregated_output":"1 failed"}}}"#
            ),
            vec![
                ("c1".into(), Body::Tool { name: "ran".into(), what: "cargo test".into() }),
                ("c1".into(), Body::ToolDone { failed: true, output: "1 failed".into() }),
            ]
        );
        assert_eq!(
            bodies(
                r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"FileChange","id":"f1","status":"completed","changes":{"src/a.rs":{},"src/b.rs":{}}}}}"#
            )[0],
            ("f1".into(), Body::Tool { name: "edited".into(), what: "src/a.rs +1".into() })
        );
        assert_eq!(
            bodies(
                r#"{"type":"event_msg","payload":{"type":"turn_aborted","reason":"interrupted"}}"#
            ),
            vec![("7".into(), Body::Divider { text: "Interrupted".into() })]
        );
        assert_eq!(
            bodies(
                r#"{"type":"event_msg","payload":{"type":"item_completed","thread_id":"t","turn_id":"u","started_at_ms":1,"completed_at_ms":2,"item":{"type":"ContextCompaction","id":"cc1"}}}"#
            ),
            vec![("cc1".into(), Body::Divider { text: "Context compacted".into() })]
        );
    }

    #[test]
    fn duplicates_and_context_are_skipped() {
        for line in [
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"hi"}]}}"#,
            r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"<environment_context>x</environment_context>"}]}}}"#,
            r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"Reasoning","summary_text":[]}}}"#,
            r#"{"type":"event_msg","payload":{"type":"token_count","rate_limits":{}}}"#,
            "not json",
        ] {
            assert!(bodies(line).is_empty(), "{line}");
        }
    }
}

#[cfg(test)]
mod chat_smoke {
    /// `CHAT_SMOKE=<rollout.jsonl> cargo test --lib codex::chat_smoke -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn counts_a_real_rollout() {
        let Ok(path) = std::env::var("CHAT_SMOKE") else { return };
        let page = crate::chat::read_page(std::path::Path::new(&path), None, |l, id| {
            super::chat_items(l, id)
        })
        .unwrap();
        let mut counts = std::collections::BTreeMap::<String, usize>::new();
        for item in &page.items {
            let kind = serde_json::to_value(item).unwrap()["kind"].as_str().unwrap().to_string();
            *counts.entry(kind).or_default() += 1;
        }
        println!("{counts:?}");
    }
}
