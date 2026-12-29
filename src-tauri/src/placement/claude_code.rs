//! Claude Code: its spec, its `Harness` impl, its diagnostic and every answer that knows its formats.

use std::path::{Path, PathBuf};

use fleetor_core::event::NoticeLevel;

use super::harness::*;
use crate::guardrail;

// --- Claude Code --------------------------------------------------------------

/// Claude Code — the harness every pane has run since before there was a seam,
/// and for now the only registered one.
///
/// A unit struct: everything it knows is in [`CLAUDE_CODE_SPEC`], and two of its
/// three methods delegate to `project_key` and `json_seed::seed_json_document`.
/// **Those two are Claude Code's own answers to checkpoints 14 and 4** (C31), not
/// the fleet's assumptions — which is why the contract step left them where they
/// are and deleted nothing there. They are reached through [`Harness`] and called
/// directly by no one.
///
/// It is registered *and* wired through: every literal those eight files carried
/// now comes off this spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClaudeCode;

/// Claude Code's fourteen answers, each one stating what a literal somewhere in
/// `src-tauri/src` already does.
///
/// **Where a public constant already holds the value, this names it rather than
/// repeating it** — the guardrail's hook file, the gauge's window — so those two
/// cannot drift by editing one side. The rest are literals here and pinned by
/// the `tests` module below against their originals.
pub const CLAUDE_CODE_SPEC: HarnessSpec = HarnessSpec {
    name: "claude-code",
    mark: "CC",

    // How an operator logs it in (#51). **Two steps, because its login is a
    // command inside its own session** rather than a subcommand — the move
    // `placement::mod`'s own note has named since WP-14 ("run `/login` inside that
    // pane once"), stated here so the gate can say it before a pane exists.
    //
    // The credential lands in the operator's login keychain, which #49 measured
    // and which is the reason FLEETOR does not offer to take it: a token pasted
    // into this app would not be in the keychain, and the vendor reads the
    // keychain.
    login: LoginInstruction {
        command: "claude",
        then: Some("/login"),
        credential_home: "your login keychain",
    },

    // 1 — program and base arguments. `spawn::base_command_with`.
    program: Program { bin: "claude", base_args: &[] },

    // 2 — brief carrier. `--system-prompt` replaces the vendor prompt (D-043),
    // and nothing is written into the pane's checkout.
    brief: BriefCarrier {
        argv_flag: Some("--system-prompt"),
        config_key: None,
        replaces_system_prompt: true,
        writes_into_worktree: false,
        worktree_file: None,
        worktree_header: "",
    },

    // 3 — model and permission posture. No sandbox of its own; the write
    // guardrail and the Fence are what bound a pane.
    posture: Posture {
        model_env: Some("ANTHROPIC_MODEL"),
        model_flag: None,
        // The fallback when the CLI can't be asked (D-488). The vendor's aliases,
        // which track the latest of each family.
        //
        // **Offered on a seat running the operator's own login and nowhere else.**
        // A worker on the fleet's key talks to FLEETOR's provider, where none of
        // these names resolves; the gate picks the list per credential.
        declared_models: &[
            ("fable", "Fable 5.2"),
            ("opus", "Opus 5.6"),
            ("sonnet", "Sonnet 5.6"),
            ("haiku", "Haiku 5.5"),
        ],
        permission_flag: Some("--permission-mode"),
        sandbox_keys: &[],
        // **Nothing to read back, which is an answer rather than a gap** (#37).
        // Claude Code has no sandbox of its own and publishes no diagnostic that
        // reports a resolved containment, so there is no vendor reading to compare
        // an empty `sandbox_keys` against. An expectation invented here would be a
        // tripwire with no measurement behind it.
        verified_as: &[],
        verified_against_schema: None,
        bounded_by_guardrail: false,
    },

    // 4 — config dir and its seeding. `json_seed::seed_json_document`.
    config_dir: ConfigDir {
        env_var: "CLAUDE_CONFIG_DIR",
        seed_file: ".claude.json",
        seed_keys: &["hasCompletedOnboarding"],
        seed_merges: true,
    },

    // 5 — credential wiring and the scrub. `spawn::worker_command_with`.
    credentials: Credentials {
        scrubbed_env: &[
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_DEFAULT_OPUS_MODEL",
            "ANTHROPIC_DEFAULT_SONNET_MODEL",
            // **A D-062 hole found while measuring #49, and fixed independently of
            // it** (C74). This variable overrides `/login` — the vendor's own
            // `/login` warns when it is set — so an operator carrying one in a
            // shell profile authenticates every fenced worker on their personal
            // account, silently and without the plan seat being chosen. It is
            // scrubbed for `ANTHROPIC_API_KEY`'s reason and not for this ticket's:
            // a worker reads the operator's keychain item (D-226), never a token in
            // the environment, so removing this name costs the feature nothing.
            "CLAUDE_CODE_OAUTH_TOKEN",
        ],
    },

    // 6 — config and credential isolation (C17, split per channel by C73).
    // Configuration relocates by variable; the fleet's token is a variable and
    // does not follow HOME; the *operator's* keychain entry does, transitively,
    // through a search list derived from HOME. Two channels, two answers.
    isolation: ConfigAndCredentialIsolation {
        config_env: "CLAUDE_CONFIG_DIR",
        credential_env: Some(super::spawn::ENV_CC_SECURESTORAGE_DIR),
        // **Measured, and it is macOS's fact rather than this vendor's** (C73,
        // `plan-worker-notes.md` §2): `security list-keychains` under a private
        // `HOME` returns the System keychain alone, so the entry `credential_env`
        // names is not on the search list at all. Setting that variable correctly
        // buys nothing once `HOME` has been replaced.
        operator_store_follows_home: true,
        private_home: true,
        // **Measured** (D-082): the operator's 2.1.266 binary under a private
        // `HOME` wrote 2.1.267 (200 MB) into it within 90 seconds and printed
        // "Update installed · Restart to update"; with this set, nothing. The
        // vendor's own sandbox runner sets the same variable for the same reason.
        // The session survey takes a lone digit typed into the pane (D-485).
        fenced_env: &[("DISABLE_AUTOUPDATER", "1"), ("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY", "1")],
        seeds_from_operator: false,
    },

    // 7 — write-guardrail install. The installer is `ClaudeCode::install_guardrail`
    // below, because the document is this vendor's JSON (C32); the matcher it
    // writes is `write_tools` joined with `|`, which is Claude Code's syntax for
    // the list rather than a second copy of it.
    guardrail: GuardrailInstall {
        settings_file: "settings.json",
        hook_event: "PreToolUse",
        write_tools: &["Bash", "Write", "Edit", "MultiEdit", "NotebookEdit"],
        read_tools: &["Read", "Grep", "Glob", "LS", "NotebookRead"],
        hook_file: guardrail::HOOK_FILE,
        settings_in_worktree: false,
        guards_the_operators_seat: true,
    },

    // 8 — outbound reachability. No seatbelt, so the socket is simply reachable.
    outbound: Outbound { sandboxed: false, socket_reachable: true, reachability_keys: &[] },

    // Bring-up. Claude Code reaches a composer that accepts input on its own, so
    // a pane of it is announced the moment it has a pty — which is what every
    // pane has always done, and what keeps this a widening rather than a change.
    bring_up: BringUp::AtOnce,

    // 9 — typing profile. `pty::write_paste` reads it off the pane's own harness
    // (C35). The four values were `pty`'s constants until the contract batch
    // (#23); they are Claude Code's answers rather than the pty driver's, so they
    // live here now and `pty.rs` no longer spells them at all. See the type's doc
    // for why there is no startup wait.
    //
    // `submit_gap_ms` is D-034's one delay between `fleet send` and a pty: phase 0
    // measured 0/10/30 ms and all three submit, because pty stream ordering is
    // preserved; 30 ms anyway, so the fleet does not depend on the TUI batching
    // the end marker and the CR within one input-handler tick.
    typing: TypingProfile {
        bracketed_paste: true,
        paste_start: b"\x1b[200~",
        paste_end: b"\x1b[201~",
        submit_bytes: b"\r",
        submit_gap_ms: 30,
    },

    // 10 — command-channel spellings, one row per allowlisted command.
    commands: CommandChannel { spellings: &[("/clear", "/clear"), ("/compact", "/compact")] },

    // 11 — gauge source and window. Claude Code does not publish its window,
    // so the fleet states it (D-125).
    gauge: GaugeSource { reads_transcript: true, window_tokens: Some(1_000_000) },

    // 12 — orphan-sweep names. `orphans::sweep_at`.
    orphans: OrphanNames { comm_suffixes: &["claude"] },

    // 13 — transcript location and format. `runs::harvest_transcripts` moves
    // these, which is safe because they are append-only files.
    transcript: Transcript {
        subdir: "projects",
        file_ext: "jsonl",
        format: "claude-code-jsonl",
        transport: Transport::Rename,
        depth: 1,
    },

    // 14 — project identity and trust seeding (C17). `project_key` and the
    // per-project half of `json_seed::seed_json_document`.
    project_identity: ProjectIdentityAndTrust {
        canonicalize: true,
        exact_path_match: true,
        first_run_gate: true,
        trust_file: ".claude.json",
        trust_keys: &["hasTrustDialogAccepted", "hasCompletedProjectOnboarding"],
    },

    // 15 — reopening a recorded session (WP-27, R6). `--resume <id>` takes an id
    // directly, appends to the same transcript under the same `sessionId`, and
    // does not fork. Driven under a pty in `docs/notes/reopen-spike-notes.md`.
    resume: Resume::Supported,
};

/// The macOS login-keychain item Claude Code's own `/login` writes.
///
/// **Named here rather than on the spec**, because it is not one of the fourteen:
/// the checkpoints are facts a bring-up reads, and this is the address of a store
/// only [`ClaudeCode::read_operator_login`] ever opens.
const KEYCHAIN_SERVICE: &str = "Claude Code-credentials";

/// The copy FLEETOR used to plant in a pane's config dir. D-225 forbids it, so
/// a reused config dir from an older run has it removed at seed.
const STALE_CREDENTIALS_FILE: &str = ".credentials.json";

fn remove_stale_login(config_dir: &Path) -> Result<(), String> {
    let path = config_dir.join(STALE_CREDENTIALS_FILE);
    match std::fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("remove {}: {e}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Claude Code's literals: every distinctive string its spec owns. `program.bin`,
/// `transcript.subdir`, `transcript.file_ext` and the command spellings are left
/// to conformance, being ordinary English that would fire on the fleet's own words.
const NEEDLES: &[Needle] = &[
    ("cp 2 — brief.argv_flag", "--system-prompt", |s| s.brief.argv_flag.into_iter().collect()),
    ("cp 3 — posture.model_env", "ANTHROPIC_MODEL", |s| {
        s.posture.model_env.into_iter().collect()
    }),
    ("cp 3 — posture.permission_flag", "--permission-mode", |s| {
        s.posture.permission_flag.into_iter().collect()
    }),
    ("cp 4 — config_dir.env_var", "CLAUDE_CONFIG_DIR", |s| vec![s.config_dir.env_var]),
    ("cp 4 — config_dir.seed_file", ".claude.json", |s| vec![s.config_dir.seed_file]),
    ("cp 4 — config_dir.seed_keys", "hasCompletedOnboarding", |s| {
        s.config_dir.seed_keys.to_vec()
    }),
    ("cp 5 — credentials.scrubbed_env", "ANTHROPIC_API_KEY", |s| {
        s.credentials.scrubbed_env.to_vec()
    }),
    ("cp 6 — isolation.credential_env", "CLAUDE_SECURESTORAGE_CONFIG_DIR", |s| {
        s.isolation.credential_env.into_iter().collect()
    }),
    ("cp 7 — guardrail.hook_event", "PreToolUse", |s| vec![s.guardrail.hook_event]),
    ("cp 7 — guardrail.write_tools", "MultiEdit", |s| s.guardrail.write_tools.to_vec()),
    ("cp 9 — typing.paste_start", "\x1b[200~", |s| {
        vec![std::str::from_utf8(s.typing.paste_start).unwrap_or_default()]
    }),
    ("cp 9 — typing.paste_end", "\x1b[201~", |s| {
        vec![std::str::from_utf8(s.typing.paste_end).unwrap_or_default()]
    }),
    ("cp 13 — transcript.format", "claude-code-jsonl", |s| vec![s.transcript.format]),
    ("cp 14 — project_identity.trust_file", ".claude.json", |s| {
        vec![s.project_identity.trust_file]
    }),
    ("cp 14 — project_identity.trust_keys", "hasTrustDialogAccepted", |s| {
        s.project_identity.trust_keys.to_vec()
    }),
];

impl Harness for ClaudeCode {
    fn spec(&self) -> &'static HarnessSpec {
        &CLAUDE_CODE_SPEC
    }

    fn literal_needles(&self) -> &'static [Needle] {
        NEEDLES
    }

    fn project_key(&self, cwd: &Path) -> String {
        project_key(cwd)
    }

    fn seed_config_dir(&self, seed: &Seed<'_>) -> Result<Vec<(NoticeLevel, String)>, String> {
        // Nothing to announce: this directory is the fleet's own, so no key
        // written into it is standing on top of an answer the operator gave.
        let spec = self.spec();
        // This harness keeps the first-run gate in the document it seeds, so one
        // read-modify-write covers both checkpoints. A harness that split them would
        // need two writes, and would not be sharing this implementation.
        debug_assert_eq!(
            spec.config_dir.seed_file, spec.project_identity.trust_file,
            "this seeder writes one document; a harness whose trust file differs needs its own",
        );
        super::json_seed::seed_json_document(self, seed)?;
        // The login is the operator's keychain item, reached through the worker's
        // Keychains link (D-226); nothing is written here.
        remove_stale_login(seed.config_dir)?;
        Ok(Vec::new())
    }

    fn diagnose(&self, facts: &MachineFacts<'_>) -> HarnessReadiness {
        claude_code_diagnose(facts.home, facts.path)
    }

    fn ask_models(&self, bin: &Path, at: &Installation<'_>) -> Result<Vec<ModelChoice>, String> {
        let spec = self.spec();
        let mut cmd = std::process::Command::new(bin);
        cmd.args(LIST_ARGS).current_dir(at.home.unwrap_or(Path::new("/")));
        if let Some(path) = at.path {
            cmd.env("PATH", path);
        }
        if let Some(home) = at.home {
            cmd.env("HOME", home);
        }
        if let Some(dir) = at.config_dir {
            cmd.env(spec.config_dir.env_var, dir);
        }
        for name in spec.credentials.scrubbed_env {
            cmd.env_remove(name);
        }
        cmd.envs(spec.isolation.fenced_env.iter().copied());
        let out = output_within(&mut cmd, LIST_REQUEST, ASK_LIMIT).map_err(|e| e.to_string())?;
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .find(|report| report["type"] == "control_response")
            .map(|report| listed_models(&report))
            .ok_or_else(|| "no control_response".to_string())
    }

    fn read_usage(
        &self,
        source: &crate::context_gauge::TranscriptSource,
    ) -> Option<crate::context_gauge::UsageReading> {
        jsonl_usage(source)
    }

    fn read_attention(
        &self,
        source: &crate::context_gauge::TranscriptSource,
        spawned: std::time::SystemTime,
    ) -> Option<crate::attention::TranscriptTurn> {
        let path =
            latest_transcript(&project_dir(source), source.harness.spec().transcript.file_ext)?;
        if std::fs::metadata(&path).and_then(|m| m.modified()).ok()? < spawned {
            return None;
        }
        let tail = read_tail(&path, ATTENTION_TAIL_BYTES)?;
        match last_turn_verdict(&tail) {
            Some(verdict) => Some(crate::attention::TranscriptTurn::Failed(verdict)),
            None => last_turn_ended(&tail).then_some(crate::attention::TranscriptTurn::Ended),
        }
    }

    /// Pending until the transcript has a `user` line timestamped after the
    /// marker: the tool result an allow, a deny or an Esc writes (D-453).
    fn read_permission(&self, source: &crate::context_gauge::TranscriptSource) -> Option<String> {
        let marker = source.config_dir.join(PERMISSION_FILE);
        let asked = std::fs::metadata(&marker).and_then(|m| m.modified()).ok()?;
        let asked_ms = asked.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
        if let Some(t) = latest_transcript(&project_dir(source), self.spec().transcript.file_ext) {
            let written = std::fs::metadata(&t).and_then(|m| m.modified()).ok();
            if written.is_some_and(|w| w > asked)
                && read_tail(&t, ATTENTION_TAIL_BYTES)
                    .is_some_and(|tail| answered_after(&tail, asked_ms))
            {
                return None;
            }
        }
        permission_ask(&std::fs::read_to_string(marker).ok()?, &source.cwd.display().to_string())
    }

    fn read_spend(&self, dir: &Path) -> Result<SpendLedger, SpendGap> {
        read_spend_under(dir, self.spec().transcript.file_ext)
    }

    fn tokens_since(&self, dir: &Path, since_ms: i64) -> Result<TokenCount, SpendGap> {
        calls_since(dir, self.spec().transcript.file_ext, since_ms)
    }

    fn read_actions(&self, dir: &Path) -> Option<Vec<Action>> {
        actions_under(dir, self.spec().transcript.file_ext)
    }

    fn has_chat(&self) -> bool {
        true
    }

    fn chat_file(&self, source: &crate::context_gauge::TranscriptSource) -> Option<PathBuf> {
        latest_transcript(&project_dir(source), self.spec().transcript.file_ext)
    }

    fn chat_items(&self, line: &str, id: &str, cwd: &str) -> Vec<crate::chat::ChatItem> {
        chat_items(line, id, cwd)
    }

    /// Without `-w`, `security` reports the item's attributes and never its
    /// secret (D-225).
    fn read_operator_login(&self, _operator_home: Option<&Path>) -> Option<OperatorLogin> {
        let found = std::process::Command::new("security")
            .args(["find-generic-password", "-s", KEYCHAIN_SERVICE])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .ok()?
            .success();
        found.then(OperatorLogin::new)
    }

    /// Claude Code's settings document: JSON, a top-level `hooks` object keyed by
    /// event, each event an array of `{matcher, hooks:[{type, command}]}`.
    ///
    /// **This body is the thing C32 said could not be data.** It was
    /// `guardrail::merge_hook` and read as though it were general; it was one
    /// vendor's document all along, and codex's TOML is what made that visible.
    ///
    /// The matcher is rendered from [`GuardrailInstall::write_tools`] rather than
    /// stored beside it — an alternation is Claude Code's *syntax* for the same
    /// list the script is handed, and two fields holding one answer is the drift
    /// this ticket exists to close.
    fn install_guardrail(
        &self,
        at: &crate::guardrail::GuardrailPlacement<'_>,
    ) -> Result<Vec<(NoticeLevel, String)>, String> {
        let flags =
            if at.sandbox.is_some() { vec![NO_EXTRA_HOSTS.to_string()] } else { Vec::new() };
        install_json_settings(&self.spec().guardrail, at, &flags, |root| {
            if let Some(sandbox) = at.sandbox {
                add_sandbox(root, sandbox, at.config_dir);
            }
            capture_status_line(root, at.config_dir);
            capture_permission(root, at.config_dir);
        })
    }

    /// Claude Code's model channel is [`Posture::model_env`], so
    /// [`Seat::model`] is read here and produces nothing: `model_flag` is `None`,
    /// and a flag this harness does not have is a flag it must not be given.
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
        if let (Some(flag), Some(mode)) = (spec.posture.permission_flag, seat.permission_mode) {
            args.push(flag.to_string());
            args.push(mode.to_string());
        }
        args.extend(deny_dialog_tools());
        if let Some(flag) = spec.brief.argv_flag {
            args.push(flag.to_string());
            args.push(seat.brief.to_string());
        }
        args
    }

    /// **Claude Code reopens with `--resume <id>`**, which the vendor accepts as a
    /// session id directly with no picker (verified from `--help` and driven under
    /// a pty, `docs/notes/reopen-spike-notes.md` §1).
    ///
    /// **This launch's brief is passed again, with prompt recording off.** Claude
    /// Code records the system prompt on a conversation's first request and
    /// reuses that record on every resume. A pane with no turns has no record,
    /// so without the flag it comes up on the vendor's own prompt; a pane with
    /// history would keep its old brief. `--system-prompt-snapshot` needs
    /// Claude Code 2.1.257 or later and is passed unconditionally.
    ///
    /// **No `--fork-session`.** Measured: a plain resume appends to the same
    /// `.jsonl` under the same `sessionId` rather than forking, which is exactly
    /// what R3's continue-in-place wants.
    fn resume_args(&self, seat: &Seat<'_>, session_id: &str) -> Option<Vec<String>> {
        let spec = self.spec();
        let mut args = vec!["--resume".to_string(), session_id.to_string()];
        if let (Some(flag), Some(model)) = (spec.posture.model_flag, seat.model) {
            args.push(flag.to_string());
            args.push(model.to_string());
        }
        if let (Some(flag), Some(mode)) = (spec.posture.permission_flag, seat.permission_mode) {
            args.push(flag.to_string());
            args.push(mode.to_string());
        }
        args.extend(deny_dialog_tools());
        if let Some(flag) = spec.brief.argv_flag {
            args.push(flag.to_string());
            args.push(seat.brief.to_string());
        }
        args.push("--system-prompt-snapshot".to_string());
        args.push("off".to_string());
        Some(args)
    }

    /// **Claude Code's resumable id is its transcript's own filename** — it keeps
    /// `projects/<cwd-slug>/<session-id>.jsonl`, and every row inside carries the
    /// same `sessionId` as the stem (measured; spike notes §2).
    ///
    /// Reads the newest transcript under the seat, because R3 leaves a seat's
    /// sessions in place and a lineage's directory accumulates one per reopen —
    /// the id worth recording for *this* run is the one it last wrote. Same rule
    /// the context gauge already uses (`context_gauge::latest_transcript`).
    fn session_id(&self, seat_dir: &Path) -> Option<String> {
        let spec = self.spec();
        let root = seat_dir.join(spec.transcript.subdir);
        let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
        for file in crate::runs::transcript_files_for(&root, spec.transcript.file_ext) {
            let Ok(at) = std::fs::metadata(&file).and_then(|m| m.modified()) else { continue };
            if newest.as_ref().is_none_or(|(best, _)| at > *best) {
                newest = Some((at, file));
            }
        }
        newest?.1.file_stem().and_then(|s| s.to_str()).map(str::to_string)
    }

    /// Present when a transcript named `<session_id>.jsonl` is under the seat —
    /// the filename rule [`Self::session_id`] reads the id from, asked the other
    /// way round.
    fn has_session(&self, seat_dir: &Path, session_id: &str) -> bool {
        let spec = self.spec();
        crate::runs::transcript_files_for(
            &seat_dir.join(spec.transcript.subdir),
            spec.transcript.file_ext,
        )
        .iter()
        .any(|file| file.file_stem().and_then(|s| s.to_str()) == Some(session_id))
    }
}

/// In-pane tools that open a dialog and hold the turn, unseen by the fleet (D-333).
pub(super) const DIALOG_TOOLS: &[&str] = &["AskUserQuestion"];

/// Variadic, so it goes before a flag that ends the list.
fn deny_dialog_tools() -> [String; 2] {
    ["--disallowedTools".to_string(), DIALOG_TOOLS.join(",")]
}

/// Merge the fleet's hook into a Claude Code-shaped settings document: a
/// top-level `hooks` object keyed by event, each an array of
/// `{matcher, hooks:[{type, command}]}`, then `extra` on the document before it
/// is written.
fn install_json_settings(
    spec: &GuardrailInstall,
    at: &crate::guardrail::GuardrailPlacement<'_>,
    flags: &[String],
    extra: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> Result<Vec<(NoticeLevel, String)>, String> {
    let (command, notices) = guardrail::prepare_with(spec, at, flags)?;

    let mut root = guardrail::existing_document(spec, at)
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::Value::Object(serde_json::Map::new()));

    let object = root.as_object_mut().expect("just filtered to an object");
    let hooks =
        object.entry("hooks").or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if !hooks.is_object() {
        *hooks = serde_json::Value::Object(serde_json::Map::new());
    }
    let hooks = hooks.as_object_mut().expect("just ensured it is an object");
    let pre = hooks.entry(spec.hook_event).or_insert_with(|| serde_json::Value::Array(Vec::new()));
    if !pre.is_array() {
        *pre = serde_json::Value::Array(Vec::new());
    }
    let pre = pre.as_array_mut().expect("just ensured it is an array");
    // Ours is replaced rather than appended to, so a relaunch does not
    // accumulate five copies that would each run and each report.
    pre.retain(|entry| !mentions_our_hook(entry, spec));
    pre.push(serde_json::json!({
        "matcher": spec.write_tools.join("|"),
        "hooks": [{ "type": "command", "command": command }],
    }));
    // A worker's file reads meet the same HOME fence as its commands (D-481).
    if at.sandbox.is_some() && !spec.read_tools.is_empty() {
        pre.push(serde_json::json!({
            "matcher": spec.read_tools.join("|"),
            "hooks": [{ "type": "command", "command": command }],
        }));
    }
    // Every other tool reaches the script only while a run limit halts this pane (D-259).
    if let Some(shell) = at.journal.parent() {
        let dir = guardrail::halt_dir(shell);
        let flag = |name: &str| guardrail::quote(&dir.join(name).to_string_lossy());
        pre.push(serde_json::json!({
            "matcher": "*",
            "hooks": [{
                "type": "command",
                "command": format!(
                    "[ -f {} ] || [ -f {} ] || exit 0; {command}",
                    flag("all"),
                    flag(&at.pane.to_string()),
                ),
            }],
        }));
    }
    extra(object);

    let text = serde_json::to_string_pretty(&root).map_err(|e| format!("encode settings: {e}"))?;
    guardrail::install_document(spec, at, &text)?;
    Ok(notices)
}

/// Where a pane's status-line input is saved for [`plan_usage`] (D-304).
const STATUS_FILE: &str = "fleetor-statusline.json";

/// Save Claude Code's status-line input, which carries `rate_limits`, unless the
/// operator already has a status line of their own in this config dir.
fn capture_status_line(root: &mut serde_json::Map<String, serde_json::Value>, config_dir: &Path) {
    let ours = |v: &serde_json::Value| {
        v.pointer("/command").and_then(|c| c.as_str()).is_some_and(|c| c.contains(STATUS_FILE))
    };
    if root.get("statusLine").is_some_and(|v| !ours(v)) {
        return;
    }
    root.insert(
        "statusLine".into(),
        serde_json::json!({
            "type": "command",
            "command": save_stdin(&config_dir.join(STATUS_FILE)),
        }),
    );
}

/// A hook command that saves its stdin to `file`, replacing it whole.
fn save_stdin(file: &Path) -> String {
    let file = file.display().to_string().replace('\'', "'\\''");
    format!("sh -c 'cat > \"$0.tmp\" && mv \"$0.tmp\" \"$0\"' '{file}'")
}

/// Where a pane's `PermissionRequest` hook saves its input (D-452).
const PERMISSION_FILE: &str = "fleetor-permission.json";

/// Save each `PermissionRequest` input. The hook prints nothing, so the dialog
/// is Claude Code's own; nothing answers it but the operator (D-110).
fn capture_permission(root: &mut serde_json::Map<String, serde_json::Value>, config_dir: &Path) {
    let _ = std::fs::remove_file(config_dir.join(PERMISSION_FILE));
    let hooks = root.entry("hooks").or_insert_with(|| serde_json::json!({}));
    if !hooks.is_object() {
        *hooks = serde_json::json!({});
    }
    let list = hooks
        .as_object_mut()
        .expect("just ensured it is an object")
        .entry("PermissionRequest")
        .or_insert_with(|| serde_json::json!([]));
    if !list.is_array() {
        *list = serde_json::json!([]);
    }
    let list = list.as_array_mut().expect("just ensured it is an array");
    list.retain(|entry| !entry.to_string().contains(PERMISSION_FILE));
    list.push(serde_json::json!({
        "matcher": "*",
        "hooks": [{
            "type": "command",
            "command": save_stdin(&config_dir.join(PERMISSION_FILE)),
        }],
    }));
}

/// Metadata lines (`ai-title` and the like) land while a dialog is open and
/// carry no timestamp; the tool call's own line is stamped before the dialog.
fn answered_after(tail: &str, asked_ms: i64) -> bool {
    tail.lines().rev().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).any(|v| {
        v.get("type").and_then(|t| t.as_str()) == Some("user")
            && v.get("timestamp")
                .and_then(|t| t.as_str())
                .and_then(iso_ms)
                .is_some_and(|ms| ms > asked_ms)
    })
}

/// `Bash · git push`: the tool and, where the chat view can name it, its subject.
fn permission_ask(text: &str, cwd: &str) -> Option<String> {
    let doc: serde_json::Value = serde_json::from_str(text).ok()?;
    let tool = doc.get("tool_name")?.as_str()?;
    let what = doc.get("tool_input").map(|i| crate::chat::what_of(i, cwd)).unwrap_or_default();
    Some(if what.is_empty() { tool.to_string() } else { format!("{tool} · {what}") })
}

/// The plan windows Claude Code last gave this pane's status line (2.1.80+, Pro/Max).
pub(crate) fn plan_usage(config_dir: &Path) -> Option<crate::plan_usage::PlanUsage> {
    plan_usage_in(&std::fs::read_to_string(config_dir.join(STATUS_FILE)).ok()?)
}

fn plan_usage_in(text: &str) -> Option<crate::plan_usage::PlanUsage> {
    use crate::plan_usage::{PlanUsage, PlanWindow};
    let doc: serde_json::Value = serde_json::from_str(text).ok()?;
    let limits = doc.get("rate_limits")?;
    let windows: Vec<PlanWindow> = [("five_hour", "5 h"), ("seven_day", "week")]
        .iter()
        .filter_map(|(key, label)| {
            let w = limits.get(key)?;
            Some(PlanWindow {
                label: label.to_string(),
                used_percent: w.get("used_percentage")?.as_f64()?,
                resets_at_ms: w.get("resets_at").and_then(|v| v.as_i64()).map(|s| s * 1000),
            })
        })
        .collect();
    if windows.is_empty() {
        return None;
    }
    let reached = windows.iter().any(|w| w.used_percent >= 100.0);
    Some(PlanUsage { harness: "claude-code".into(), plan: None, windows, reached })
}

/// The hook flag refusing a Bash call's `allowed_domains`: in auto mode only the
/// classifier would approve it, widening the sandbox's allowlist (D-233).
const NO_EXTRA_HOSTS: &str = "--no-extra-hosts";

/// Claude Code's API host, which every worker's sandbox allows (D-233).
const API_HOST: &str = "api.anthropic.com";

/// A worker's command sandbox (D-232). `denyRead` covers Bash only, so the file
/// tools get `Read(//…)` deny rules; one slash would be relative to this file.
/// Claude Code's Bash reads its shell snapshot from the config dir, so that is
/// open too (D-336).
fn add_sandbox(
    root: &mut serde_json::Map<String, serde_json::Value>,
    sandbox: &crate::guardrail::WorkerSandbox,
    config_dir: &std::path::Path,
) {
    let path = |p: &PathBuf| p.to_string_lossy().into_owned();
    let deny_read: Vec<String> = sandbox
        .home_fence
        .iter()
        .chain(&sandbox.deny_dirs)
        .chain(&sandbox.deny_files)
        .map(path)
        .collect();
    let allow_read: Vec<String> =
        sandbox.read_allow.iter().chain([&config_dir.to_path_buf()]).map(path).collect();
    let allow_write: Vec<String> = sandbox
        .git_write_roots()
        .iter()
        .chain(&sandbox.shell_writable())
        .chain(&sandbox.allow)
        .map(path)
        .collect();
    root.insert(
        "sandbox".into(),
        serde_json::json!({
            "enabled": true,
            "failIfUnavailable": true,
            "autoAllowBashIfSandboxed": true,
            "allowUnsandboxedCommands": false,
            "filesystem": {
                "denyRead": deny_read,
                "allowRead": allow_read,
                "allowWrite": allow_write,
            },
            "network": {
                "allowedDomains": sandbox.hosts_with(API_HOST),
                "allowUnixSockets": [path(&sandbox.socket)],
            },
        }),
    );

    let rules = sandbox
        .deny_dirs
        .iter()
        .map(|d| format!("Read(/{}/**)", d.display()))
        .chain(sandbox.deny_files.iter().map(|f| format!("Read(/{})", f.display())));
    let permissions = root
        .entry("permissions")
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if !permissions.is_object() {
        *permissions = serde_json::Value::Object(serde_json::Map::new());
    }
    let deny = permissions
        .as_object_mut()
        .expect("just ensured it is an object")
        .entry("deny")
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    if !deny.is_array() {
        *deny = serde_json::Value::Array(Vec::new());
    }
    let deny = deny.as_array_mut().expect("just ensured it is an array");
    for rule in rules {
        if !deny.iter().any(|have| have.as_str() == Some(rule.as_str())) {
            deny.push(serde_json::Value::String(rule));
        }
    }
}

/// Is this `PreToolUse` entry one of ours, from a previous launch?
///
/// Claude Code's document shape, so it lives with Claude Code. The *recognition*
/// is the fleet's — the hook file's name — and that half is
/// [`guardrail::is_our_command`].
fn mentions_our_hook(entry: &serde_json::Value, spec: &GuardrailInstall) -> bool {
    entry
        .get("hooks")
        .and_then(|h| h.as_array())
        .map(|hooks| {
            hooks.iter().any(|h| {
                h.get("command")
                    .and_then(|c| c.as_str())
                    .is_some_and(|c| guardrail::is_our_command(c, spec))
            })
        })
        .unwrap_or(false)
}

// --- what Claude Code reports about this machine (WP-25 #35; M17) --------------

/// **Read what Claude Code reports about this machine** (WP-25 #35; M17, C14, C47).
///
/// **C58's named second push into [`Host::harnesses`](super::Host::harnesses)**, built
/// here because the gate is what needed it: C23 puts Claude Code on the orchestrator
/// row and the workers row beside codex, and a harness whose login the gate cannot
/// speak to sits next to one whose it can, looking half-built. That is story 9's *a
/// supported feature looks unimplemented*, at the one screen where the operator is
/// deciding what to spend.
///
/// **`home` and `path` arrive rather than being read**, which is the whole reason
/// this takes two arguments instead of none. It lives inside `placement`,
/// `tests/placement_reads_nothing.rs` holds the module to its one rule, and both
/// facts it needs — the operator's `HOME` and the `PATH` the application was
/// launched with — are already fields on [`Host`](super::Host). So it reads the same
/// values a spawn resolves against, and a test can hand it a scratch directory.
///
/// **The login check is `~/.claude.json`'s `oauthAccount`, and M17 recorded its
/// caveat when it chose it:** that file is Claude Code's internal state rather than a
/// supported API, and its presence proves a login *happened*, not that the token
/// still works. So a pass here carries the same [`REACHABILITY_NOT_AUTHORIZATION`]
/// sentence codex's does — two harnesses failing this way for different reasons, and
/// the operator told the same thing about both.
///
/// **What it is bounded by, said rather than hidden:** an operator authenticating
/// through `ANTHROPIC_API_KEY` in their shell has no `oauthAccount` and is reported
/// as having no credential. Reading that variable would be a process read inside
/// `placement`, and putting it on [`Host`](super::Host) to dodge that would put the
/// operator's own key on a value the whole spawn path holds. The refusal names the
/// bound so an operator in that state can read what happened rather than guess.
///
/// **Both readings, per C47.** `claude` is a name people alias, and this is a
/// measurement taken through a subprocess — the class where #31 found the two
/// readings disagreeing absolutely. So the version is read once through the bare name
/// and once through the absolute file the `PATH` resolved to, and whether they agreed
/// is [`HarnessReadiness::readings_agree`]. Zero tokens: `--version` asks for no
/// completion.
///
/// The model list comes from [`Harness::ask_models`], which sends no prompt either.
pub fn claude_code_diagnose(home: Option<&Path>, path: &str) -> HarnessReadiness {
    let spec = &CLAUDE_CODE_SPEC;
    let invoked = spec.program.bin;
    let Some(resolved) = first_on_path(path, invoked) else {
        return HarnessReadiness::not_installed(spec);
    };

    let through_the_name = vendor_version(Path::new(invoked), path);
    let through_the_binary = vendor_version(&resolved, path);

    HarnessReadiness {
        harness: spec,
        invoked: invoked.to_string(),
        models: offered_models(
            spec,
            ClaudeCode.ask_models(
                &resolved,
                &Installation { home, path: Some(path), ..Default::default() },
            ),
        ),
        resolved: Some(resolved),
        readings_agree: through_the_name == through_the_binary,
        version: through_the_binary,
        login: claude_code_login(home),
        // C2 as amended by C9: the orchestrator inherits its provider and the gate
        // displays it. Claude Code reports none of its own here — an operator
        // pointing `ANTHROPIC_BASE_URL` somewhere is doing it in their shell, which
        // is the process this module may not read.
        provider: None,
        // #37's, not this ticket's: comparing what the vendor resolved against what
        // FLEETOR wrote is a gate check of its own, and Claude Code publishes no
        // diagnostic that reports one.
        posture: ResolvedPosture::default(),
    }
}

/// Stream-json mode with nothing to say: no session, no MCP servers, no settings.
const LIST_ARGS: [&str; 10] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--no-session-persistence",
    "--strict-mcp-config",
    "--setting-sources",
    "",
];

/// The handshake, whose answer carries the model list. No user message ever follows.
const LIST_REQUEST: &str =
    "{\"type\":\"control_request\",\"request_id\":\"r1\",\"request\":{\"subtype\":\"initialize\"}}\n";

/// The CLI's list in its own order, without `default`: the menu has its own row for that.
fn listed_models(report: &serde_json::Value) -> Vec<ModelChoice> {
    let Some(models) = report["response"]["response"]["models"].as_array() else {
        return Vec::new();
    };
    models
        .iter()
        .filter_map(|m| {
            let slug = m["value"].as_str().filter(|slug| *slug != "default")?.to_string();
            let display_name = m["displayName"].as_str().unwrap_or(&slug).to_string();
            Some(ModelChoice { slug, display_name })
        })
        .collect()
}

/// Whether this machine has completed a `claude` login, by the one file M17 named.
fn claude_code_login(home: Option<&Path>) -> LoginState {
    let Some(home) = home else {
        return LoginState::Unreadable {
            why: "this machine reported no HOME, so `~/.claude.json` could not be located"
                .to_string(),
        };
    };
    let file = home.join(".claude.json");
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return LoginState::NoCredential {
                summary: no_login_recorded(&file),
                // Claude Code publishes no custom-provider reading at all, so this
                // shape cannot arise for it — an honest `None` rather than an
                // invented one (#51).
                provider_key: None,
            };
        }
        Err(e) => {
            let why = format!("{} could not be read: {e}", file.display());
            return LoginState::Unreadable { why };
        }
    };
    // **Not a refusal**, for the reason `LoginState::Unreadable` exists: a working
    // installation whose internal state file this arc cannot parse is a parse error,
    // and treating that as "logged out" would refuse a seat on the strength of one.
    let value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(e) => {
            let why = format!("{} is not readable as JSON: {e}", file.display());
            return LoginState::Unreadable { why };
        }
    };
    match value.get("oauthAccount") {
        Some(account) if !account.is_null() => {
            LoginState::LoggedIn(AccountShape::SubscriptionPlan { plan: None })
        }
        _ => LoginState::NoCredential { summary: no_login_recorded(&file), provider_key: None },
    }
}

/// The one sentence both no-credential branches say, so they cannot drift apart.
fn no_login_recorded(file: &Path) -> String {
    format!(
        "{} records no completed `claude` login (an `ANTHROPIC_API_KEY` in your shell \
         is not written there and is not read here)",
        file.display(),
    )
}

/// The first `bin` on `path` that is a file. A plain search of a string the caller
/// handed over — nothing here asks the process what its `PATH` is.
pub(super) fn first_on_path(path: &str, bin: &str) -> Option<PathBuf> {
    std::env::split_paths(path).map(|dir| dir.join(bin)).find(|found| found.is_file())
}

/// What a vendor says its version is, or `None` when it would not answer.
pub(super) fn vendor_version(bin: &Path, path: &str) -> Option<String> {
    let out = std::process::Command::new(bin).arg("--version").env("PATH", path).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Whether Claude Code serves this slug: a `claude-` id or one of its aliases,
/// either with a `[1m]` suffix (D-126).
pub fn claude_code_recognises(slug: &str) -> bool {
    const ALIASES: [&str; 7] = ["sonnet", "opus", "default", "fable", "best", "opusplan", "haiku"];
    let slug = slug.strip_suffix("[1m]").unwrap_or(slug);
    slug.starts_with("claude-") || ALIASES.contains(&slug)
}

/// The key `claude` will look itself up under: its resolved working directory.
/// `canonicalize` matters on macOS, where `/tmp` and `/var` are symlinks and a
/// child's own `cwd` comes back resolved — an unresolved key would never match.
///
/// **This is Claude Code's own answer to checkpoint 14, not the fleet's** (WP-25,
/// M23). It was one shared function with two consumers — the trust flag and the
/// context gauge — and it can no longer be, because each harness declares its own
/// project identity. Both consumers now reach it through
/// [`Harness::project_key`](super::harness::Harness::project_key), which is the
/// only caller inside `src/` that matters; what is left `pub` here is the
/// implementation behind that method, kept reachable for the delivery and gauge
/// tests that pin the slug rule against it until their own batches move.
pub fn project_key(cwd: &Path) -> String {
    std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf()).to_string_lossy().into_owned()
}

/// `<config_dir>/projects/<slug>/`, where `<slug>` is the pane's project key with
/// every character that is not an ASCII letter or digit replaced by `-`.
///
/// **The key comes from the pane's own harness** (WP-25, checkpoint 14), which is
/// what makes "the gauge and the trust flag agree on one spelling of a cwd" a
/// property of the seam rather than of two call sites happening to name the same
/// function. For Claude Code that answer is still `std::fs::canonicalize` — the
/// same resolved path it itself sees as its cwd, since macOS resolves `/tmp` and
/// `/var` symlinks on `getcwd` — and it is the key
/// [`Harness::seed_config_dir`](crate::placement::harness::Harness::seed_config_dir)
/// wrote the pane's trust record under.
///
/// **The subdirectory is checkpoint 13's** (WP-25,
/// [`Transcript::subdir`](crate::placement::harness::Transcript::subdir)), read
/// off the same harness as the key.
///
/// **The slug rule is not, and this is now the only place that shows it.** How a
/// harness names the *per-project directory* underneath that subdirectory is not
/// one of the fourteen answers, so the `/`-and-`.`-to-`-` mapping below is still
/// Claude Code's own literal — the last one in this function, where there were
/// two. Nothing else in the fleet re-derives it: the harvest walks whatever
/// directories it finds rather than computing their names, so this is the single
/// consumer and the single point of drift. A second harness whose transcripts are
/// per-project cannot be read by this gauge until that becomes a checkpoint
/// answer or a method on [`Harness`](crate::placement::harness::Harness); a
/// harness whose store is not per-project at all is unaffected. Left for #39,
/// which is the ticket that has a second layout to generalize against — inventing
/// the shape from one example is how a seam ends up describing one vendor.
pub(crate) fn project_dir(source: &crate::context_gauge::TranscriptSource) -> PathBuf {
    let resolved = source.harness.project_key(&source.cwd);
    // Claude Code's own rule, measured on disk: `_shell` becomes `-shell`.
    let slug: String =
        resolved.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    source.config_dir.join(source.harness.spec().transcript.subdir).join(slug)
}

/// The pane's current transcript: the most-recently-modified file with this
/// harness's transcript extension (WP-25, checkpoint 13's
/// [`Transcript::file_ext`](crate::placement::harness::Transcript::file_ext))
/// under its project directory.
///
/// Read fresh on every call, never cached from spawn. A `/clear` resets a
/// pane's session (`docs/notes/command-channel-notes.md`); whether Claude Code
/// opens a new `<uuid>.jsonl` for that or keeps writing the same one was not
/// worth a fifth spike run to settle — picking "most recently modified" is
/// correct under either answer, at the cost of one directory read per sample.
fn latest_transcript(dir: &Path, file_ext: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(file_ext))
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

/// **The default reader** behind
/// [`Harness::read_usage`](crate::placement::harness::Harness::read_usage): the
/// `usage` object on the last completed turn of the pane's own transcript.
///
/// It reports no window of its own — a harness whose transcript carries usage
/// but not the window it was measured against is exactly the case D-054's
/// constant was written for, and stating `None` here is what routes the pane
/// back to the window its spec asserts rather than to one this function
/// invented.
pub fn jsonl_usage(
    source: &crate::context_gauge::TranscriptSource,
) -> Option<crate::context_gauge::UsageReading> {
    let path = latest_transcript(&project_dir(source), source.harness.spec().transcript.file_ext)?;
    let text = std::fs::read_to_string(&path).ok()?;
    Some(crate::context_gauge::UsageReading {
        used_tokens: last_turn_usage(&text)?,
        window_tokens: None,
    })
}

/// The last `assistant` line's total prompt usage, or `None` if the
/// transcript has no completed turn yet.
///
/// **`input_tokens + cache_creation_input_tokens + cache_read_input_tokens`,
/// never `input_tokens` alone.** Prompt caching moves most of a turn's tokens
/// out of `input_tokens` and into `cache_read_input_tokens` the moment the
/// endpoint recognizes repeated context — reading `input_tokens` alone would
/// report a pane's usage *dropping* the instant caching kicked in, which is
/// the opposite of what happened (`docs/notes/context-gauge-notes.md` §3, measured
/// live: 27,723 → 96 on `input_tokens` alone across two turns of the same
/// growing conversation; 27,723 → 27,744 on the sum).
///
/// Scans from the end: two identical `usage` lines are written per real turn
/// (same `message.id`, byte-identical usage), so "last" and "last real turn"
/// agree without de-duplicating.
///
/// **A compaction after the last call wins over it**: the boundary line carries
/// the size the context was cut to, and the next call may be hours away.
///
/// **A line with no usage is skipped**, not read as zero: Claude Code writes a
/// synthetic `assistant` line for an API error, with every usage field 0.
fn last_turn_usage(transcript: &str) -> Option<u32> {
    transcript.lines().rev().find_map(|line| {
        let entry: serde_json::Value = serde_json::from_str(line).ok()?;
        match entry.get("type")?.as_str()? {
            "system" if entry.get("subtype")?.as_str()? == "compact_boundary" => {
                Some(entry.get("compactMetadata")?.get("postTokens")?.as_u64()? as u32)
            }
            "assistant" => {
                let usage = entry.get("message")?.get("usage")?;
                let field = |name: &str| usage.get(name).and_then(|v| v.as_u64()).unwrap_or(0);
                let total = field("input_tokens")
                    + field("cache_creation_input_tokens")
                    + field("cache_read_input_tokens");
                (total > 0).then_some(total as u32)
            }
            _ => None,
        }
    })
}

/// How much of a transcript's end a poll reads (D-174).
const ATTENTION_TAIL_BYTES: u64 = 128 * 1024;

/// The last `max` bytes of a file as text, starting at a line boundary.
pub(crate) fn read_tail(path: &Path, max: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let cut = len > max;
    if cut {
        file.seek(SeekFrom::Start(len - max)).ok()?;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    if !cut {
        return Some(text.into_owned());
    }
    text.split_once('\n').map(|(_, rest)| rest.to_string())
}

/// The last `assistant` or `user` line decides: an error line there is the
/// verdict, anything else clears it (D-174).
pub(crate) fn last_turn_verdict(tail: &str) -> Option<crate::attention::TranscriptVerdict> {
    let entry = tail.lines().rev().find_map(|line| {
        let entry: serde_json::Value = serde_json::from_str(line).ok()?;
        matches!(entry.get("type")?.as_str()?, "assistant" | "user").then_some(entry)
    })?;
    if !entry.get("isApiErrorMessage")?.as_bool()? {
        return None;
    }
    let error = entry.get("error").and_then(|v| v.as_str()).unwrap_or_default();
    let status = entry.get("apiErrorStatus").and_then(|v| v.as_u64());
    let text =
        entry.pointer("/message/content/0/text").and_then(|v| v.as_str()).unwrap_or_default();
    Some(crate::attention::TranscriptVerdict {
        rate_limited: status == Some(429) || error == "rate_limit",
        error: error.to_string(),
        text: text.to_string(),
    })
}

/// The last main-thread `assistant` or `user` line is an assistant line that
/// stopped on `end_turn`: the turn is over and nothing has been sent since (D-237).
pub(crate) fn last_turn_ended(tail: &str) -> bool {
    let last = tail.lines().rev().find_map(|line| {
        let entry: serde_json::Value = serde_json::from_str(line).ok()?;
        let kind = entry.get("type")?.as_str()?;
        (matches!(kind, "assistant" | "user")
            && entry.get("isSidechain").and_then(|v| v.as_bool()) != Some(true))
        .then_some(entry)
    });
    last.is_some_and(|entry| {
        entry.get("type").and_then(|v| v.as_str()) == Some("assistant")
            && entry.pointer("/message/stop_reason").and_then(|v| v.as_str()) == Some("end_turn")
    })
}

// --- spend (WP-34, D-164) ------------------------------------------------------

/// How much of a transcript's end is searched for the `cost-state` lines Claude
/// Code writes when a session ends, after its last assistant line.
const COST_TAIL_BYTES: u64 = 64 * 1024;

/// What one pass over a transcript counts.
#[derive(Default)]
struct Pass {
    compactions: u32,
    summed: Tokens,
}

/// Every session in `dir`, as Claude Code itself priced and counted it.
///
/// A session that ended has a `cost-state` near its end: its `totalCostUSD` and
/// per-model token totals are taken whole, and are cumulative across reopens. A
/// session that has not ended has no price, so its tokens are the sum of its calls,
/// each counted once by `message.id`, and its price is absent with the reason.
/// `hasUnknownModelCost` withholds the price too. Nothing is computed from tokens.
fn read_spend_under(dir: &Path, ext: &str) -> Result<SpendLedger, SpendGap> {
    let mut files = crate::runs::transcript_files_for(dir, ext);
    files.sort();
    if files.is_empty() {
        return Err(SpendGap::Unavailable("this seat wrote no transcript".into()));
    }
    let mut sessions = Vec::new();
    for file in &files {
        let id = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let cost = cost_state(file).map_err(|e| SpendGap::Unreadable(format!("{}: {e}", id)))?;
        let pass =
            scan(file, cost.is_none()).map_err(|e| SpendGap::Unreadable(format!("{}: {e}", id)))?;
        let (usd, note, tokens) = match cost {
            Some(cost) if cost.unknown => (
                None,
                Some("the vendor flagged this price as unknown (hasUnknownModelCost)".to_string()),
                cost.tokens,
            ),
            Some(cost) => (Some(cost.usd), None, cost.tokens),
            None => (
                None,
                Some("the session had not ended, so no cost-state was written".to_string()),
                pass.summed,
            ),
        };
        sessions.push(SessionSpend { id, usd, note, tokens, compactions: pass.compactions });
    }
    let unit = if sessions.iter().all(|s| s.usd.is_some()) {
        "list price at session end"
    } else {
        "list price at session end; tokens while live"
    };
    Ok(SpendLedger { unit, priced: true, note: None, sessions })
}

/// How deep a subagent's transcript sits: `<project>/<session>/subagents/…`.
const SUBAGENT_DEPTH: u8 = 6;

/// Every call written since `since_ms`, subagents' included, once by `message.id`.
/// Claude Code's own background calls are in no transcript, so this reads a little low.
fn calls_since(dir: &Path, ext: &str, since_ms: i64) -> Result<TokenCount, SpendGap> {
    use std::io::BufRead;
    let files = crate::runs::transcript_files_within(dir, ext, SUBAGENT_DEPTH);
    if files.is_empty() {
        return Err(SpendGap::Unavailable("this seat wrote no transcript".into()));
    }
    let mut count = TokenCount::default();
    let mut seen = std::collections::HashSet::new();
    for file in files.iter().filter(|f| touched_since(f, since_ms)) {
        let unreadable =
            |e: std::io::Error| SpendGap::Unreadable(format!("{}: {e}", file.display()));
        let mut reader = std::io::BufReader::with_capacity(
            1 << 20,
            std::fs::File::open(file).map_err(unreadable)?,
        );
        let mut line = Vec::new();
        loop {
            line.clear();
            if reader.read_until(b'\n', &mut line).map_err(unreadable)? == 0 {
                break;
            }
            if !contains(&line, b"\"type\":\"assistant\"") {
                continue;
            }
            let Ok(entry) = serde_json::from_slice::<serde_json::Value>(&line) else { continue };
            let usage = &entry["message"]["usage"];
            let at = entry["timestamp"].as_str().and_then(iso_ms);
            if !usage.is_object() || at.is_none_or(|at| at < since_ms) {
                continue;
            }
            if let Some(id) = entry["message"]["id"].as_str() {
                if !seen.insert(id.to_string()) {
                    continue;
                }
            }
            let n = |k: &str| usage[k].as_u64().unwrap_or(0);
            count += TokenCount {
                input: n("input_tokens") + n("cache_creation_input_tokens"),
                cached: n("cache_read_input_tokens"),
                output: n("output_tokens"),
            };
        }
    }
    Ok(count)
}

struct CostState {
    usd: f64,
    unknown: bool,
    tokens: Tokens,
}

/// The last `cost-state` line in the file's tail, or `None` when there is none.
fn cost_state(file: &Path) -> std::io::Result<Option<CostState>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(file)?;
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(COST_TAIL_BYTES)))?;
    let mut tail = Vec::new();
    f.read_to_end(&mut tail)?;
    let text = String::from_utf8_lossy(&tail);
    let found = text
        .lines()
        .rev()
        .filter(|l| l.contains("\"type\":\"cost-state\""))
        .find_map(|l| serde_json::from_str::<serde_json::Value>(l).ok());
    let Some(line) = found else { return Ok(None) };
    let mut tokens = Tokens::default();
    if let Some(models) = line.get("modelUsage").and_then(|m| m.as_object()) {
        for usage in models.values() {
            let n = |k: &str| usage.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
            tokens = tokens.plus(Tokens {
                total: 0,
                input: n("inputTokens"),
                output: n("outputTokens"),
                cache_read: n("cacheReadInputTokens"),
                cache_write: n("cacheCreationInputTokens"),
                reasoning: n("thinkingTokens"),
            });
        }
    }
    Ok(Some(CostState {
        usd: line.get("totalCostUSD").and_then(|v| v.as_f64()).unwrap_or(0.0),
        unknown: line.get("hasUnknownModelCost").and_then(|v| v.as_bool()).unwrap_or(false),
        tokens,
    }))
}

/// One streaming pass: count the vendor's compaction lines, and, when asked, each
/// assistant call once by `message.id`.
fn scan(file: &Path, calls: bool) -> std::io::Result<Pass> {
    use std::io::BufRead;
    let mut reader = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(file)?);
    let mut pass = Pass::default();
    let mut seen = std::collections::HashSet::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if contains(&line, b"\"compact_boundary\"") {
            pass.compactions += 1;
        } else if calls && contains(&line, b"\"type\":\"assistant\"") {
            let Ok(entry) = serde_json::from_slice::<serde_json::Value>(&line) else { continue };
            let Some(message) = entry.get("message") else { continue };
            let Some(usage) = message.get("usage") else { continue };
            let n = |k: &str| usage.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
            let tokens = Tokens {
                total: 0,
                input: n("input_tokens"),
                output: n("output_tokens"),
                cache_read: n("cache_read_input_tokens"),
                cache_write: n("cache_creation_input_tokens"),
                reasoning: 0,
            };
            if tokens == Tokens::default() {
                continue;
            }
            if let Some(id) = message.get("id").and_then(|v| v.as_str()) {
                if !seen.insert(id.to_string()) {
                    continue;
                }
            }
            pass.summed = pass.summed.plus(tokens);
        }
    }
    Ok(pass)
}

/// Each `tool_use` block once by its id, with its line's timestamp.
fn actions_under(dir: &Path, ext: &str) -> Option<Vec<Action>> {
    let mut files = crate::runs::transcript_files_for(dir, ext);
    files.sort();
    if files.is_empty() {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).ok()?;
        for line in text.lines().filter(|l| l.contains("\"tool_use\"")) {
            let Ok(entry) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            if entry["type"] != "assistant" {
                continue;
            }
            let Some(at) = entry["timestamp"].as_str().and_then(iso_ms) else { continue };
            let cwd = entry["cwd"].as_str().unwrap_or_default();
            let blocks = entry["message"]["content"].as_array().into_iter().flatten();
            for block in blocks.filter(|b| b["type"] == "tool_use") {
                let id = block["id"].as_str().unwrap_or_default();
                if !id.is_empty() && !seen.insert(id.to_string()) {
                    continue;
                }
                let name = block["name"].as_str().unwrap_or_default();
                found.push(Action::of(at, name, &block["input"], cwd));
            }
        }
    }
    found.sort_by_key(|a| a.at);
    Some(found)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// `2026-10-18T02:07:11.123Z` as milliseconds since the epoch.
pub(super) fn iso_ms(text: &str) -> Option<i64> {
    let (date, time) = text.trim_end_matches('Z').split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let (clock, frac) = time.split_once('.').unwrap_or((time, "0"));
    let mut t = clock.split(':').map(|p| p.parse::<i64>().ok());
    let (h, mi, s) = (t.next()??, t.next()??, t.next()??);
    let millis: i64 = format!("{frac:0<3}")[..3].parse().ok()?;
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + mi) * 60_000 + s * 1000 + millis)
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_listed_models_drop_default_and_keep_the_vendors_order() {
        let report = serde_json::json!({ "response": { "response": { "models": [
            { "value": "default", "displayName": "Default (recommended)" },
            { "value": "opus", "displayName": "Opus 5.6" },
            { "value": "claude-opus-5-5", "displayName": "Opus 5.5", "overflow": true },
            { "value": "haiku" },
        ] } } });
        let listed: Vec<(String, String)> =
            listed_models(&report).into_iter().map(|m| (m.slug, m.display_name)).collect();
        let want = [("opus", "Opus 5.6"), ("claude-opus-5-5", "Opus 5.5"), ("haiku", "haiku")];
        assert_eq!(listed, want.map(|(s, n)| (s.to_string(), n.to_string())));
        for malformed in [serde_json::json!({}), serde_json::json!({ "response": "no" })] {
            assert!(listed_models(&malformed).is_empty());
        }
    }

    #[test]
    fn plan_usage_reads_the_status_line_rate_limits() {
        let text = r#"{"version":"2.1.358","rate_limits":{"five_hour":{"used_percentage":38,"resets_at":1798087800},"seven_day":{"used_percentage":100,"resets_at":1798164000}}}"#;
        let u = plan_usage_in(text).expect("a reading");
        assert_eq!(u.windows.len(), 2);
        assert_eq!((u.windows[0].label.as_str(), u.windows[0].used_percent), ("5 h", 38.0));
        assert_eq!(u.windows[0].resets_at_ms, Some(1_798_087_800_000));
        assert!(u.reached, "a window at 100% is reached");
        assert!(plan_usage_in(r#"{"version":"2.1.0"}"#).is_none(), "no rate_limits shows nothing");
    }

    #[test]
    fn the_status_line_capture_never_replaces_the_operators_own() {
        let dir = Path::new("/tmp/pane-config/orch");
        let mut theirs =
            serde_json::json!({"statusLine": {"type": "command", "command": "my-line"}});
        capture_status_line(theirs.as_object_mut().unwrap(), dir);
        assert_eq!(theirs["statusLine"]["command"], "my-line");

        let mut empty = serde_json::Map::new();
        capture_status_line(&mut empty, dir);
        let cmd = empty["statusLine"]["command"].as_str().unwrap().to_string();
        assert!(cmd.contains("/tmp/pane-config/orch/fleetor-statusline.json"), "{cmd}");
        capture_status_line(&mut empty, dir);
        assert_eq!(
            empty["statusLine"]["command"].as_str().unwrap(),
            cmd,
            "ours is replaced in place"
        );
    }
    use super::*;
    use crate::context_gauge::TranscriptSource;
    use crate::placement::harness::Seat;

    #[test]
    fn the_permission_hook_is_added_once_beside_the_operators_own() {
        let dir = std::env::temp_dir().join(format!("perm-hook-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(PERMISSION_FILE), "{}").unwrap();
        let mut root = serde_json::json!({"hooks": {"PermissionRequest": [
            {"matcher": "Bash", "hooks": [{"type": "command", "command": "theirs"}]}
        ]}});
        let map = root.as_object_mut().unwrap();
        capture_permission(map, &dir);
        capture_permission(map, &dir);
        let list = root["hooks"]["PermissionRequest"].as_array().unwrap();
        assert_eq!(list.len(), 2, "theirs kept, ours once: {list:?}");
        assert_eq!(list[0]["hooks"][0]["command"], "theirs");
        let ours = list[1]["hooks"][0]["command"].as_str().unwrap();
        assert!(ours.contains(&dir.join(PERMISSION_FILE).display().to_string()), "{ours}");
        assert!(!dir.join(PERMISSION_FILE).exists(), "a relaunch drops the last run's marker");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_permission_is_pending_until_a_later_user_line() {
        let root = std::env::temp_dir().join(format!("perm-read-{}", std::process::id()));
        let source = TranscriptSource {
            harness: crate::placement::harness::claude_code(),
            config_dir: root.join("cfg"),
            cwd: root.join("wt"),
            window_tokens: None,
        };
        let project = project_dir(&source);
        std::fs::create_dir_all(&project).unwrap();
        // 1_798_000_000 s is 2026-12-23T07:46:40Z.
        let at = |secs: u64| {
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_000_000 + secs)
        };
        let touch = |path: &Path, text: &str, secs| {
            std::fs::write(path, text).unwrap();
            std::fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(at(secs))
                .unwrap();
        };
        let cc = crate::placement::harness::claude_code();
        let transcript = project.join("s.jsonl");
        let marker = source.config_dir.join(PERMISSION_FILE);
        let call = r#"{"type":"assistant","timestamp":"2026-12-23T07:46:49.980Z","message":{"content":[{"type":"tool_use"}]}}"#;
        touch(&transcript, call, 9);
        assert_eq!(cc.read_permission(&source), None, "no marker, no dialog");

        let ask = r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"git push"}}"#;
        touch(&marker, ask, 10);
        assert_eq!(cc.read_permission(&source).as_deref(), Some("Bash · git push"));

        let meta = format!("{call}\n{{\"type\":\"ai-title\",\"aiTitle\":\"t\"}}\n");
        touch(&transcript, &meta, 11);
        assert_eq!(
            cc.read_permission(&source).as_deref(),
            Some("Bash · git push"),
            "metadata written during the dialog is not an answer"
        );

        let answered = format!(
            "{meta}{{\"type\":\"user\",\"timestamp\":\"2026-12-23T07:47:04.000Z\",\"message\":{{\"content\":[{{\"type\":\"tool_result\"}}]}}}}\n"
        );
        touch(&transcript, &answered, 24);
        assert_eq!(cc.read_permission(&source), None, "the tool result answers it");

        touch(&marker, r#"{"tool_name":"WebFetch","tool_input":{"url":"x"}}"#, 30);
        assert_eq!(cc.read_permission(&source).as_deref(), Some("WebFetch"));
        std::fs::remove_dir_all(&root).ok();
    }

    fn assistant_line(input: u64, cache_creation: u64, cache_read: u64) -> String {
        serde_json::json!({
            "type": "assistant",
            "message": {
                "role": "assistant", "model": "deepseek-v4-flash",
                "usage": {
                    "input_tokens": input,
                    "cache_creation_input_tokens": cache_creation,
                    "cache_read_input_tokens": cache_read,
                    "output_tokens": 2
                }
            }
        })
        .to_string()
    }

    fn user_line(text: &str) -> String {
        serde_json::json!({"type": "user", "message": {"role": "user", "content": text}})
            .to_string()
    }

    /// **The three not-usable shapes get three different answers** (#51; C14, #36,
    /// #29).
    ///
    /// The one place the distinction is decided. Every one of these is a machine
    /// the gate has something to say about, and saying the same thing about all
    /// three would be worse than saying nothing: two of them are not fixed by
    /// logging in.
    #[test]
    fn the_three_not_usable_shapes_are_told_three_different_things() {
        let spec = &CLAUDE_CODE_SPEC;
        let readiness =
            |login: LoginState| HarnessReadiness { login, ..HarnessReadiness::not_installed(spec) };

        // 1 — no credential at all: the vendor's own login command, with whatever
        // second step the spec declared.
        let none = readiness(LoginState::NoCredential {
            summary: "no login recorded".into(),
            provider_key: None,
        })
        .login_guidance()
        .expect("a machine with no credential is told what to run");
        assert_eq!(none.command, Some(spec.login.command));
        assert_eq!(none.then, spec.login.then);
        assert_eq!(none.variable, None, "there is no variable to set in this shape");
        assert!(
            none.sentence.contains(spec.login.credential_home),
            "the operator is told to run something and not why only they can: {}",
            none.sentence,
        );

        // 2 — a custom provider whose key is missing: no command helps, and the
        // variable is the whole of the fix (#29 — no ambient fallback).
        let missing = readiness(LoginState::NoCredential {
            summary: "the configured provider's key is missing".into(),
            provider_key: Some(ProviderKey {
                provider: "the operator's own".into(),
                env_var: "OPERATORS_SHELL_KEY".into(),
            }),
        })
        .login_guidance()
        .expect("a provider missing its key is told about the variable");
        assert_eq!(
            missing.command, None,
            "a login command was offered for a state no login command fixes",
        );
        assert_eq!(missing.variable.as_deref(), Some("OPERATORS_SHELL_KEY"));
        assert!(
            missing.sentence.contains("No login command will help"),
            "the sentence does not say that this is the shape logging in does not fix: {}",
            missing.sentence,
        );

        // 3 — `Unreadable`: a working installation, and telling this operator to
        // log in would be telling them to fix something that is not broken.
        let unreadable = readiness(LoginState::Unreadable { why: "an unknown format".into() })
            .login_guidance()
            .expect("an unreadable report is told what it is");
        assert_eq!(unreadable.command, None);
        assert_eq!(unreadable.variable, None);
        assert!(
            unreadable.sentence.contains("Nothing to log in to"),
            "an operator with a working installation is being told to log in: {}",
            unreadable.sentence,
        );

        // The two states with nothing to say. `NotInstalled`'s reason already
        // carries the only actionable sentence there is, and a logged-in harness
        // has nothing to fix.
        assert_eq!(readiness(LoginState::NotInstalled).login_guidance(), None);
        assert_eq!(readiness(LoginState::LoggedIn(AccountShape::ApiKey)).login_guidance(), None,);

        // **And none of the three respells the caveat.** That sentence is about a
        // machine that *is* logged in — the opposite state to all three — and it is
        // said once, from `REACHABILITY_NOT_AUTHORIZATION`.
        for guidance in [&none, &missing, &unreadable] {
            assert!(
                !guidance.sentence.contains("revoked or expired key clears this check"),
                "a guidance sentence respells the reachability caveat: {}",
                guidance.sentence,
            );
        }
    }

    #[test]
    fn the_program_and_the_argv_match_what_the_command_builders_already_produce() {
        // Checkpoints 1, 2 and 3 against `spawn`'s three shapes: `orch` gets the
        // brief alone, every unattended seat gets the permission flag first.
        let cc = claude_code();
        assert_eq!(cc.spec().program.bin, "claude");
        assert_eq!(
            cc.command_args(&Seat::new("BRIEF").for_the_operator()),
            vec!["--disallowedTools", "AskUserQuestion", "--system-prompt", "BRIEF"]
        );
        assert_eq!(
            cc.command_args(&Seat::new("BRIEF").with_permission_mode("auto")),
            vec![
                "--permission-mode",
                "auto",
                "--disallowedTools",
                "AskUserQuestion",
                "--system-prompt",
                "BRIEF"
            ]
        );
        // Checkpoint 3's second channel, and the reason it now exists: this
        // harness names its model in the environment, so a seat that carries one
        // adds nothing to argv. A harness whose `model_flag` is set gets the flag
        // from the same call — see codex's own test.
        assert_eq!(
            cc.command_args(&Seat::new("BRIEF").with_model("a-model").with_permission_mode("auto")),
            vec![
                "--permission-mode",
                "auto",
                "--disallowedTools",
                "AskUserQuestion",
                "--system-prompt",
                "BRIEF"
            ],
        );
    }

    #[test]
    fn every_seat_launch_and_resume_denies_the_question_dialog_before_the_brief() {
        let cc = claude_code();
        let seats = [
            Seat::new("BRIEF").for_the_operator(),
            Seat::new("BRIEF").with_permission_mode("auto"),
            Seat::new("BRIEF").with_model("m").with_permission_mode("auto"),
        ];
        for seat in &seats {
            for args in [cc.command_args(seat), cc.resume_args(seat, "s1").expect("resumes")] {
                let at = args.iter().position(|a| a == "--disallowedTools").expect("denied");
                assert_eq!(args[at + 1], "AskUserQuestion");
                assert!(args[at + 2].starts_with("--"), "{args:?}");
            }
        }
    }

    #[test]
    fn the_command_channel_covers_the_allowlist_and_nothing_beyond_it() {
        // Widening `ALLOWED_COMMANDS` is Tier 2; widening it without a spelling
        // here would send a pane a command the harness may not have.
        let spellings = claude_code().spec().commands.spellings;
        let canonical: Vec<&str> = spellings.iter().map(|(c, _)| *c).collect();
        assert_eq!(canonical, fleetor_core::command::ALLOWED_COMMANDS.to_vec());
    }

    #[test]
    fn the_gauge_window_and_the_guardrail_hook_are_the_live_constants() {
        // Not a copy of them — the same items. This test says so out loud so that
        // a later edit which replaces either with a literal is caught here.
        let spec = claude_code().spec();
        assert_eq!(spec.gauge.window_tokens, Some(1_000_000));
        assert_eq!(spec.guardrail.hook_file, guardrail::HOOK_FILE);
    }

    #[test]
    fn the_typing_profile_matches_the_bytes_the_pty_actually_writes() {
        // Checkpoint 9. The paste framing and the submit byte are pinned; the
        // 30 ms gap is the only delay on the message path (D-034, Tier 1.4) and
        // this is the value that must stay one number.
        let typing = &claude_code().spec().typing;
        assert!(typing.bracketed_paste);
        assert_eq!(typing.paste_start, b"\x1b[200~");
        assert_eq!(typing.paste_end, b"\x1b[201~");
        assert_eq!(typing.submit_bytes, b"\r");
        assert_eq!(typing.submit_gap_ms, 30);
    }

    #[test]
    fn the_project_key_is_the_canonicalization_the_trust_flag_and_the_gauge_share() {
        // Checkpoint 14's two halves agree: the method is `project_key`,
        // and the spec says that is what it is.
        let dir = std::env::temp_dir();
        assert_eq!(claude_code().project_key(&dir), project_key(&dir));
        assert!(claude_code().spec().project_identity.canonicalize);
    }

    /// Checkpoint 15's reader and its presence check agree on one session, and the
    /// check is exact: a prefix of the id is not the session (R19).
    #[test]
    fn claude_codes_presence_check_finds_the_session_its_reader_names_and_no_other() {
        let seat = std::env::temp_dir()
            .join(format!("fleetor-cc-has-session-{}", fleetor_core::time::now_ms()));
        let project = seat.join("projects").join("-tmp-slug");
        std::fs::create_dir_all(&project).expect("scratch seat");
        std::fs::write(project.join("abc-123.jsonl"), r#"{"type":"user"}"#).expect("a transcript");

        let cc = claude_code();
        let id = cc.session_id(&seat).expect("the reader names the session");
        assert!(cc.has_session(&seat, &id), "the check must find what the reader named");
        assert!(!cc.has_session(&seat, "abc"), "a prefix of the id is not the session");
        assert!(!cc.has_session(&seat, "zzz-999"), "an id with no transcript is absent");
        assert!(!cc.has_session(&seat.join("nowhere"), &id), "a missing seat holds nothing");
        let _ = std::fs::remove_dir_all(&seat);
    }

    #[test]
    fn seeding_through_the_harness_writes_the_keys_the_spec_names() {
        // Checkpoints 4 and 14 end to end, against a scratch directory — the same
        // property `placement`'s own rule buys: every filesystem effect is
        // confined to the directory it was handed.
        let scratch = std::env::temp_dir()
            .join(format!("fleetor-harness-seed-{}", fleetor_core::time::now_ms()));
        let cwd = scratch.join("work");
        std::fs::create_dir_all(&cwd).expect("scratch cwd");
        let config = scratch.join("config");

        let cc = claude_code();
        cc.seed_config_dir(&Seed::new(&config, &cwd, None)).expect("seed the config dir");

        let spec = cc.spec();
        let text = std::fs::read_to_string(config.join(spec.config_dir.seed_file))
            .expect("the seed file the spec names");
        let root: serde_json::Value = serde_json::from_str(&text).expect("valid json");
        for key in spec.config_dir.seed_keys {
            assert_eq!(root[key], serde_json::json!(true), "config key {key}");
        }
        let project = &root["projects"][cc.project_key(&cwd)];
        for key in spec.project_identity.trust_keys {
            assert_eq!(project[key], serde_json::json!(true), "trust key {key}");
        }

        std::fs::remove_dir_all(&scratch).ok();
    }

    #[test]
    fn no_assistant_line_means_no_reading_at_all() {
        let transcript = [user_line("hello")].join("\n");
        assert_eq!(last_turn_usage(&transcript), None);
    }

    /// The load-bearing finding from the spike: `input_tokens` alone would
    /// *drop* the instant prompt caching kicks in, which reads as the
    /// conversation shrinking when it only grew. The sum must keep climbing.
    #[test]
    fn usage_is_the_sum_of_all_three_input_fields_not_input_tokens_alone() {
        let turn_one = assistant_line(27_723, 0, 0);
        let turn_two = assistant_line(96, 0, 27_648);

        let after_turn_one = last_turn_usage(&turn_one).unwrap();
        let after_turn_two = last_turn_usage(&[turn_one, turn_two].join("\n")).unwrap();

        assert_eq!(after_turn_one, 27_723);
        assert_eq!(
            after_turn_two, 27_744,
            "must track the growing conversation, not just input_tokens (96)"
        );
        assert!(
            after_turn_two > after_turn_one,
            "a second turn must never look like it shrank the context"
        );
    }

    /// Two identical usage lines per real turn (same content, as Claude Code
    /// actually writes them) must not be double-counted or picked
    /// inconsistently — "last line" and "last real turn" have to agree.
    #[test]
    fn a_duplicated_usage_line_per_turn_does_not_change_the_reading() {
        let line = assistant_line(500, 0, 0);
        let once = last_turn_usage(&line).unwrap();
        let twice = last_turn_usage(&[line.clone(), line].join("\n")).unwrap();
        assert_eq!(once, twice);
    }

    /// Only the *last* assistant line counts — an earlier turn's usage must
    /// never win over a later, larger one.
    #[test]
    fn only_the_last_assistant_lines_usage_is_read() {
        let transcript =
            [assistant_line(1_000, 0, 0), user_line("more"), assistant_line(1_200, 0, 800)]
                .join("\n");
        assert_eq!(last_turn_usage(&transcript), Some(2_000));
    }

    #[test]
    fn a_line_that_is_not_json_is_skipped_rather_than_fatal() {
        let transcript = ["not json at all".to_string(), assistant_line(50, 0, 0)].join("\n");
        assert_eq!(last_turn_usage(&transcript), Some(50));
    }

    /// Claude Code names a transcript directory by replacing every character
    /// that is not a letter or digit — `_` included, and every worker's cwd is
    /// under `_shell`. Measured on disk: `.fleetor/_shell` is `-fleetor--shell`.
    #[test]
    fn the_transcript_directory_is_found_for_a_cwd_under_shell() {
        let source = TranscriptSource {
            harness: crate::placement::harness::claude_code(),
            config_dir: PathBuf::from("/cfg"),
            cwd: PathBuf::from("/nonexistent/.fleetor/_shell/worktrees/repo-f7f9/worker-2"),
            window_tokens: None,
        };
        let dir = project_dir(&source);
        assert!(
            dir.ends_with("-nonexistent--fleetor--shell-worktrees-repo-f7f9-worker-2"),
            "{}",
            dir.display()
        );
    }

    #[test]
    fn a_compaction_after_the_last_call_is_what_the_context_holds() {
        let boundary = serde_json::json!({
            "type": "system",
            "subtype": "compact_boundary",
            "compactMetadata": { "preTokens": 588_656, "postTokens": 11_284 }
        })
        .to_string();
        let compacted = [assistant_line(96, 0, 588_560), boundary.clone()].join("\n");
        assert_eq!(last_turn_usage(&compacted), Some(11_284));
        let then_a_call = [compacted, assistant_line(40, 0, 48_542)].join("\n");
        assert_eq!(
            last_turn_usage(&then_a_call),
            Some(48_582),
            "the next call is the newer reading"
        );
    }

    #[test]
    fn an_api_error_line_is_not_a_reading_of_zero() {
        let transcript = [assistant_line(390, 0, 500_000), assistant_line(0, 0, 0)].join("\n");
        assert_eq!(last_turn_usage(&transcript), Some(500_390));
        assert_eq!(last_turn_usage(&assistant_line(0, 0, 0)), None);
    }

    /// Shape copied from a line archived under `~/.fleetor/runs` (claude 2.1.302).
    const AUTH_ERROR: &str = r#"{"type":"assistant","message":{"model":"<synthetic>","role":"assistant","stop_reason":"stop_sequence","usage":{"input_tokens":0,"output_tokens":0},"content":[{"type":"text","text":"OAuth token revoked · Please run /login"}]},"error":"authentication_failed","isApiErrorMessage":true,"apiErrorStatus":401}"#;
    const END_TURN: &str = r#"{"type":"assistant","message":{"role":"assistant","stop_reason":"end_turn","usage":{"input_tokens":5},"content":[{"type":"text","text":"done"}]}}"#;
    const TURN_DURATION: &str = r#"{"type":"system","subtype":"turn_duration","durationMs":10}"#;

    #[test]
    fn a_synthetic_stand_in_reply_is_not_shown() {
        let line = r#"{"type":"assistant","isApiErrorMessage":false,"message":{"model":"<synthetic>","role":"assistant","content":[{"type":"text","text":"No response requested."}]}}"#;
        assert!(chat_items(line, "x", "/tmp").is_empty());
    }
    #[test]
    fn an_error_line_as_the_last_turn_is_errored() {
        let tail = format!("{END_TURN}\n{AUTH_ERROR}\n{TURN_DURATION}\n");
        let verdict = last_turn_verdict(&tail).expect("verdict");
        assert!(!verdict.rate_limited);
        assert_eq!(verdict.error, "authentication_failed");
        assert_eq!(verdict.text, "OAuth token revoked · Please run /login");
    }

    #[test]
    fn an_error_transcript_older_than_the_pane_is_not_read() {
        let home = std::env::temp_dir().join(format!("wp35-stale-{}", std::process::id()));
        let source = TranscriptSource {
            harness: &ClaudeCode,
            config_dir: home.join("cfg"),
            cwd: home.join("work"),
            window_tokens: None,
        };
        let dir = project_dir(&source);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.jsonl"), format!("{AUTH_ERROR}\n")).unwrap();
        let before = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        let after = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        assert!(ClaudeCode.read_attention(&source, before).is_some());
        assert_eq!(ClaudeCode.read_attention(&source, after), None);
        std::fs::remove_dir_all(&home).ok();
    }

    const USER_LINE: &str = r#"{"type":"user","message":{"role":"user","content":"next"}}"#;
    const TOOL_USE: &str = r#"{"type":"assistant","message":{"role":"assistant","stop_reason":"tool_use","content":[]}}"#;

    #[test]
    fn a_last_line_that_stopped_on_end_turn_is_an_ended_turn() {
        assert!(last_turn_ended(&format!("{END_TURN}\n{TURN_DURATION}\n")));
        assert!(!last_turn_ended(&format!("{END_TURN}\n{USER_LINE}\n")), "a new prompt reopens it");
        assert!(!last_turn_ended(&format!("{END_TURN}\n{TOOL_USE}\n")), "mid-turn is not ended");
        assert!(!last_turn_ended(&format!("{END_TURN}\n{AUTH_ERROR}\n")), "an error is not ended");
        assert!(!last_turn_ended(""));
    }

    #[test]
    fn a_sidechain_line_is_not_the_main_threads_last_turn() {
        let side =
            r#"{"isSidechain":true,"type":"assistant","message":{"stop_reason":"tool_use"}}"#;
        assert!(last_turn_ended(&format!("{END_TURN}\n{side}\n")));
        let side_end = END_TURN.replace(r#"{"type""#, r#"{"isSidechain":true,"type""#);
        assert!(!last_turn_ended(&format!("{side_end}\n")));
    }

    #[test]
    fn a_normal_turn_after_the_error_clears_it() {
        assert_eq!(last_turn_verdict(&format!("{AUTH_ERROR}\n{END_TURN}\n")), None);
        assert_eq!(last_turn_verdict(&format!("{END_TURN}\n{TURN_DURATION}\n")), None);
        assert_eq!(last_turn_verdict(""), None);
    }

    #[test]
    fn a_429_or_rate_limit_error_value_is_rate_limited() {
        let by_status = AUTH_ERROR.replace("401", "429");
        assert!(last_turn_verdict(&by_status).expect("verdict").rate_limited);
        let by_value = AUTH_ERROR.replace("authentication_failed", "rate_limit");
        assert!(last_turn_verdict(&by_value).expect("verdict").rate_limited);
    }

    #[test]
    fn the_tail_read_is_bounded_and_starts_on_a_line() {
        let dir = std::env::temp_dir().join(format!("wp35-tail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.jsonl");
        let filler = format!("{END_TURN}\n").repeat(5_000);
        std::fs::write(&path, format!("{filler}{AUTH_ERROR}\n")).unwrap();
        let tail = read_tail(&path, 4096).expect("tail");
        assert!(tail.len() <= 4096 && tail.len() < filler.len());
        assert!(tail.lines().all(|l| serde_json::from_str::<serde_json::Value>(l).is_ok()));
        assert!(last_turn_verdict(&tail).is_some());
        std::fs::remove_dir_all(&dir).ok();
    }

    // --- spend (WP-34, D-164) ---

    fn spend_dir(name: &str, files: &[(&str, Vec<String>)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-spend-{}-{name}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for (file, lines) in files {
            std::fs::write(dir.join(file), lines.join("\n") + "\n").unwrap();
        }
        dir
    }

    fn call(id: &str, at: &str, input: u64, output: u64) -> String {
        serde_json::json!({
            "type": "assistant", "timestamp": at,
            "message": { "id": id, "usage": {
                "input_tokens": input, "output_tokens": output,
                "cache_read_input_tokens": 100, "cache_creation_input_tokens": 10 } },
        })
        .to_string()
    }

    fn cost_line(usd: f64, unknown: bool, output: u64) -> String {
        serde_json::json!({
            "type": "cost-state", "totalCostUSD": usd, "hasUnknownModelCost": unknown,
            "modelUsage": { "claude-sonnet-x": { "inputTokens": 7, "outputTokens": output,
                "cacheReadInputTokens": 500, "cacheCreationInputTokens": 50, "thinkingTokens": 3 } },
        })
        .to_string()
    }

    const BOUNDARY: &str = r#"{"type":"system","subtype":"compact_boundary"}"#;

    /// An ended session is the vendor's own total, taken from its last cost-state,
    /// with the vendor's compactions counted beside it.
    #[test]
    fn an_ended_session_is_priced_from_its_last_cost_state() {
        let dir = spend_dir(
            "ended",
            &[(
                "s1.jsonl",
                vec![
                    call("m1", "2026-10-18T02:07:11.123Z", 2, 5),
                    BOUNDARY.into(),
                    BOUNDARY.into(),
                    cost_line(1.5, false, 90),
                    cost_line(4.43, false, 100),
                ],
            )],
        );
        let ledger = ClaudeCode.read_spend(&dir).unwrap();
        let s = &ledger.sessions[0];
        assert_eq!((s.id.as_str(), s.usd, s.compactions), ("s1", Some(4.43), 2));
        assert_eq!(
            s.tokens,
            Tokens {
                total: 0,
                input: 7,
                output: 100,
                cache_read: 500,
                cache_write: 50,
                reasoning: 3
            }
        );
        assert_eq!(ledger.unit, "list price at session end");
    }

    /// The run's count takes calls from its start on, subagents' included, each once.
    #[test]
    fn tokens_since_counts_subagents_once_and_skips_earlier_calls() {
        let at = "2026-10-18T02:07:11.123Z";
        let dir = spend_dir(
            "since",
            &[(
                "s1.jsonl",
                vec![
                    call("old", "2026-10-18T02:00:00.000Z", 900, 900),
                    call("m1", at, 2, 5),
                    call("m1", at, 2, 5),
                    cost_line(4.43, false, 9_000),
                ],
            )],
        );
        let sub = dir.join("p/s1/subagents/workflows/w1");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("agent-a.jsonl"), call("m2", at, 3, 7)).unwrap();
        let count = ClaudeCode.tokens_since(&dir, iso_ms(at).unwrap()).unwrap();
        assert_eq!(count, TokenCount { input: 25, cached: 200, output: 12 });
    }

    /// A price the vendor flagged unknown is withheld, with the tokens kept.
    #[test]
    fn an_unknown_model_cost_is_refused_not_shown() {
        let dir = spend_dir("unknown", &[("s1.jsonl", vec![cost_line(9.9, true, 40)])]);
        let ledger = ClaudeCode.read_spend(&dir).unwrap();
        let s = &ledger.sessions[0];
        assert_eq!(s.usd, None);
        assert!(s.note.as_deref().unwrap().contains("hasUnknownModelCost"));
        assert_eq!(s.tokens.output, 40);
    }

    /// A session with no cost-state has no price, and its tokens are the calls
    /// summed once by message id.
    #[test]
    fn a_live_session_has_tokens_and_no_price_and_counts_each_call_once() {
        let dir = spend_dir(
            "live",
            &[(
                "s1.jsonl",
                vec![
                    call("m1", "2026-10-18T02:07:11.123Z", 2, 5),
                    call("m1", "2026-10-18T02:07:11.123Z", 2, 5),
                    call("m2", "2026-10-18T02:07:12.000Z", 3, 7),
                ],
            )],
        );
        let ledger = ClaudeCode.read_spend(&dir).unwrap();
        let s = &ledger.sessions[0];
        assert_eq!(s.usd, None);
        assert_eq!((s.tokens.input, s.tokens.output), (5, 12));
        assert!(s.note.as_deref().unwrap().contains("had not ended"));
    }

    /// A seat that never ran has no transcript and says so rather than reading zero.
    #[test]
    fn a_seat_with_no_transcript_is_unavailable() {
        let dir = spend_dir("none", &[]);
        assert!(matches!(ClaudeCode.read_spend(&dir), Err(SpendGap::Unavailable(_))));
    }

    #[test]
    fn iso_timestamps_read_to_epoch_milliseconds() {
        assert_eq!(iso_ms("2026-10-18T02:07:11.123Z"), Some(1_792_289_231_123));
        assert_eq!(iso_ms("2024-02-29T23:59:59Z"), Some(1_709_251_199_000));
        assert_eq!(iso_ms("not a time"), None);
    }

    fn seat_with(fixture: &str, sub: &str, name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-actions-{}-{}",
            std::process::id(),
            fleetor_core::time::now_ms()
        ));
        std::fs::create_dir_all(dir.join(sub)).unwrap();
        std::fs::write(dir.join(sub).join(name), fixture).unwrap();
        dir
    }

    #[test]
    fn a_transcript_yields_each_tool_call_once_in_order() {
        let seat = seat_with(
            include_str!("../../tests/fixtures/actions/claude-code.jsonl"),
            "p",
            "s.jsonl",
        );
        let got = ClaudeCode.read_actions(&seat).expect("a readable transcript");
        let shown: Vec<_> = got.iter().map(|a| (a.tool.as_str(), a.what.as_str())).collect();
        assert_eq!(
            shown,
            [
                ("edited", "docs/mockups/chat-ux.html"),
                ("read", ".shots/ideal.png"),
                ("edited", "docs/superpowers/specs/2026-10-17-context-system.md"),
                ("ran", "fleet task show 50; git status | head -5; git log --oneline | head -3; ls packag"),
                ("ran", "fleet task update 50 --status in-progress; npm install 2>&1 | tail -2; wc -l pac"),
            ],
            "the duplicated assistant line counts once"
        );
        assert!(got.windows(2).all(|w| w[0].at <= w[1].at));
        assert_eq!(got[0].at, iso_ms("2026-10-17T23:50:45.326Z").unwrap());
        let _ = std::fs::remove_dir_all(&seat);
    }

    #[test]
    fn a_seat_with_no_transcript_yields_no_actions_rather_than_none_done() {
        let empty = std::env::temp_dir().join("fleetor-actions-none");
        assert_eq!(ClaudeCode.read_actions(&empty), None);
    }
}

// --- chat (D-383, docs/notes/chat-view-notes.md) ---------------------------------

/// The record types the chat view reads; every other line is skipped unparsed
/// (most of a large transcript is `api-request` records).
const CHAT_TYPES: [&str; 4] =
    [r#""type":"user""#, r#""type":"assistant""#, r#""type":"attachment""#, r#""type":"system""#];

fn chat_text(text: &str, id: &str) -> Vec<crate::chat::ChatItem> {
    use crate::chat::{Body, ChatItem};
    if text.starts_with("[Request interrupted") {
        return vec![ChatItem::new(id, Body::Divider { text: "Interrupted".into() })];
    }
    // Slash-command, bash-mode and notification wrappers.
    if text.starts_with('<') {
        return Vec::new();
    }
    crate::chat::split_frames(text, id)
}

fn tool_output(content: &serde_json::Value) -> String {
    match content {
        serde_json::Value::String(s) => crate::chat::clip(s),
        serde_json::Value::Array(blocks) => crate::chat::clip(
            &blocks
                .iter()
                .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        _ => String::new(),
    }
}

fn chat_items(line: &str, id: &str, cwd: &str) -> Vec<crate::chat::ChatItem> {
    use crate::chat::{Body, ChatItem};
    if !CHAT_TYPES.iter().any(|t| line.contains(t)) {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { return Vec::new() };
    if v.get("isMeta").and_then(|b| b.as_bool()) == Some(true)
        || v.get("isCompactSummary").and_then(|b| b.as_bool()) == Some(true)
    {
        return Vec::new();
    }
    let str_at = |ptr: &str| v.pointer(ptr).and_then(|s| s.as_str());
    match str_at("/type") {
        Some("system") if str_at("/subtype") == Some("compact_boundary") => {
            vec![ChatItem::new(id, Body::Divider { text: "Context compacted".into() })]
        }
        Some("attachment") if str_at("/attachment/type") == Some("queued_command") => {
            str_at("/attachment/prompt").map(|p| chat_text(p, id)).unwrap_or_default()
        }
        Some("user") => match v.pointer("/message/content") {
            Some(serde_json::Value::String(s)) => chat_text(s, id),
            Some(serde_json::Value::Array(blocks)) => blocks
                .iter()
                .enumerate()
                .flat_map(|(n, b)| match b.get("type").and_then(|t| t.as_str()) {
                    Some("text") => b
                        .get("text")
                        .and_then(|t| t.as_str())
                        .map(|t| chat_text(t, &format!("{id}.{n}")))
                        .unwrap_or_default(),
                    Some("tool_result") => {
                        let Some(tool) = b.get("tool_use_id").and_then(|t| t.as_str()) else {
                            return Vec::new();
                        };
                        let failed = b.get("is_error").and_then(|e| e.as_bool()) == Some(true);
                        let output = b.get("content").map(tool_output).unwrap_or_default();
                        vec![ChatItem::new(tool, Body::ToolDone { failed, output })]
                    }
                    _ => Vec::new(),
                })
                .collect(),
            _ => Vec::new(),
        },
        Some("assistant") => {
            if v.get("isApiErrorMessage").and_then(|b| b.as_bool()) == Some(true) {
                let text = str_at("/error").unwrap_or("the API returned an error").to_string();
                return vec![ChatItem::new(id, Body::Error { text })];
            }
            // Claude Code's own stand-in reply (model `<synthetic>`), e.g. "No response requested."
            // when it closes a turn left open; nobody said it (D-483).
            if str_at("/message/model") == Some("<synthetic>") {
                return Vec::new();
            }
            let Some(blocks) = v.pointer("/message/content").and_then(|c| c.as_array()) else {
                return Vec::new();
            };
            blocks
                .iter()
                .enumerate()
                .filter_map(|(n, b)| match b.get("type").and_then(|t| t.as_str()) {
                    Some("text") => {
                        let text =
                            b.get("text").and_then(|t| t.as_str()).unwrap_or_default().trim();
                        (!text.is_empty()).then(|| {
                            ChatItem::new(
                                format!("{id}.{n}"),
                                Body::Assistant { text: text.to_string() },
                            )
                        })
                    }
                    Some("tool_use") => {
                        let tool = b.get("id").and_then(|t| t.as_str())?;
                        let name = b.get("name").and_then(|t| t.as_str()).unwrap_or_default();
                        let input = b.get("input").cloned().unwrap_or(serde_json::Value::Null);
                        if name == "AskUserQuestion" {
                            let question = input
                                .pointer("/questions/0/question")
                                .and_then(|q| q.as_str())
                                .unwrap_or("A question is waiting in the terminal.")
                                .to_string();
                            return Some(ChatItem::new(tool, Body::Ask { question }));
                        }
                        let action = Action::of(0, name, &input, cwd);
                        Some(ChatItem::new(
                            tool,
                            Body::Tool { name: action.tool, what: action.what },
                        ))
                    }
                    _ => None,
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod chat_tests {
    use super::chat_items;
    use crate::chat::Body;

    fn bodies(line: &str) -> Vec<Body> {
        chat_items(line, "7", "/w").into_iter().map(|i| i.body).collect()
    }

    #[test]
    fn records_become_chat_items() {
        assert_eq!(
            bodies(r#"{"type":"user","message":{"content":"[fleet · orch] take #3"}}"#),
            vec![Body::Fleet { from: "orch".into(), to_all: false, text: "take #3".into() }]
        );
        assert_eq!(
            bodies(
                r#"{"type":"attachment","attachment":{"type":"queued_command","prompt":"stop after this"}}"#
            ),
            vec![Body::Typed { text: "stop after this".into() }]
        );
        let tool = chat_items(
            r#"{"type":"assistant","message":{"id":"m","content":[{"type":"tool_use","id":"tu1","name":"Bash","input":{"command":"cargo test\nmore"}}]}}"#,
            "7",
            "/w",
        );
        assert_eq!(tool[0].id, "tu1");
        assert_eq!(tool[0].body, Body::Tool { name: "ran".into(), what: "cargo test".into() });
        let done = chat_items(
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu1","content":"ok","is_error":true}]}}"#,
            "8",
            "/w",
        );
        assert_eq!(
            (done[0].id.as_str(), done[0].body.clone()),
            ("tu1", Body::ToolDone { failed: true, output: "ok".into() })
        );
        assert_eq!(
            bodies(
                r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""},{"type":"text","text":" Done. "}]}}"#
            ),
            vec![Body::Assistant { text: "Done.".into() }]
        );
        assert_eq!(
            bodies(
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"q","name":"AskUserQuestion","input":{"questions":[{"question":"Which branch?"}]}}]}}"#
            ),
            vec![Body::Ask { question: "Which branch?".into() }]
        );
        assert_eq!(
            bodies(
                r#"{"type":"assistant","isApiErrorMessage":true,"error":"authentication_failed","message":{"content":[]}}"#
            ),
            vec![Body::Error { text: "authentication_failed".into() }]
        );
        assert_eq!(
            bodies(r#"{"type":"system","subtype":"compact_boundary"}"#),
            vec![Body::Divider { text: "Context compacted".into() }]
        );
    }

    #[test]
    fn noise_is_skipped() {
        for line in [
            r#"{"type":"api-request","body":{}}"#,
            r#"{"type":"user","isMeta":true,"message":{"content":"x"}}"#,
            r#"{"type":"user","isCompactSummary":true,"message":{"content":"summary"}}"#,
            r#"{"type":"user","message":{"content":"<command-name>/clear</command-name>"}}"#,
            r#"{"type":"attachment","attachment":{"type":"file","path":"a"}}"#,
            "not json",
        ] {
            assert!(bodies(line).is_empty(), "{line}");
        }
        assert_eq!(
            bodies(r#"{"type":"user","message":{"content":"[Request interrupted by user]"}}"#),
            vec![Body::Divider { text: "Interrupted".into() }]
        );
    }
}

#[cfg(test)]
mod chat_smoke {
    /// `CHAT_SMOKE=<transcript> cargo test --lib chat_smoke -- --ignored --nocapture`:
    /// counts what the chat reader makes of a real file; prints no content.
    #[test]
    #[ignore]
    fn counts_a_real_transcript() {
        let Ok(path) = std::env::var("CHAT_SMOKE") else { return };
        let mut cursor = None;
        let mut counts = std::collections::BTreeMap::<String, usize>::new();
        loop {
            let page =
                crate::chat::read_page(std::path::Path::new(&path), cursor.as_ref(), |l, id| {
                    super::chat_items(l, id, "")
                })
                .unwrap();
            if page.items.is_empty() && cursor.as_ref() == Some(&page.cursor) {
                break;
            }
            for item in &page.items {
                let kind =
                    serde_json::to_value(item).unwrap()["kind"].as_str().unwrap().to_string();
                *counts.entry(kind).or_default() += 1;
            }
            cursor = Some(page.cursor);
        }
        println!("{counts:?}");
    }
}
