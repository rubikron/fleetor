//! opencode: its spec, its `Harness` impl, its probe and its seat config (WP-32, D-140–D-150).

use std::path::{Path, PathBuf};

use fleetor_core::event::NoticeLevel;
use serde_json::{json, Map, Value};

use super::claude_code::{first_on_path, project_key, vendor_version};
use super::harness::*;
use crate::guardrail;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenCode;

pub(super) static OPENCODE: OpenCode = OpenCode;

pub fn opencode() -> &'static dyn Harness {
    &OPENCODE
}

/// The custom primary agent that carries the brief (D-145).
const AGENT: &str = "fleetor";
const BRIEF_FILE: &str = "brief.md";
/// Where the operator's own config lives, under their `HOME` (D-146).
const OPERATOR_CONFIG: &str = ".config/opencode/opencode.json";
/// The runtime override, which outranks a target repo's `opencode.json` (D-147).
const CONTENT_ENV: &str = "OPENCODE_CONFIG_CONTENT";
/// The shape `debug agents` reports a resolved posture in (D-149).
const AGENTS_SCHEMA: &str = "agents[].permissions[action,resource,effect]";
/// In-pane tools that open a dialog and hold the turn, unseen by the fleet (D-333).
pub(super) const DIALOG_TOOLS: &[&str] = &["question"];

pub const OPENCODE_SPEC: HarnessSpec = HarnessSpec {
    name: "opencode",
    mark: "OC",
    login: LoginInstruction {
        command: "opencode auth login",
        then: None,
        credential_home: "opencode's own database in its data directory",
    },
    // D-144 as amended by D-149: `--standalone` so the seat's environment reaches
    // config; the posture is config, not `--auto`.
    program: Program { bin: "opencode", base_args: &["--standalone"] },
    brief: BriefCarrier {
        argv_flag: None,
        config_key: Some("prompt"),
        replaces_system_prompt: true,
        writes_into_worktree: false,
        worktree_file: None,
        worktree_header: "",
    },
    posture: Posture {
        model_env: None,
        declared_models: &[],
        model_flag: None,
        permission_flag: None,
        sandbox_keys: &[("permission.*", "allow"), ("permission.external_directory", "deny")],
        verified_as: &[
            PostureExpectation { row: "approval", written_key: "permission.*", resolved: "allow" },
            PostureExpectation {
                row: "filesystem",
                written_key: "permission.external_directory",
                resolved: "deny",
            },
        ],
        verified_against_schema: Some(AGENTS_SCHEMA),
        bounded_by_guardrail: false,
    },
    config_dir: ConfigDir {
        env_var: "OPENCODE_CONFIG_DIR",
        seed_file: "opencode.json",
        seed_keys: &["default_agent", "agent"],
        seed_merges: false,
    },
    credentials: Credentials {
        scrubbed_env: &["OPENCODE_CONFIG", "OPENCODE_DB", "OPENCODE_PERMISSION"],
    },
    // D-143: the operator's real data dir holds the login; only config moves.
    isolation: ConfigAndCredentialIsolation {
        config_env: "OPENCODE_CONFIG_DIR",
        credential_env: None,
        operator_store_follows_home: false,
        private_home: false,
        fenced_env: &[],
        seeds_from_operator: true,
    },
    guardrail: GuardrailInstall {
        settings_file: "plugins/fleetor-guardrail.js",
        hook_event: "execute.before",
        write_tools: &["shell", "write", "edit", "patch", "worktree_remove"],
        read_tools: &["read", "glob", "grep", "list"],
        hook_file: guardrail::HOOK_FILE,
        settings_in_worktree: false,
        guards_the_operators_seat: true,
    },
    outbound: Outbound { sandboxed: false, socket_reachable: true, reachability_keys: &[] },
    bring_up: BringUp::AtOnce,
    typing: TypingProfile {
        bracketed_paste: true,
        paste_start: b"\x1b[200~",
        paste_end: b"\x1b[201~",
        submit_bytes: b"\r",
        submit_gap_ms: 30,
    },
    commands: CommandChannel { spellings: &[("/clear", "/new"), ("/compact", "/compact")] },
    // D-151: `current.json` carries the vendor's own step usage and window.
    gauge: GaugeSource { reads_transcript: true, window_tokens: None },
    orphans: OrphanNames { comm_suffixes: &["opencode"] },
    transcript: Transcript {
        subdir: "sessions",
        file_ext: "jsonl",
        format: "opencode-events-jsonl",
        transport: Transport::Rename,
        depth: 1,
    },
    // D-150: no first-run dialog, measured.
    project_identity: ProjectIdentityAndTrust {
        canonicalize: true,
        exact_path_match: true,
        first_run_gate: false,
        trust_file: "",
        trust_keys: &[],
    },
    // D-151: the sessions plugin records the id; `--session` reopens it.
    resume: Resume::Supported,
};

const NEEDLES: &[Needle] = &[
    ("cp 1 — program.base_args", "--standalone", |s| s.program.base_args.to_vec()),
    ("cp 3 — posture.sandbox_keys", "permission.external_directory", |s| {
        s.posture.sandbox_keys.iter().map(|(k, _)| *k).collect()
    }),
    ("cp 4 — config_dir.env_var", "OPENCODE_CONFIG_DIR", |s| vec![s.config_dir.env_var]),
    ("cp 4 — config_dir.seed_file", "opencode.json", |s| vec![s.config_dir.seed_file]),
    ("cp 4 — config_dir.seed_keys", "default_agent", |s| s.config_dir.seed_keys.to_vec()),
    ("cp 5 — credentials.scrubbed_env", "OPENCODE_PERMISSION", |s| {
        s.credentials.scrubbed_env.to_vec()
    }),
    ("cp 7 — guardrail.settings_file", "plugins/fleetor-guardrail.js", |s| {
        vec![s.guardrail.settings_file]
    }),
    ("cp 7 — guardrail.hook_event", "execute.before", |s| vec![s.guardrail.hook_event]),
    ("cp 13 — transcript.format", "opencode-events-jsonl", |s| vec![s.transcript.format]),
];

/// The seat's own config: the brief's agent, made the default, and the posture
/// keys off the spec. `model` only when the gate picked one (D-141).
fn seat_config(prompt: &str, model: Option<&str>) -> Value {
    let mut root = json!({
        "default_agent": AGENT,
        "agent": { AGENT: { "description": "FLEETOR seat", "mode": "primary", "prompt": prompt } },
    });
    if let Some(model) = model {
        root["model"] = json!(model);
    }
    for (key, value) in OPENCODE_SPEC.posture.sandbox_keys {
        set_path(&mut root, key, json!(value));
    }
    for tool in DIALOG_TOOLS {
        root["permission"][tool] = json!("deny");
    }
    root
}

fn set_path(root: &mut Value, dotted: &str, value: Value) {
    let mut at = root;
    let segments: Vec<&str> = dotted.split('.').collect();
    for segment in &segments[..segments.len() - 1] {
        if !at.get(*segment).is_some_and(Value::is_object) {
            at[*segment] = Value::Object(Map::new());
        }
        at = at.get_mut(*segment).expect("just ensured");
    }
    at[segments[segments.len() - 1]] = value;
}

fn write_atomically(file: &Path, text: &str) -> Result<(), String> {
    crate::safe_write::replace(file, text)
}

/// The guardrail plugin (D-142): shapes opencode's tool input into what
/// `write_guardrail.py` reads, runs it, and throws on a refusal.
/// The sessions plugin (D-151): each session's durable events, appended to
/// `<transcript subdir>/<sessionID>.jsonl`.
const SESSIONS_PLUGIN_FILE: &str = "plugins/fleetor-sessions.js";
const SESSIONS_PLUGIN: &str = r#"import { appendFileSync, mkdirSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const SESSIONS = __SESSIONS__
const CURRENT = __CURRENT__
const AGENT = __AGENT__

let current = null

async function windowOf(ctx, model) {
  try {
    const listed = await ctx.model.list()
    const found = (listed?.data ?? listed ?? []).find(
      (m) => m.providerID === model?.providerID && (m.id === model?.id || m.modelID === model?.id),
    )
    return found?.limit?.context
  } catch {
    return undefined
  }
}

function record(next) {
  current = next
  writeFileSync(CURRENT + '.tmp', JSON.stringify(current))
  renameSync(CURRENT + '.tmp', CURRENT)
}

export default {
  id: 'fleetor-sessions',
  async setup(ctx) {
    mkdirSync(SESSIONS, { recursive: true })
    ;(async () => {
      for await (const event of ctx.event.subscribe({})) {
        const id = event.data?.sessionID
        if (!id) continue
        try {
          if (event.durable) appendFileSync(join(SESSIONS, id + '.jsonl'), JSON.stringify(event) + '\n')
          if (event.type === 'session.step.started' && event.data.agent === AGENT) {
            const window = await windowOf(ctx, event.data.model)
            record({ ...(current?.sessionID === id ? current : {}), sessionID: id, window })
          }
          if (event.type === 'session.step.ended' && current?.sessionID === id) {
            const t = event.data.tokens ?? {}
            const used = (t.input ?? 0) + (t.cache?.read ?? 0) + (t.cache?.write ?? 0)
            if (used > 0) record({ ...current, used })
          }
        } catch {}
      }
    })()
  },
}
"#;
/// The seat's current `fleetor` session (D-151), in the config dir.
const CURRENT_FILE: &str = "current.json";
/// opencode's project config, loaded from the cwd and every directory above it:
/// a plugin a worker wrote there would run outside the sandbox (D-239). File tools
/// meet `--deny` in the worktree and `external_directory` above it.
const PROJECT_CONFIG: &[&str] = &[".opencode", "opencode.json", "opencode.jsonc"];

const PLUGIN: &str = r#"import { spawnSync } from 'node:child_process'
import { resolve } from 'node:path'

const COMMAND = __COMMAND__
const EVENT = __EVENT__
const PROFILE = __PROFILE__
const SANDBOX_EXEC = __SANDBOX_EXEC__
const WRAPPED_SHELL = __WRAPPED_SHELL__
const quote = (s) => "'" + s.replace(/'/g, "'\\''") + "'"
const PATCH_HEADER = /^\*\*\* (?:Add File|Update File|Delete File|Move to): (.+)$/gm

function shaped(tool, input, cwd) {
  if (tool === 'shell') return [{ command: input.command }, input.workdir ? resolve(cwd, input.workdir) : cwd]
  if (tool === 'patch') return [{ edits: [...String(input.patchText ?? '').matchAll(PATCH_HEADER)].map((m) => ({ file_path: m[1].trim() })) }, cwd]
  if (tool === 'worktree_remove') return [{ path: input.directory }, cwd]
  return [input, cwd]
}

export default {
  id: 'fleetor-guardrail',
  async setup(ctx) {
    ctx.tool.hook(EVENT, async (event) => {
      const named = typeof event.tool === 'string' ? event.tool : event.tool?.name
      const tool = named === 'bash' ? 'shell' : named
      const [tool_input, cwd] = shaped(tool, event.input ?? {}, process.cwd())
      const run = spawnSync('/bin/sh', ['-c', COMMAND], {
        input: JSON.stringify({ tool_name: tool, tool_input, cwd }),
        encoding: 'utf8',
      })
      let answer
      try {
        answer = JSON.parse(run.stdout)
      } catch {
        throw new Error('FLEETOR write guardrail: the guardrail itself failed and refused this call (' +
          (run.error?.message || run.stderr || 'no answer') + '). Tell the operator with `fleet send operator`.')
      }
      const out = answer?.hookSpecificOutput
      if (out?.permissionDecision === 'deny') throw new Error(out.permissionDecisionReason)
      if (PROFILE && tool === 'shell') {
        const command = event.input?.command
        if (typeof command !== 'string') throw new Error('FLEETOR sandbox: a shell call without a command string is refused.')
        event.input = { ...event.input, command: [SANDBOX_EXEC, '-f', quote(PROFILE), WRAPPED_SHELL, '-c', quote(command)].join(' ') }
      }
    })
  },
}
"#;

impl Harness for OpenCode {
    fn spec(&self) -> &'static HarnessSpec {
        &OPENCODE_SPEC
    }

    fn literal_needles(&self) -> &'static [Needle] {
        NEEDLES
    }

    fn project_key(&self, cwd: &Path) -> String {
        project_key(cwd)
    }

    fn seed_config_dir(&self, seed: &Seed<'_>) -> Result<Vec<(NoticeLevel, String)>, String> {
        if seed.brief.trim().is_empty() {
            return Err("an opencode seat needs its brief before it is seeded".to_string());
        }
        let dir = seed.config_dir;
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("create config dir {}: {e}", dir.display()))?;
        let mut notices = Vec::new();

        let snapshot = seed.operator_home.map(|home| home.join(OPERATOR_CONFIG));
        let mut root = match snapshot.as_deref().map(std::fs::read_to_string) {
            Some(Ok(text)) => match serde_json::from_str::<Value>(&text) {
                Ok(value) if value.is_object() => value,
                _ => {
                    notices.push((
                        NoticeLevel::Warn,
                        format!(
                            "{} is not plain JSON, so this opencode seat starts without your \
                             providers from it",
                            snapshot
                                .as_deref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default(),
                        ),
                    ));
                    Value::Object(Map::new())
                }
            },
            _ => Value::Object(Map::new()),
        };

        let brief = dir.join(BRIEF_FILE);
        crate::safe_write::replace(&brief, seed.brief)?;
        let seat = seat_config(&format!("{{file:{}}}", brief.display()), None);
        for (key, value) in seat.as_object().expect("an object") {
            root[key] = value.clone();
        }

        let text =
            serde_json::to_string_pretty(&root).map_err(|e| format!("encode config: {e}"))?;
        write_atomically(&dir.join(OPENCODE_SPEC.config_dir.seed_file), &text)?;

        let sessions = dir.join(OPENCODE_SPEC.transcript.subdir);
        let plugin = dir.join(SESSIONS_PLUGIN_FILE);
        if let Some(parent) = plugin.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        let source = SESSIONS_PLUGIN
            .replace("__SESSIONS__", &json!(sessions).to_string())
            .replace("__CURRENT__", &json!(dir.join(CURRENT_FILE)).to_string())
            .replace("__AGENT__", &json!(AGENT).to_string());
        write_atomically(&plugin, &source)?;
        Ok(notices)
    }

    /// D-140: the login is opencode's own store, so there is nothing to carry.
    fn read_operator_login(&self, _operator_home: Option<&Path>) -> Option<OperatorLogin> {
        Some(OperatorLogin::new())
    }

    fn ask_models(&self, bin: &Path, at: &Installation<'_>) -> Result<Vec<ModelChoice>, String> {
        let mut cmd = probe_command(bin, &["models"], at.path, at.home);
        if let Some(dir) = at.config_dir {
            cmd.env(OPENCODE_SPEC.config_dir.env_var, dir);
        }
        let out = output_within(&mut cmd, "", ASK_LIMIT).map_err(|e| e.to_string())?;
        let listed = stdout_of(out).ok_or_else(|| "`models` failed".to_string())?;
        Ok(listed
            .lines()
            .map(str::trim)
            .filter(|line| line.contains('/') && !line.contains(' '))
            .map(|slug| ModelChoice { slug: slug.to_string(), display_name: slug.to_string() })
            .collect())
    }

    fn diagnose(&self, facts: &MachineFacts<'_>) -> HarnessReadiness {
        let spec = &OPENCODE_SPEC;
        let invoked = spec.program.bin;
        let Some(resolved) = first_on_path(facts.path, invoked) else {
            return HarnessReadiness::not_installed(spec);
        };
        let through_the_name = vendor_version(Path::new(invoked), facts.path);
        let through_the_binary = vendor_version(&resolved, facts.path);
        HarnessReadiness {
            harness: spec,
            invoked: invoked.to_string(),
            readings_agree: through_the_name == through_the_binary,
            version: through_the_binary,
            login: LoginState::LoggedIn(AccountShape::CustomProvider {
                name: "opencode's own providers".to_string(),
                env_var: None,
            }),
            provider: None,
            models: offered_models(
                spec,
                self.ask_models(
                    &resolved,
                    &Installation {
                        home: facts.home,
                        path: Some(facts.path),
                        ..Default::default()
                    },
                ),
            ),
            posture: resolved_posture(&resolved, facts),
            resolved: Some(resolved),
        }
    }

    fn install_guardrail(
        &self,
        at: &crate::guardrail::GuardrailPlacement<'_>,
    ) -> Result<Vec<(NoticeLevel, String)>, String> {
        let spec = &self.spec().guardrail;
        let protect: Vec<_> = PROJECT_CONFIG.iter().map(|rel| at.cwd.join(rel)).collect();
        let mut flags = Vec::new();
        let mut profile = None;
        let mut notices = Vec::new();
        if let Some(sandbox) = at.sandbox {
            for path in &protect {
                flags.push("--deny".to_string());
                flags.push(guardrail::quote(&path.to_string_lossy()));
            }
            profile = guardrail::install_profile(
                at,
                sandbox,
                PROJECT_CONFIG,
                "D-239, D-336",
                &mut notices,
            )?;
        }
        let (command, said) = guardrail::prepare_with(spec, at, &flags)?;
        notices.extend(said);
        let plugin = at.config_dir.join(spec.settings_file);
        if let Some(parent) = plugin.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        // The command last: it carries paths, which must not be read as placeholders.
        let text = PLUGIN
            .replace("__EVENT__", &json!(spec.hook_event).to_string())
            .replace("__SANDBOX_EXEC__", &json!(guardrail::SANDBOX_EXEC).to_string())
            .replace("__WRAPPED_SHELL__", &json!(guardrail::WRAPPED_SHELL).to_string())
            .replace("__PROFILE__", &json!(profile).to_string())
            .replace("__COMMAND__", &json!(command).to_string());
        guardrail::install_document(spec, at, &text)?;
        Ok(notices)
    }

    fn command_args(&self, _seat: &Seat<'_>) -> Vec<String> {
        self.spec().program.base_args.iter().map(|a| (*a).to_string()).collect()
    }

    /// The brief rides inline: `CONTENT` outranks the seed file and a target
    /// repo's own `opencode.json` (D-147).
    fn pane_env(&self, seat: &Seat<'_>) -> Vec<(String, String)> {
        vec![(CONTENT_ENV.to_string(), seat_config(seat.brief, seat.model).to_string())]
    }

    /// `--session <id>` continues in place (measured, paid spike); the brief and
    /// posture still arrive through `pane_env`.
    fn resume_args(&self, seat: &Seat<'_>, session_id: &str) -> Option<Vec<String>> {
        let mut args = self.command_args(seat);
        args.extend(["--session".to_string(), session_id.to_string()]);
        Some(args)
    }

    fn session_id(&self, seat_dir: &Path) -> Option<String> {
        current(seat_dir)?["sessionID"].as_str().map(str::to_string)
    }

    fn has_session(&self, seat_dir: &Path, session_id: &str) -> bool {
        !session_id.contains(['/', '.'])
            && seat_dir
                .join(self.spec().transcript.subdir)
                .join(format!("{session_id}.{}", self.spec().transcript.file_ext))
                .is_file()
    }

    /// No window, no reading: a figure divided by another harness's window is
    /// the number D-054 forbids.
    fn read_usage(
        &self,
        source: &crate::context_gauge::TranscriptSource,
    ) -> Option<crate::context_gauge::UsageReading> {
        let current = current(&source.config_dir)?;
        let used = u32::try_from(current["used"].as_u64()?).ok()?;
        let window = u32::try_from(current["window"].as_u64()?).ok()?;
        Some(crate::context_gauge::UsageReading { used_tokens: used, window_tokens: Some(window) })
    }

    /// Each session file's `session.step.ended` events: every step's own tokens,
    /// summed (D-151). The vendor's `cost` field is not read (D-165).
    fn read_spend(&self, dir: &Path) -> Result<SpendLedger, SpendGap> {
        let ext = self.spec().transcript.file_ext;
        let mut files = crate::runs::transcript_files_for(dir, ext);
        files.sort();
        if files.is_empty() {
            return Err(SpendGap::Unavailable("this seat wrote no session".into()));
        }
        let mut sessions = Vec::new();
        for file in files {
            let id = file.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
            let text = std::fs::read_to_string(&file)
                .map_err(|e| SpendGap::Unreadable(format!("{id}: {e}")))?;
            let mut tokens = Tokens::default();
            for line in text.lines().filter(|l| l.contains("session.step.ended")) {
                let Ok(event) = serde_json::from_str::<Value>(line) else { continue };
                if event["type"] != "session.step.ended" {
                    continue;
                }
                let t = &event["data"]["tokens"];
                let n = |v: &Value| v.as_u64().unwrap_or(0);
                tokens = tokens.plus(Tokens {
                    total: 0,
                    input: n(&t["input"]),
                    output: n(&t["output"]),
                    reasoning: n(&t["reasoning"]),
                    cache_read: n(&t["cache"]["read"]),
                    cache_write: n(&t["cache"]["write"]),
                });
            }
            sessions.push(SessionSpend { id, usd: None, note: None, tokens, compactions: 0 });
        }
        Ok(SpendLedger { unit: "tokens", priced: false, note: None, sessions })
    }

    fn tokens_since(&self, dir: &Path, since_ms: i64) -> Result<TokenCount, SpendGap> {
        let files = crate::runs::transcript_files_for(dir, self.spec().transcript.file_ext);
        if files.is_empty() {
            return Err(SpendGap::Unavailable("this seat wrote no session".into()));
        }
        let mut count = TokenCount::default();
        for file in files.iter().filter(|f| touched_since(f, since_ms)) {
            let text = std::fs::read_to_string(file)
                .map_err(|e| SpendGap::Unreadable(format!("{}: {e}", file.display())))?;
            for line in text.lines().filter(|l| l.contains("session.step.ended")) {
                let Ok(event) = serde_json::from_str::<Value>(line) else { continue };
                let at = event["created"].as_i64();
                if event["type"] != "session.step.ended" || at.is_none_or(|at| at < since_ms) {
                    continue;
                }
                let t = &event["data"]["tokens"];
                let n = |v: &Value| v.as_u64().unwrap_or(0);
                count += TokenCount {
                    input: n(&t["input"]) + n(&t["cache"]["write"]),
                    cached: n(&t["cache"]["read"]),
                    output: n(&t["output"]) + n(&t["reasoning"]),
                };
            }
        }
        Ok(count)
    }

    fn has_chat(&self) -> bool {
        true
    }

    /// The current session's event file, as fLeetor's plugin writes it (D-151).
    fn chat_file(&self, source: &crate::context_gauge::TranscriptSource) -> Option<PathBuf> {
        let session = self.session_id(&source.config_dir)?;
        let file = source
            .config_dir
            .join(self.spec().transcript.subdir)
            .join(format!("{session}.{}", self.spec().transcript.file_ext));
        file.is_file().then_some(file)
    }

    fn chat_items(&self, line: &str, id: &str, cwd: &str) -> Vec<crate::chat::ChatItem> {
        chat_items(line, id, cwd)
    }

    /// A provider refusal the session events record, until a later step makes
    /// progress (D-457). An event file last written before `spawned` is an earlier process's.
    fn read_attention(
        &self,
        source: &crate::context_gauge::TranscriptSource,
        spawned: std::time::SystemTime,
    ) -> Option<crate::attention::TranscriptTurn> {
        let path = self.chat_file(source)?;
        if std::fs::metadata(&path).and_then(|m| m.modified()).ok()? < spawned {
            return None;
        }
        refused_turn(&super::claude_code::read_tail(&path, ATTENTION_TAIL_BYTES)?)
    }

    /// Each `session.tool.called` event, named by its `session.tool.input.started`.
    fn read_actions(&self, dir: &Path) -> Option<Vec<Action>> {
        let mut files = crate::runs::transcript_files_for(dir, self.spec().transcript.file_ext);
        files.sort();
        if files.is_empty() {
            return None;
        }
        let mut found = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(&file).ok()?;
            let mut names = std::collections::HashMap::new();
            for line in text.lines().filter(|l| l.contains("session.tool.")) {
                let Ok(event) = serde_json::from_str::<Value>(line) else { continue };
                let data = &event["data"];
                let id = data["id"].as_str().unwrap_or_default();
                match event["type"].as_str() {
                    Some("session.tool.input.started") => {
                        names.insert(
                            id.to_string(),
                            data["name"].as_str().unwrap_or_default().to_string(),
                        );
                    }
                    Some("session.tool.called") => {
                        let (Some(at), Some(name)) = (event["created"].as_i64(), names.get(id))
                        else {
                            continue;
                        };
                        let cwd = event["location"]["directory"].as_str().unwrap_or_default();
                        found.push(Action::of(at, name, &data["input"], cwd));
                    }
                    _ => {}
                }
            }
        }
        found.sort_by_key(|a| a.at);
        Some(found)
    }
}

fn current(seat_dir: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(seat_dir.join(CURRENT_FILE)).ok()?).ok()
}

/// One probe command, shaped like a seat: the seat's config applied, the
/// scrubbed names removed.
fn probe_command(
    bin: &Path,
    args: &[&str],
    path: Option<&str>,
    home: Option<&Path>,
) -> std::process::Command {
    let mut cmd = std::process::Command::new(bin);
    cmd.args(args)
        .env(CONTENT_ENV, seat_config("probe", None).to_string())
        .current_dir(home.unwrap_or(Path::new("/")));
    if let Some(path) = path {
        cmd.env("PATH", path);
    }
    for name in OPENCODE_SPEC.credentials.scrubbed_env {
        cmd.env_remove(name);
    }
    cmd
}

fn stdout_of(out: std::process::Output) -> Option<String> {
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `debug agents` with the seat's config, read back for the `fleetor` agent (D-149).
fn resolved_posture(bin: &Path, facts: &MachineFacts<'_>) -> ResolvedPosture {
    probe_command(bin, &["debug", "agents", "--standalone"], Some(facts.path), facts.home)
        .output()
        .ok()
        .and_then(stdout_of)
        .map(|text| posture_of(&text))
        .unwrap_or_default()
}

/// The last rule matching an action wins, as opencode evaluates them.
fn posture_of(report: &str) -> ResolvedPosture {
    let Ok(Value::Array(agents)) = serde_json::from_str::<Value>(report) else {
        return ResolvedPosture::default();
    };
    let Some(rules) =
        agents.iter().find(|a| a["id"] == AGENT).and_then(|a| a["permissions"].as_array())
    else {
        return ResolvedPosture::default();
    };
    let shaped =
        rules.iter().all(|r| ["action", "resource", "effect"].iter().all(|k| r[*k].is_string()));
    let effect = |action: &str, resource: Option<&str>| {
        rules
            .iter()
            .rev()
            .find(|r| r["action"] == action && resource.is_none_or(|res| r["resource"] == res))
            .and_then(|r| r["effect"].as_str())
            .map(str::to_string)
    };
    ResolvedPosture {
        filesystem: effect("external_directory", None),
        network: None,
        approval: effect("*", Some("*")),
        schema: Some(if shaped { AGENTS_SCHEMA } else { "unrecognised" }.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seat_config_carries_the_agent_the_model_and_the_posture() {
        let config = seat_config("BRIEF", Some("p/m"));
        assert_eq!(config["default_agent"], AGENT);
        assert_eq!(config["agent"][AGENT]["prompt"], "BRIEF");
        assert_eq!(config["agent"][AGENT]["mode"], "primary");
        assert_eq!(config["model"], "p/m");
        assert_eq!(config["permission"]["*"], "allow");
        assert_eq!(config["permission"]["external_directory"], "deny");
        assert_eq!(config["permission"]["question"], "deny");
        assert!(seat_config("BRIEF", None).get("model").is_none());
    }

    #[test]
    fn the_posture_is_the_last_matching_rule_off_the_fleetor_agent() {
        let report = json!([
            { "id": "build", "permissions": [{ "action": "*", "resource": "*", "effect": "ask" }] },
            { "id": AGENT, "permissions": [
                { "action": "*", "resource": "*", "effect": "allow" },
                { "action": "read", "resource": "*.env", "effect": "ask" },
                { "action": "*", "resource": "*", "effect": "allow" },
                { "action": "external_directory", "resource": "*", "effect": "deny" },
            ]},
        ])
        .to_string();
        let posture = posture_of(&report);
        assert_eq!(posture.approval.as_deref(), Some("allow"));
        assert_eq!(posture.filesystem.as_deref(), Some("deny"));
        assert_eq!(posture.schema.as_deref(), Some(AGENTS_SCHEMA));
        assert_eq!(posture_of("not json"), ResolvedPosture::default());
        assert_eq!(posture_of("[]").schema, None);
    }

    #[test]
    fn the_operators_config_is_snapshotted_and_the_seats_keys_win() {
        let scratch = std::env::temp_dir()
            .join(format!("fleetor-opencode-seed-{}", fleetor_core::time::now_ms()));
        let home = scratch.join("home");
        let operator = home.join(OPERATOR_CONFIG);
        std::fs::create_dir_all(operator.parent().unwrap()).unwrap();
        let mine = r#"{"provider":{"local":{"name":"x"}},"default_agent":"build"}"#;
        std::fs::write(&operator, mine).unwrap();
        let (config, cwd) = (scratch.join("seat"), scratch.join("work"));
        std::fs::create_dir_all(&cwd).unwrap();

        opencode()
            .seed_config_dir(&Seed::new(&config, &cwd, Some(&home)).with_brief("BRIEF"))
            .expect("seed");
        let seeded: Value =
            serde_json::from_str(&std::fs::read_to_string(config.join("opencode.json")).unwrap())
                .unwrap();
        assert_eq!(seeded["provider"]["local"]["name"], "x");
        assert_eq!(seeded["default_agent"], AGENT);
        assert!(seeded["agent"][AGENT]["prompt"].as_str().unwrap().starts_with("{file:"));
        assert_eq!(std::fs::read_to_string(config.join(BRIEF_FILE)).unwrap(), "BRIEF");
        let sessions = std::fs::read_to_string(config.join(SESSIONS_PLUGIN_FILE)).unwrap();
        assert!(sessions.contains(&json!(config.join("sessions")).to_string()));
        assert_eq!(std::fs::read_to_string(&operator).unwrap(), mine);
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn every_seat_denies_the_question_dialog_over_the_operators_allow() {
        let scratch = std::env::temp_dir()
            .join(format!("fleetor-opencode-question-{}", fleetor_core::time::now_ms()));
        let home = scratch.join("home");
        let operator = home.join(OPERATOR_CONFIG);
        std::fs::create_dir_all(operator.parent().unwrap()).unwrap();
        std::fs::write(&operator, r#"{"permission":{"question":"allow"}}"#).unwrap();
        let (config, cwd) = (scratch.join("seat"), scratch.join("work"));
        std::fs::create_dir_all(&cwd).unwrap();

        opencode()
            .seed_config_dir(&Seed::new(&config, &cwd, Some(&home)).with_brief("BRIEF"))
            .expect("seed");
        let seeded: Value =
            serde_json::from_str(&std::fs::read_to_string(config.join("opencode.json")).unwrap())
                .unwrap();
        assert_eq!(seeded["permission"]["question"], "deny");
        for seat in [Seat::new("BRIEF"), Seat::new("BRIEF").for_the_operator()] {
            let env = opencode().pane_env(&seat);
            let content: Value = serde_json::from_str(&env[0].1).unwrap();
            assert_eq!(content["permission"]["question"], "deny");
        }
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn the_presence_check_finds_the_session_current_names_and_no_other() {
        let seat = std::env::temp_dir()
            .join(format!("fleetor-opencode-session-{}", fleetor_core::time::now_ms()));
        std::fs::create_dir_all(seat.join("sessions")).unwrap();
        let oc = opencode();
        assert_eq!(oc.session_id(&seat), None, "no current session before a step");
        std::fs::write(seat.join(CURRENT_FILE), r#"{"sessionID":"ses_abc123"}"#).unwrap();
        std::fs::write(seat.join("sessions/ses_abc123.jsonl"), "{}\n").unwrap();
        let id = oc.session_id(&seat).expect("current.json names the session");
        assert!(oc.has_session(&seat, &id));
        assert!(!oc.has_session(&seat, "ses_abc"), "a prefix is not the session");
        assert!(!oc.has_session(&seat, "../sessions/ses_abc123"), "an id is not a path");
        assert!(!oc.has_session(&seat.join("nowhere"), &id));
        let _ = std::fs::remove_dir_all(&seat);
    }

    #[test]
    fn the_gauge_reads_current_and_refuses_a_reading_with_no_window() {
        let seat = std::env::temp_dir()
            .join(format!("fleetor-opencode-gauge-{}", fleetor_core::time::now_ms()));
        std::fs::create_dir_all(&seat).unwrap();
        let source = crate::context_gauge::TranscriptSource {
            harness: opencode(),
            config_dir: seat.clone(),
            cwd: seat.clone(),
            window_tokens: Some(200_000),
        };
        assert_eq!(opencode().read_usage(&source), None);
        std::fs::write(seat.join(CURRENT_FILE), r#"{"sessionID":"s","used":1250}"#).unwrap();
        assert_eq!(opencode().read_usage(&source), None, "no window, no reading");
        std::fs::write(seat.join(CURRENT_FILE), r#"{"sessionID":"s","used":1250,"window":64000}"#)
            .unwrap();
        assert_eq!(
            opencode().read_usage(&source),
            Some(crate::context_gauge::UsageReading {
                used_tokens: 1250,
                window_tokens: Some(64_000)
            }),
        );
        let _ = std::fs::remove_dir_all(&seat);
    }

    #[test]
    fn a_reopen_is_the_fresh_argv_plus_the_session() {
        let seat = Seat::new("BRIEF").with_model("p/m");
        assert_eq!(
            opencode().resume_args(&seat, "ses_x").unwrap(),
            vec!["--standalone", "--session", "ses_x"],
        );
    }

    #[test]
    fn a_seat_gets_no_prompt_and_no_auto_flag_in_argv() {
        let args = opencode().command_args(&Seat::new("BRIEF").with_model("p/m"));
        assert_eq!(args, vec!["--standalone"]);
    }

    // --- spend (WP-34, D-165) ---

    fn step(at: i64, input: u64, output: u64, reasoning: u64, read: u64) -> String {
        serde_json::json!({
            "created": at, "type": "session.step.ended",
            "data": { "cost": 0, "tokens": { "input": input, "output": output,
                "reasoning": reasoning, "cache": { "read": read, "write": 0 } } },
        })
        .to_string()
    }

    /// Steps are summed per session, other events are ignored, and the timeline is
    /// only walked when asked.
    #[test]
    fn opencode_spend_sums_each_sessions_steps_and_ignores_other_events() {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-opencode-spend-{}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let lines = [
            r#"{"type":"session.created"}"#.to_string(),
            step(1_000, 13_266, 22, 19, 0),
            step(2_000, 76, 1, 737, 13_248),
        ];
        std::fs::write(dir.join("ses_a.jsonl"), lines.join("\n")).unwrap();

        let totals = OPENCODE.read_spend(&dir).unwrap();
        let t = totals.sessions[0].tokens;
        assert_eq!((t.input, t.output, t.reasoning, t.cache_read), (13_342, 23, 756, 13_248));
        assert!(!totals.priced);
    }

    #[test]
    fn tokens_since_skips_earlier_steps_and_counts_reasoning_as_output() {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-opencode-since-{}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let lines = [step(1_000, 900, 900, 900, 900), step(2_000, 76, 1, 737, 13_248)];
        std::fs::write(dir.join("ses_a.jsonl"), lines.join("\n")).unwrap();
        let count = OPENCODE.tokens_since(&dir, 2_000).unwrap();
        assert_eq!(count, TokenCount { input: 76, cached: 13_248, output: 738 });
    }

    #[test]
    fn opencode_spend_for_a_seat_with_no_session_is_unavailable() {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-opencode-spend-none-{}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(matches!(OPENCODE.read_spend(&dir), Err(SpendGap::Unavailable(_))));
    }

    #[test]
    fn a_session_yields_each_called_tool_named_by_its_input_event() {
        let seat = std::env::temp_dir()
            .join(format!("fleetor-opencode-actions-{}", fleetor_core::time::now_ms()));
        std::fs::create_dir_all(seat.join("sessions")).unwrap();
        std::fs::write(
            seat.join("sessions/ses_a.jsonl"),
            include_str!("../../tests/fixtures/actions/opencode.jsonl"),
        )
        .unwrap();
        let got = opencode().read_actions(&seat).expect("a readable session");
        let shown: Vec<_> = got.iter().map(|a| (a.tool.as_str(), a.what.as_str())).collect();
        assert_eq!(
            shown,
            [
                ("ran", "fleet task update 10 --status in-progress"),
                (
                    "ran",
                    "printf 'hi' > hello.txt && cat hello.txt && echo \"---\" && wc -c hello.txt"
                ),
                ("ran", "git branch --show-current"),
            ]
        );
        assert_eq!(got[0].at, 1_793_919_216_892);
        assert_eq!(opencode().read_actions(&seat.join("nowhere")), None);
        let _ = std::fs::remove_dir_all(&seat);
    }

    #[test]
    fn file_tools_read_their_path_relative_to_the_seat() {
        use crate::placement::harness::Action;
        let at = |name, input| Action::of(1, name, &input, "/work/w1");
        let got = at("read", json!({ "filePath": "/work/w1/src/a.rs" }));
        assert_eq!((got.tool.as_str(), got.what.as_str()), ("read", "src/a.rs"));
        let got = at("edit", json!({ "filePath": "/elsewhere/b.rs" }));
        assert_eq!((got.tool.as_str(), got.what.as_str()), ("edited", "/elsewhere/b.rs"));
        let got = at("webfetch", json!({ "url": "x" }));
        assert_eq!((got.tool.as_str(), got.what.as_str()), ("webfetch", ""));
    }
}

// --- chat (D-383, docs/notes/chat-view-notes.md) ---------------------------------

/// The plugin's prefix for a carry-forward after compaction (`command.rs`).
const COMPACTED: &str = "Your context was just compacted.";

/// How much of a session's event file an attention poll reads.
const ATTENTION_TAIL_BYTES: u64 = 128 * 1024;

/// The newest event that says how the turn stands (D-457). A failed step or
/// execution is the verdict; a scheduled retry is one until something later
/// moves; a step or tool that moves after it clears it.
fn refused_turn(tail: &str) -> Option<crate::attention::TranscriptTurn> {
    for line in tail.lines().rev() {
        let Ok(event) = serde_json::from_str::<Value>(line) else { continue };
        let data = &event["data"];
        match event["type"].as_str().unwrap_or_default() {
            "session.execution.failed" | "session.step.failed" => {
                return Some(crate::attention::TranscriptTurn::Failed(refusal(
                    &data["error"],
                    None,
                )));
            }
            "session.retry.scheduled" => {
                return Some(crate::attention::TranscriptTurn::Failed(refusal(
                    &data["error"],
                    data["attempt"].as_u64(),
                )));
            }
            "session.step.started"
            | "session.step.streamed"
            | "session.step.ended"
            | "session.text.started"
            | "session.text.ended"
            | "session.reasoning.started"
            | "session.tool.called"
            | "session.tool.success"
            | "session.tool.failed"
            | "session.execution.interrupted" => return None,
            _ => {}
        }
    }
    None
}

/// A provider error as attention words. `provider.quota`, `provider.rate-limit`
/// and HTTP 429 are a seat's limit; anything else is an error.
fn refusal(error: &Value, retry: Option<u64>) -> crate::attention::TranscriptVerdict {
    let kind = error["type"].as_str().unwrap_or("provider.error");
    let status = error["status"].as_u64();
    let rate_limited = status == Some(429)
        || kind.starts_with("provider.quota")
        || kind.starts_with("provider.rate-limit");
    let said = refusal_text(error["message"].as_str().unwrap_or(kind));
    let text = match retry {
        Some(n) => format!("{said} Retrying, attempt {n}."),
        None => said,
    };
    crate::attention::TranscriptVerdict { rate_limited, error: kind.to_string(), text }
}

/// The provider's message without its links: they carry account ids (D-457).
fn refusal_text(message: &str) -> String {
    let message = message.split(" Details:").next().unwrap_or(message);
    message
        .split_whitespace()
        .filter(|w| !w.starts_with("http://") && !w.starts_with("https://"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn chat_items(line: &str, id: &str, cwd: &str) -> Vec<crate::chat::ChatItem> {
    use crate::chat::{clip, Body, ChatItem};
    if !line.contains(r#""type":"session."#) {
        return Vec::new();
    }
    let Ok(event) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    let data = &event["data"];
    let str_of = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let call = str_of(&data["id"]);
    match event["type"].as_str().unwrap_or_default() {
        // `/compact` (measured on opencode 2.2.5): an empty `compaction` inbox item, then
        // `session.compaction.started` and `.ended` or `.failed`. `/new` opens a new session file.
        "session.inbox.enqueued" => {
            let text = data["item"]["payload"]["text"].as_str().unwrap_or_default();
            if data["item"]["type"].as_str() == Some("compaction") || text.starts_with(COMPACTED) {
                return Vec::new();
            }
            crate::chat::split_frames(text, id)
        }
        "session.compaction.ended" => {
            vec![ChatItem::new(id, Body::Divider { text: "Context compacted".into() })]
        }
        "session.compaction.failed" => {
            let message = data["error"]["message"].as_str().unwrap_or("unknown error");
            let first = message.lines().next().unwrap_or_default();
            vec![ChatItem::new(id, Body::Error { text: format!("Compaction failed: {first}") })]
        }
        "session.text.ended" => {
            let text = data["text"].as_str().unwrap_or_default().trim();
            if text.is_empty() {
                return Vec::new();
            }
            let key = format!("{}.{}", str_of(&data["assistantMessageID"]), data["ordinal"]);
            vec![ChatItem::new(key, Body::Assistant { text: text.to_string() })]
        }
        "session.tool.input.started" if !call.is_empty() => {
            let name = data["name"].as_str().unwrap_or_default();
            let tool = Action::of(0, name, &Value::Null, cwd).tool;
            vec![ChatItem::new(call, Body::Tool { name: tool, what: String::new() })]
        }
        "session.tool.called" if !call.is_empty() => {
            vec![ChatItem::new(
                call,
                Body::ToolWhat { what: crate::chat::what_of(&data["input"], cwd) },
            )]
        }
        "session.tool.success" if !call.is_empty() => {
            let output = data["content"]
                .as_array()
                .map(|parts| {
                    parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n")
                })
                .unwrap_or_default();
            vec![ChatItem::new(call, Body::ToolDone { failed: false, output: clip(&output) })]
        }
        "session.tool.failed" if !call.is_empty() => {
            let output = data["error"]["message"].as_str().unwrap_or("the tool failed");
            vec![ChatItem::new(call, Body::ToolDone { failed: true, output: clip(output) })]
        }
        "session.step.failed" => {
            let error = &data["error"];
            let text = error["message"]
                .as_str()
                .or_else(|| error["type"].as_str())
                .unwrap_or("the step failed");
            vec![ChatItem::new(id, Body::Error { text: refusal_text(text) })]
        }
        "session.execution.interrupted" => {
            vec![ChatItem::new(id, Body::Divider { text: "Interrupted".into() })]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod chat_tests {
    use super::chat_items;
    use crate::chat::Body;

    fn one(line: &str) -> Vec<(String, Body)> {
        chat_items(line, "9", "/w").into_iter().map(|i| (i.id, i.body)).collect()
    }

    #[test]
    fn events_become_chat_items() {
        assert_eq!(
            one(
                r#"{"type":"session.inbox.enqueued","data":{"item":{"type":"user","payload":{"text":"[fleet · orch] take #5"}}}}"#
            ),
            vec![(
                "9:f0".into(),
                Body::Fleet { from: "orch".into(), to_all: false, text: "take #5".into() }
            )]
        );
        assert_eq!(
            one(
                r#"{"type":"session.text.ended","data":{"assistantMessageID":"m1","ordinal":0,"text":" Done. "}}"#
            ),
            vec![("m1.0".into(), Body::Assistant { text: "Done.".into() })]
        );
        assert_eq!(
            one(r#"{"type":"session.tool.input.started","data":{"id":"t1","name":"shell"}}"#),
            vec![("t1".into(), Body::Tool { name: "ran".into(), what: String::new() })]
        );
        assert_eq!(
            one(
                r#"{"type":"session.tool.called","data":{"id":"t1","input":{"command":"cargo test\nmore"}}}"#
            ),
            vec![("t1".into(), Body::ToolWhat { what: "cargo test".into() })]
        );
        assert_eq!(
            one(
                r#"{"type":"session.tool.success","data":{"id":"t1","content":[{"type":"text","text":"ok"}]}}"#
            ),
            vec![("t1".into(), Body::ToolDone { failed: false, output: "ok".into() })]
        );
        assert_eq!(
            one(
                r#"{"type":"session.step.failed","data":{"error":{"type":"provider.go-limit","message":"limit reached"}}}"#
            ),
            vec![("9".into(), Body::Error { text: "limit reached".into() })]
        );
        assert_eq!(
            one(
                r#"{"type":"session.inbox.enqueued","data":{"item":{"payload":{"text":"Your context was just compacted. Carry forward: x"}}}}"#
            ),
            vec![]
        );
        assert_eq!(
            one(
                r#"{"type":"session.inbox.enqueued","data":{"inboxID":"i","sessionID":"s","item":{"type":"compaction","payload":{},"delivery":"steer"}}}"#
            ),
            vec![]
        );
        assert_eq!(
            one(
                r#"{"type":"session.compaction.ended","data":{"reason":"manual","inputID":"m","sessionID":"s"}}"#
            ),
            vec![("9".into(), Body::Divider { text: "Context compacted".into() })]
        );
        assert_eq!(
            one(
                r#"{"type":"session.compaction.failed","data":{"reason":"manual","inputID":"m","sessionID":"s","error":{"type":"provider.quota","message":"Free usage limit reached.\nDetails"}}}"#
            ),
            vec![(
                "9".into(),
                Body::Error { text: "Compaction failed: Free usage limit reached.".into() }
            )]
        );
    }

    #[test]
    fn noise_is_skipped() {
        for line in [
            r#"{"type":"session.reasoning.ended","data":{"text":"thinking"}}"#,
            r#"{"type":"session.instructions.updated","data":{"delta":"x"}}"#,
            r#"{"type":"session.text.ended","data":{"text":"   "}}"#,
            "not json",
        ] {
            assert!(one(line).is_empty(), "{line}");
        }
    }
}

#[cfg(test)]
mod chat_smoke {
    /// `CHAT_SMOKE=<session.jsonl> cargo test --lib opencode::chat_smoke -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn counts_a_real_session() {
        let Ok(path) = std::env::var("CHAT_SMOKE") else { return };
        let page = crate::chat::read_page(std::path::Path::new(&path), None, |l, id| {
            super::chat_items(l, id, "")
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

#[cfg(test)]
mod refusal_tests {
    use super::{refusal_text, refused_turn};
    use crate::attention::{TranscriptTurn, TranscriptVerdict};

    // Shapes as opencode 1.x writes them (S7's trials 84868f and 4f3cb2); the text is synthetic.
    const STARTED: &str = r#"{"type":"session.step.started","data":{"sessionID":"s"}}"#;
    const QUOTA: &str = r#"{"type":"session.step.failed","data":{"error":{"type":"provider.quota","message":"Free usage limit reached. Switch models to keep going. Details: https://example.invalid/workspace/org_123/billing","status":429}}}"#;
    const EXEC_QUOTA: &str = r#"{"type":"session.execution.failed","data":{"error":{"type":"provider.quota","message":"Free usage limit reached.","status":429}}}"#;
    const RETRY: &str = r#"{"type":"session.retry.scheduled","data":{"attempt":2,"error":{"type":"provider.rate-limit","message":"The inference service is overloaded. Please try again later.","status":429}}}"#;
    const BROKEN: &str = r#"{"type":"session.step.failed","data":{"error":{"type":"provider.auth","message":"Invalid API key","status":401}}}"#;

    fn tail(lines: &[&str]) -> String {
        lines.join("\n")
    }

    #[test]
    fn a_quota_refusal_is_the_seats_limit_and_its_link_is_dropped() {
        let Some(TranscriptTurn::Failed(TranscriptVerdict { rate_limited, error, text })) =
            refused_turn(&tail(&[STARTED, QUOTA, EXEC_QUOTA]))
        else {
            panic!("a refused execution reads as working")
        };
        assert!(rate_limited);
        assert_eq!(error, "provider.quota");
        assert_eq!(text, "Free usage limit reached.");
        let Some(TranscriptTurn::Failed(step)) = refused_turn(&tail(&[STARTED, QUOTA])) else {
            panic!()
        };
        assert_eq!(step.text, "Free usage limit reached. Switch models to keep going.");
        assert!(!step.text.contains("org_123"), "an account id reached the attention text");
    }

    #[test]
    fn an_overloaded_provider_reads_as_a_limit_until_the_retry_moves() {
        let Some(TranscriptTurn::Failed(v)) = refused_turn(&tail(&[STARTED, RETRY])) else {
            panic!("a pending retry reads as working")
        };
        assert!(v.rate_limited);
        assert_eq!(
            v.text,
            "The inference service is overloaded. Please try again later. Retrying, attempt 2."
        );
        assert_eq!(
            refused_turn(&tail(&[RETRY, STARTED])),
            None,
            "progress after the retry clears it"
        );
    }

    #[test]
    fn another_provider_error_is_an_error_and_a_quiet_file_says_nothing() {
        let Some(TranscriptTurn::Failed(v)) = refused_turn(BROKEN) else { panic!() };
        assert!(!v.rate_limited);
        assert_eq!(v.error, "provider.auth");
        assert_eq!(
            refused_turn(&tail(&[r#"{"type":"session.created","data":{}}"#, STARTED])),
            None
        );
        assert_eq!(refused_turn(""), None);
    }

    #[test]
    fn links_are_cut_wherever_they_sit() {
        assert_eq!(
            refusal_text("Limit hit, see https://x.invalid/o/1 for more"),
            "Limit hit, see for more"
        );
        assert_eq!(refusal_text("plain"), "plain");
    }
}
