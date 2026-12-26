//! The **pane registry** — N live `claude` terminals, one pty each (D-030, Phase 3).
//!
//! This was a single-session bridge for the orchestrator. It is now the thing the
//! whole product stands on: five terminals, each with its own pty, its own pair of
//! event channels, and its own writer lock.
//!
//! Five decisions here are load-bearing, and each of them is a silent failure if
//! reversed:
//!
//!  - **Per-pane event channels** (`pty://output/orch`, `pty://output/2`). Not one
//!    channel with an id in the payload: `AppHandle::emit` wakes *every* listener
//!    on a name, so a shared channel means five JS callbacks fire for every chunk
//!    from every pane and four of them discard it. Per-id names make that
//!    impossible rather than merely unlikely — pane 2 cannot receive pane 1's
//!    bytes if it never listens on that name (L6, chokepoint #2).
//!  - **Coalescing in the reader** (~16 ms / 64 KB). `read()` returns as soon as
//!    *any* bytes are available, so a TUI's 200-byte spinner frame makes a
//!    complete trip across the IPC bridge. The per-event cost barely shrinks with
//!    payload size, which is what makes merging 50 × 200 B into 1 × 10 KB an
//!    order-of-magnitude win (L6, chokepoint #1).
//!  - **One write, one lock** ([`PaneRegistry::write_paste`]). Tauri dispatches
//!    sync commands on a thread pool, so a keystroke racing a delivery could
//!    otherwise land between a message's body and its `\r` — submitting it early
//!    or corrupting it. The writer mutex is per-pane and held across the whole
//!    injection, including the 30 ms gap.
//!  - **How to type is the pane's harness's answer, not this module's** (WP-25
//!    #21, checkpoints 9 and 10). Each pane records the `HarnessSpec` it was
//!    placed with, and the framing, the submit byte, the submit gap and a slash
//!    command's spelling are all read from it. This is a *widening* and nothing
//!    more: the spec says which bytes go out, never whether or when — no queue,
//!    no guard, no retry, no ceiling joined the message path, and checkpoint 9
//!    has no startup-wait field for one to arrive as (C26).
//!  - **A pane that cannot receive is not in the map delivery reads** (#42, C26).
//!    Codex opens on an animated splash that ends on a keypress and throws away
//!    everything written to it until then, so a pane of it is woken — and watched
//!    until it stops painting — *before* it is announced. The wake is on the
//!    bring-up path and nowhere else: `writable` did not learn a new question,
//!    because a readiness check between `fleet send` and a live pty is the Tier
//!    1.4 violation this whole arrangement exists to avoid. Which harnesses need
//!    it is [`BringUp`]'s answer, and it carries no number for anyone to tune —
//!    `wake` asks the pane whether it has stopped painting rather than waiting
//!    out a guess about how long it takes.
//!  - **`kill_all` signals the process group.** `openpty` gives each child its own
//!    session, so killing the pid alone can leave the real work orphaned. A leaked
//!    Opus after window close is a money bug.
//!
//! The registry itself knows nothing about Tauri: it emits through an [`Emit`]
//! callback, so `src-tauri/tests/panes.rs` drives five real ptys without a window.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD, Engine};
use fleetor_core::pane::{PaneEntry, PaneId, PaneState};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use tauri::{Manager, State};

use crate::placement::harness::{BringUp, CommandChannel, TypingProfile};
use crate::placement::HarnessSpec;

/// Merge pty reads for this long before emitting, so a repainting TUI doesn't
/// cross the IPC bridge once per spinner frame.
const COALESCE_WINDOW: Duration = Duration::from_millis(16);
/// …or until this much is buffered, whichever comes first.
const COALESCE_MAX: usize = 64 * 1024;
/// One pty read.
const READ_CHUNK: usize = 8192;

// Bracketed paste framing, the submit byte and the submit gap were `pub(crate)`
// constants here until the contract batch (WP-25 #23). They are checkpoint 9 —
// one harness's answer, not this driver's — so they live on
// [`TypingProfile`](crate::placement::harness::TypingProfile) and
// [`PaneRegistry::write_paste`] reads them off the pane's own spec (C35). The
// submit gap is still D-034's only delay between `fleet send` and a pty; the
// invariant is asserted on `TypingProfile::submit_gap_ms` now, and
// `harness_literals.rs` is the tripwire that stops it creeping back in here.

/// How long a pane gets to honor SIGTERM before it is killed outright.
const TERM_GRACE: Duration = Duration::from_millis(200);
const TERM_POLL: Duration = Duration::from_millis(20);

// --- waking a pane that opens on a splash (#42, C26) ---------------------------
//
// **These three are the bring-up path's, and none of them is a startup wait.**
// A startup wait is a number you believe instead of looking; what is below is a
// loop that looks. How long a pane takes to come up is decided by the pane —
// `wake` returns as soon as it settles and not before, and a pane that settles
// in 200 ms is announced in 200 ms.

/// The keypress a splash ends on.
///
/// On an empty composer this submits nothing, which is the whole reason it is
/// safe to press more than once — and it is pressed more than once, because
/// nothing tells us when the pane started reading. Measured on `codex-cli
/// 0.153.4`: a `\r` written before the pane reads is **discarded**, so this
/// cannot be written once at spawn and left to the pty's ordering to deliver.
const WAKE_KEY: &[u8] = b"\r";

/// After a press, how long its own repaint is allowed to land before the sample
/// below starts. Without it the loop measures the echo of its own keypress and
/// never converges — that is a real failure, met and fixed on the way here.
const PRESS_SETTLE: Duration = Duration::from_millis(600);

/// The window a pane has to stay silent in to count as settled.
///
/// **Measured rather than picked:** a codex pane on its splash paints every 72 ms
/// on average and its largest gap over 279 consecutive frames was **152 ms**, so
/// this sits at roughly 2.5× the widest gap an animating pane has shown. Once
/// settled the same pane painted 75 bytes in 12 s. It is a threshold on the
/// pane's own silence, not a duration anyone waits out: the loop below exits on
/// the first quiet sample.
const QUIET_SAMPLE: Duration = Duration::from_millis(400);

/// How many consecutive noisy [`QUIET_SAMPLE`]s a pane gets before the wake
/// presses (D-098). A pane drawing its first screen is noisy for one or two; the
/// splash that needs the press animates indefinitely.
const PRESS_AFTER: u32 = 3;

/// The first-run **trust gate**'s own words (#47; C34, C51).
///
/// **The wake may not press through this, and until #47 it did.** Measured under
/// both binaries (C47) against `codex-cli 0.153.4`, re-runnable as `python3
/// examples/codex-spike/trust_probe.py`: a pane whose trust seeding did not cover
/// its cwd paints this in about three seconds, the wake's *second* `\r` answers it
/// — `1. Yes, continue` is pre-selected — and the vendor then **persists**
/// `trust_level = "trusted"` for that directory into the pane's own `config.toml`.
/// So the failure was not merely a dismissed dialog: it was FLEETOR granting trust
/// on the operator's behalf, writing it to disk, and announcing a pane that looked
/// perfectly healthy. That is a loud failure (a parked pane) converted into a
/// silent one that also grants trust — strictly worse than the bug it hid.
///
/// **Why the literal lives here and not on [`HarnessSpec`].** [`WAKE_KEY`] is the
/// same kind of fact and is already here: both are what the *bring-up path* knows
/// about the pane it is waking, and neither is one of the fourteen checkpoints —
/// `project_identity` answers where trust is *written*, never what the dialog for
/// its absence says. `harness_literals.rs` pins vendor strings the spec owns, and
/// this is not one, so nothing is being routed around. Cost, stated: a second
/// [`BringUp::AfterWaking`] harness with a differently-worded gate would need this
/// to become a spec field, and today there is exactly one.
///
/// Matched against the pane's paint with whitespace and escapes removed, because
/// codex repaints character by character with cursor moves between — the same
/// reading `codex_trust_gate.rs` and `trust_probe.py` take, and the reason a raw
/// substring search finds nothing.
///
/// Two wordings: `codex-cli` 0.153.4's, and 0.167.0's `Trust this folder?` (measured
/// 2026-12-23, WP-29). The old one never appears on 0.167.0.
const TRUST_GATE: &[&str] = &["Do you trust the contents of this directory", "Trust this folder?"];

/// codex 0.167.0's hook review screen, drawn for a hook with no trust record
/// (D-452). A waking pane cannot answer it, so bring-up refuses rather than hang.
const HOOKS_GATE: &[&str] = &["Hooks need review"];

/// codex 0.167.0's model switch screen, drawn when the configured model is being
/// retired (D-473). Choosing is the operator's: the bring-up refuses rather than hang.
const MODEL_GATE: &[&str] = &["Use existing model"];

/// One pane's writer, shared by every path that types into it. Named because
/// three signatures here hand it around and the shape is noise at each of them.
type PaneWriter = Arc<Mutex<Box<dyn Write + Send>>>;

/// What [`wake`] needs from a pane, taken while the registry locks are held and
/// used after they are released.
///
/// Four `Arc` clones rather than a borrow of the entry, because the entry stays
/// in the `waking` map the whole time — so `kill` can still reach the process,
/// and so a bring-up cannot outlive a pane the operator stopped.
struct Waking {
    writer: PaneWriter,
    painted: Arc<AtomicU64>,
    state: Arc<AtomicU8>,
    /// Set by the pump the moment [`TRUST_GATE`] reaches the pty (#47). Read by
    /// [`wake`] before every press, so the answer is *stop*, not *press on*.
    gate: Arc<AtomicBool>,
    /// Set once [`HOOKS_GATE`] reaches the pty (D-452).
    hooks: Arc<AtomicBool>,
    /// Set once [`MODEL_GATE`] reaches the pty (D-473).
    model: Arc<AtomicBool>,
    /// Set by the pump once the pane has emitted [`BringUp::AfterWaking`]'s
    /// `ready` sequence (#108). [`wake`] announces nothing until it is.
    ready: Arc<AtomicBool>,
    /// What a refusal has to be able to name. Taken off the [`CommandBuilder`]
    /// before it is consumed, because after `spawn_command` the cwd and the
    /// configuration directory are only knowable from the child.
    context: BringUpContext,
}

/// Where a refused bring-up points the operator (#47).
///
/// Read only on the failure path — nothing here is consulted by a pane that comes
/// up cleanly, and nothing here is on the message path at all.
struct BringUpContext {
    /// The pane's cwd, as it was handed to the pty.
    cwd: Option<std::path::PathBuf>,
    /// The harness's configuration directory, from the environment the pane was
    /// given. `CODEX_HOME` for codex.
    config_dir: Option<std::path::PathBuf>,
    /// The name of the variable above, so the sentence can spell the fix.
    config_env_var: &'static str,
    /// Checkpoint 14's file inside it — `config.toml`.
    trust_file: &'static str,
}

/// Watches a pane's paint for [`TRUST_GATE`] and raises a flag (#47).
///
/// **A rolling window rather than a buffer, and that is deliberate.** The obvious
/// shape is to keep everything the pane painted and search it, which is what the
/// tests do — but a splash paints ~196 KB in two seconds, so a registry doing it
/// would hold that per pane for the life of the process. This keeps exactly as
/// many characters as the needle is long, carries its escape-stripping state
/// across reads, and therefore gives the same answer a search over the whole
/// transcript would: a match here is a match there.
///
/// The stripping rule is [`Painted::screen`]'s in the tests — escapes out,
/// whitespace and control characters out — because codex repaints character by
/// character with cursor moves between and no word survives with its spacing
/// intact. It diverges in one harmless place: an OSC terminated by `ESC \` eats
/// the backslash here and keeps it there, which can only ever make this *more*
/// willing to match, never less.
///
/// Only [`BringUp::AfterWaking`] panes get one. For every other pane the pump
/// carries a `None` and pays one branch per batch.
struct GateScanner {
    needles: Vec<Vec<char>>,
    window: std::collections::VecDeque<char>,
    escape: Escape,
    seen: Arc<AtomicBool>,
}

/// The terminal's foreground and background as the `rgb:` strings a colour query
/// is answered with. `None` until the interface has said what its theme is.
type TermColors = Arc<Mutex<Option<(String, String)>>>;

/// Answers a pane that asks its terminal for its default colours (D-097).
///
/// **Answered here, at the pty, because the asker does not wait.** Measured on
/// `codex-cli 0.155.1`: it sends `OSC 10 ; ?` and `OSC 11 ; ?` 0.22 s after it
/// starts and gives up between 80 and 100 ms later, drawing no composer
/// background at all if nothing came back. The terminal in the webview is a
/// round trip through the event bus and a command away, and its answer was
/// refused besides — the pane is still waking. So xterm is told not to answer
/// (`TerminalPane.tsx`) and this is the one responder.
struct ColorQueries {
    colors: TermColors,
    writer: PaneWriter,
    /// The last few bytes of the previous frame, so a query split across two
    /// reads is still one query.
    tail: Vec<u8>,
}

impl ColorQueries {
    const FG: &'static [u8] = b"\x1b]10;?";
    const BG: &'static [u8] = b"\x1b]11;?";

    fn answering(colors: TermColors, writer: PaneWriter) -> Self {
        Self { colors, writer, tail: Vec::new() }
    }

    fn feed(&mut self, batch: &[u8]) {
        let held = self.tail.len();
        self.tail.extend_from_slice(batch);
        let mut reply = Vec::new();
        if let Ok(Some((fg, bg))) = self.colors.lock().map(|c| c.clone()) {
            for (at, seen) in self.tail.windows(Self::FG.len()).enumerate() {
                // Only a query that ends in this frame; the tail's own were answered.
                if at + Self::FG.len() <= held {
                    continue;
                }
                let (code, colour) = match seen {
                    s if s == Self::FG => (10, &fg),
                    s if s == Self::BG => (11, &bg),
                    _ => continue,
                };
                reply.extend_from_slice(format!("\x1b]{code};{colour}\x1b\\").as_bytes());
            }
        }
        let keep = self.tail.len().saturating_sub(Self::FG.len() - 1);
        self.tail.drain(..keep);
        if reply.is_empty() {
            return;
        }
        if let Ok(mut writer) = self.writer.lock() {
            let _ = writer.write_all(&reply).and_then(|()| writer.flush());
        }
    }
}

/// Where the scanner is inside a terminal escape sequence, kept across reads
/// because a sequence can be split between two of them.
enum Escape {
    /// Ordinary text.
    No,
    /// `ESC` seen; the next character says which kind.
    Opened,
    /// `ESC [` — parameter bytes, then one final ASCII letter.
    Csi,
    /// `ESC ]` — runs to `BEL` or to the `ESC` of a string terminator.
    Osc,
}

impl GateScanner {
    fn watching(literals: &[&str], seen: Arc<AtomicBool>) -> Self {
        let needles: Vec<Vec<char>> =
            literals.iter().map(|l| l.chars().filter(|c| !c.is_whitespace()).collect()).collect();
        let longest = needles.iter().map(Vec::len).max().unwrap_or(0);
        Self {
            window: std::collections::VecDeque::with_capacity(longest),
            needles,
            escape: Escape::No,
            seen,
        }
    }

    /// One coalesced frame. Lossy on purpose: a multi-byte character split across
    /// two reads becomes a replacement character, which the ASCII needle simply
    /// does not match.
    fn feed(&mut self, batch: &[u8]) {
        if self.seen.load(Ordering::Relaxed) {
            return;
        }
        for c in String::from_utf8_lossy(batch).chars() {
            match self.escape {
                Escape::No => {
                    if c == '\u{1b}' {
                        self.escape = Escape::Opened;
                    } else if !c.is_whitespace() && !c.is_control() {
                        self.push(c);
                    }
                }
                Escape::Opened => {
                    self.escape = match c {
                        '[' => Escape::Csi,
                        ']' => Escape::Osc,
                        // A two-character sequence: this *was* the second half.
                        _ => Escape::No,
                    }
                }
                Escape::Csi => {
                    if c.is_ascii_alphabetic() {
                        self.escape = Escape::No;
                    }
                }
                Escape::Osc => {
                    if c == '\u{7}' {
                        self.escape = Escape::No;
                    } else if c == '\u{1b}' {
                        self.escape = Escape::Opened;
                    }
                }
            }
        }
    }

    fn push(&mut self, c: char) {
        let longest = self.needles.iter().map(Vec::len).max().unwrap_or(0);
        if self.window.len() == longest {
            self.window.pop_front();
        }
        self.window.push_back(c);
        let ends_with = |needle: &Vec<char>| {
            self.window.len() >= needle.len()
                && self.window.iter().skip(self.window.len() - needle.len()).eq(needle.iter())
        };
        if self.needles.iter().any(ends_with) {
            self.seen.store(true, Ordering::Relaxed);
        }
    }
}

/// Watches a pane's raw paint for a byte sequence and raises a flag (#108).
///
/// Raw rather than [`GateScanner`]'s stripped text, because what it looks for is an
/// escape sequence the pane emits about itself. Holds one needle's length of
/// history so a sequence split between two reads is still one sequence.
struct ReadyScanner {
    needle: &'static [u8],
    tail: Vec<u8>,
    seen: Arc<AtomicBool>,
}

impl ReadyScanner {
    fn watching(needle: &'static [u8], seen: Arc<AtomicBool>) -> Self {
        Self { needle, tail: Vec::new(), seen }
    }

    fn feed(&mut self, batch: &[u8]) {
        if self.seen.load(Ordering::Relaxed) {
            return;
        }
        self.tail.extend_from_slice(batch);
        if self.tail.windows(self.needle.len()).any(|w| w == self.needle) {
            self.seen.store(true, Ordering::Relaxed);
        }
        let keep = self.tail.len().saturating_sub(self.needle.len() - 1);
        self.tail.drain(..keep);
    }
}

/// How the registry talks to the outside world: `(channel, base64 payload)`.
/// A callback rather than an `AppHandle` so the registry is testable headless.
pub type Emit = Arc<dyn Fn(&str, String) + Send + Sync>;

/// One live terminal.
struct Pane {
    master: Box<dyn MasterPty + Send>,
    /// Which harness this pane runs, recorded from the same [`Placed`] the
    /// command came off (WP-25 #21, checkpoints 9 and 10).
    ///
    /// **Carried on the pane rather than resolved into a value**, the shape C31
    /// chose for the gauge and for the same reason: the typing profile and the
    /// command spellings are two checkpoints, and a pane that answered them from
    /// two places could answer them differently. Recorded at spawn so it cannot
    /// disagree with the process that is actually running — a respawn replaces
    /// the entry, so a pane relaunched under another harness types that
    /// harness's bytes.
    ///
    /// [`Placed`]: crate::placement::Placed
    harness: &'static HarnessSpec,
    /// Shared with every writer — keystrokes *and* deliveries — so an injection
    /// and a keypress can never interleave.
    writer: PaneWriter,
    child: Box<dyn Child + Send + Sync>,
    /// Written by the reader thread, read by the roster. A [`PaneState`] as an
    /// atomic, because the reader learns of an exit and the roster asks about it.
    state: Arc<AtomicU8>,
    /// Bytes this pane has painted, ever. Written by the coalescer, read only by
    /// [`wake`] — which asks whether it has *stopped* growing.
    ///
    /// A counter rather than a timestamp because that is the question being
    /// asked: two reads a fixed window apart, equal, is a pane that painted
    /// nothing in that window. A pane that has painted nothing *at all* is a
    /// process that is not yet a terminal, and the zero tells that apart from
    /// silence.
    painted: Arc<AtomicU64>,
    /// Wall-clock ms of the last frame this pane painted, 0 for never (WP-35).
    last_paint: Arc<AtomicU64>,
    /// What the pane shows now, fed by the pump, for the open dialog (D-485).
    screen: crate::dialogs::Screen,
}

const SPAWNING: u8 = 0;
const LIVE: u8 = 1;
const DEAD: u8 = 2;

fn decode_state(raw: u8) -> PaneState {
    match raw {
        LIVE => PaneState::Live,
        DEAD => PaneState::Dead,
        _ => PaneState::Spawning,
    }
}

/// Managed Tauri state: every pane the shell is running.
pub struct PaneRegistry {
    panes: Mutex<HashMap<PaneId, Pane>>,
    /// Panes that have a pty and cannot yet receive (#42).
    ///
    /// **A second map rather than a flag on the first, and that is the whole
    /// point.** A pane is addressable because it is in `panes`; every path that
    /// can reach a pty — [`Self::write`], [`Self::write_paste`],
    /// [`Self::write_command`], and `writable` underneath all three — looks a
    /// name up there and is untouched by this. Holding an unready pane *out* of
    /// that map is not a gate on the message path, because there is nothing new
    /// on the message path to gate with: a `fleet send` into this window is
    /// refused for want of a pane, exactly as it is for a pane nobody has
    /// spawned, and comes back `accepted: false` carrying "… is not running" —
    /// which is the sentence the sending model reads on stderr (Tier 1.5).
    ///
    /// The alternative — one map plus a readiness check in `writable` — is the
    /// same behaviour and a Tier 1.4 violation, because the check would sit
    /// between `fleet send` and a live pty and could only grow.
    ///
    /// Killing and pid-recording read both maps; the roster and delivery read
    /// only `panes`. Locks are always taken `panes` first.
    waking: Mutex<HashMap<PaneId, Pane>>,
    emit: Emit,
    /// Where live pane pids are durably recorded, for `orphans::sweep` to find
    /// on the next launch. Explicit rather than resolved internally, so a test
    /// can point it at a scratch file instead of the operator's real
    /// `~/.fleetor` — the same reason `orphans::write_registry` takes a path.
    registry_path: std::path::PathBuf,
    /// The operator's terminal colours, which every pane's pump answers a colour
    /// query from (D-097). One cell: the theme is the app's, not a pane's.
    colors: TermColors,
}

impl PaneRegistry {
    pub fn new(emit: Emit, registry_path: std::path::PathBuf) -> Self {
        Self {
            panes: Mutex::new(HashMap::new()),
            waking: Mutex::new(HashMap::new()),
            emit,
            registry_path,
            colors: TermColors::default(),
        }
    }

    /// Record the terminal's foreground and background, as `#rrggbb`.
    pub fn set_colors(&self, fg: &str, bg: &str) -> Result<(), String> {
        let reply = |hex: &str| {
            let h = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
            u32::from_str_radix(h, 16).ok()?;
            // 16 bits a channel, the form a terminal reports in.
            Some(format!("rgb:{0}{0}/{1}{1}/{2}{2}", &h[0..2], &h[2..4], &h[4..6]))
        };
        let (Some(fg), Some(bg)) = (reply(fg), reply(bg)) else {
            return Err(format!("not a pair of #rrggbb colours: {fg}, {bg}"));
        };
        *self.colors.lock().map_err(|e| e.to_string())? = Some((fg, bg));
        Ok(())
    }

    /// Spawn `cmd` under a fresh pty as `pane`.
    ///
    /// Idempotent for a pane that is still running (React StrictMode double-mounts
    /// every terminal), and a **respawn** for one that has died — which is what
    /// makes per-tab restart a two-line command rather than a special case.
    ///
    /// `harness` is the spec `place` returned beside `cmd` — the same placement,
    /// so what the pane runs and how the registry types into it cannot come from
    /// two different answers.
    ///
    /// **A pane whose harness answers [`BringUp::AfterWaking`] is woken before it
    /// is announced** (#42, C26). It gets its pty, its pump and its channels
    /// immediately — the operator watches it come up like any other pane — but it
    /// does not enter the map delivery reads until it has stopped painting, and
    /// this call does not return until then. Roughly 2 s for a codex pane; the
    /// pane decides, not a constant. Nothing is queued or retried on its behalf:
    /// a message aimed at it in that window is refused for want of a pane and
    /// answered `accepted: false`, which is a thing the sender can act on —
    /// unlike the green `accepted` a swallowed message gets today.
    ///
    /// [`BringUp::AtOnce`] is every pane FLEETOR has ever run, and takes the same
    /// path it always did.
    pub fn spawn(
        &self,
        pane: PaneId,
        cmd: CommandBuilder,
        harness: &'static HarnessSpec,
        rows: u16,
        cols: u16,
    ) -> Result<(), String> {
        let Some(waking) = self.open(pane, cmd, harness, rows, cols)? else {
            return Ok(());
        };
        wake(pane, &waking)?;
        self.announce(pane)
    }

    /// Whether `pane` already has a live process, announced or still waking.
    pub fn is_up(&self, pane: PaneId) -> Result<bool, String> {
        let panes = self.lock()?;
        let waking = self.waking()?;
        Ok(waking.contains_key(&pane)
            || panes
                .get(&pane)
                .is_some_and(|p| decode_state(p.state.load(Ordering::Relaxed)).accepts_input()))
    }

    /// Give `pane` a pty, and either announce it or hand back what waking it
    /// needs. `None` means there is nothing left to do — the pane was already
    /// running, or its harness is ready the moment it has a pty.
    ///
    /// Split from [`Self::spawn`] so the registry locks are provably released
    /// before anything sleeps: [`wake`] runs for seconds, and a bring-up holding
    /// the map would stall delivery to the other four panes, which is the one
    /// thing this whole design exists to avoid.
    fn open(
        &self,
        pane: PaneId,
        cmd: CommandBuilder,
        harness: &'static HarnessSpec,
        rows: u16,
        cols: u16,
    ) -> Result<Option<Waking>, String> {
        let mut panes = self.lock()?;
        let mut waking = self.waking()?;
        // Already coming up. React StrictMode double-mounts every terminal, and a
        // second process for one pane is worse than a slow first one.
        if waking.contains_key(&pane) {
            return Ok(None);
        }
        if let Some(existing) = panes.get(&pane) {
            if decode_state(existing.state.load(Ordering::Relaxed)).accepts_input() {
                return Ok(None);
            }
            panes.remove(&pane); // dead: drop it and start a new one
        }

        let pair = native_pty_system()
            .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| format!("openpty for {pane}: {e}"))?;

        // Taken *before* `spawn_command` consumes the builder — after it, the only
        // thing that knows this pane's cwd is the child (#47).
        let context = BringUpContext {
            cwd: cmd.get_cwd().map(std::path::PathBuf::from),
            config_dir: cmd.get_env(harness.config_dir.env_var).map(std::path::PathBuf::from),
            config_env_var: harness.config_dir.env_var,
            trust_file: harness.project_identity.trust_file,
        };

        let child = pair.slave.spawn_command(cmd).map_err(|e| format!("spawn {pane}: {e}"))?;
        // The child holds the slave fd now; drop ours so EOF propagates on exit.
        drop(pair.slave);

        let reader =
            pair.master.try_clone_reader().map_err(|e| format!("clone reader for {pane}: {e}"))?;
        let writer =
            pair.master.take_writer().map_err(|e| format!("take writer for {pane}: {e}"))?;

        let state = Arc::new(AtomicU8::new(SPAWNING));
        let painted = Arc::new(AtomicU64::new(0));
        let last_paint = Arc::new(AtomicU64::new(0));
        let screen = crate::dialogs::screen(rows, cols);
        let writer: PaneWriter = Arc::new(Mutex::new(writer));
        // Only a pane that is going to be woken is watched for the gate: the
        // question "is this pane parked on a dialog my keypress would answer" is
        // asked by the wake and by nothing else (#47).
        let gate = Arc::new(AtomicBool::new(false));
        let hooks = Arc::new(AtomicBool::new(false));
        let model = Arc::new(AtomicBool::new(false));
        let ready = Arc::new(AtomicBool::new(false));
        let (watch, ready_scan) = match harness.bring_up {
            BringUp::AfterWaking { ready: signal } => (
                vec![
                    GateScanner::watching(TRUST_GATE, gate.clone()),
                    GateScanner::watching(HOOKS_GATE, hooks.clone()),
                    GateScanner::watching(MODEL_GATE, model.clone()),
                ],
                Some(ReadyScanner::watching(signal, ready.clone())),
            ),
            BringUp::AtOnce => (Vec::new(), None),
        };
        // The channel names are computed once, here, and moved into the pump —
        // the reader thread must not `format!` per read.
        spawn_pump(
            reader,
            self.emit.clone(),
            out_channel(pane),
            exit_channel(pane),
            state.clone(),
            painted.clone(),
            last_paint.clone(),
            screen.clone(),
            watch,
            ready_scan,
            ColorQueries::answering(self.colors.clone(), writer.clone()),
        );

        let entry = Pane {
            master: pair.master,
            harness,
            writer,
            child,
            state,
            painted,
            last_paint,
            screen,
        };

        match harness.bring_up {
            BringUp::AtOnce => {
                panes.insert(pane, entry);
                record_live_pids(&panes, &waking, &self.registry_path);
                Ok(None)
            }
            BringUp::AfterWaking { .. } => {
                let handle = Waking {
                    writer: entry.writer.clone(),
                    painted: entry.painted.clone(),
                    state: entry.state.clone(),
                    gate,
                    hooks,
                    model,
                    ready,
                    context,
                };
                waking.insert(pane, entry);
                // Recorded now rather than at announcement: a pane being woken is
                // a real process, and a crash before it settles must still leave
                // `orphans::sweep` something to reap.
                record_live_pids(&panes, &waking, &self.registry_path);
                Ok(Some(handle))
            }
        }
    }

    /// Move a woken pane into the map delivery reads. **This is the moment a pane
    /// becomes addressable**, and nothing before it can be sent to.
    ///
    /// A pane that is no longer in `waking` was killed while it was coming up.
    /// It is not announced: putting it back would resurrect a pane the operator
    /// stopped, and `kill` already terminated the process.
    fn announce(&self, pane: PaneId) -> Result<(), String> {
        let mut panes = self.lock()?;
        let mut waking = self.waking()?;
        if let Some(entry) = waking.remove(&pane) {
            panes.insert(pane, entry);
            record_live_pids(&panes, &waking, &self.registry_path);
        }
        Ok(())
    }

    /// Relay operator keystrokes. Takes the same per-pane writer lock a delivery
    /// does, which is what stops the two from interleaving.
    pub fn write(&self, pane: PaneId, data: &[u8]) -> Result<(), String> {
        let (writer, _) = self.writable(pane)?;
        let mut guard = writer.lock().map_err(|e| e.to_string())?;
        guard.write_all(data).map_err(|e| format!("write to {pane}: {e}"))?;
        guard.flush().map_err(|e| format!("flush {pane}: {e}"))
    }

    /// Type one framed message into `pane` as a bracketed paste, then submit it.
    ///
    /// The whole injection happens under a single hold of that pane's writer lock,
    /// so nothing — not a keystroke, not another delivery — can land between the
    /// body and its `\r`. Blocking, by design: [`crate::deliver`] runs it off the
    /// command loop so one slow pane cannot stall the other four.
    /// The framing, the submit byte and the gap are **this pane's harness's**
    /// answers to checkpoint 9, read off the spec recorded at spawn rather than
    /// off a constant here (WP-25 #21). Nothing else about the write changed: the
    /// profile says what bytes to send, never whether or when to send them.
    pub fn write_paste(&self, pane: PaneId, text: &str) -> Result<(), String> {
        self.refuse_on_dialog(pane)?;
        let (writer, harness) = self.writable(pane)?;
        self.type_framed(pane, &writer, &harness.typing, text)
    }

    /// Type one slash command into `pane`, spelled the way **this pane's harness**
    /// spells it (checkpoint 10).
    ///
    /// A sibling of [`Self::write_paste`] rather than a flag on it, because the
    /// two differ in exactly one thing: a command's word is looked up in the
    /// harness's table first. The lookup happens under the same map entry that
    /// yields the writer, so a spelling and a writer can never come from
    /// different harnesses, and the command path takes the same single lock it
    /// always did.
    ///
    /// **A command the table does not name is typed as it arrived, never
    /// refused.** It was allowlisted at accept time (`fleetor_core::command`), and
    /// after acceptance nothing may delay, drop or alter it (D-034/D-045); a
    /// second refusal here would be exactly the post-accept gate Tier 1.4 bans.
    /// The missing row is a conformance failure, caught by checkpoint 10 before a
    /// harness can be registered.
    pub fn write_command(&self, pane: PaneId, command: &str) -> Result<(), String> {
        self.refuse_on_dialog(pane)?;
        let (writer, harness) = self.writable(pane)?;
        let spelled = spell(&harness.commands, command);
        self.type_framed(pane, &writer, &harness.typing, &spelled)
    }

    /// The one write both of the above make.
    ///
    /// The whole injection happens under a single hold of that pane's writer lock,
    /// so nothing — not a keystroke, not another delivery — can land between the
    /// body and its submit byte.
    fn type_framed(
        &self,
        pane: PaneId,
        writer: &PaneWriter,
        typing: &TypingProfile,
        text: &str,
    ) -> Result<(), String> {
        let (start, end): (&[u8], &[u8]) = if typing.bracketed_paste {
            (typing.paste_start, typing.paste_end)
        } else {
            (&[], &[])
        };

        let mut body = Vec::with_capacity(text.len() + start.len() + end.len());
        body.extend_from_slice(start);
        body.extend_from_slice(text.as_bytes());
        body.extend_from_slice(end);

        let mut guard = writer.lock().map_err(|e| e.to_string())?;
        guard.write_all(&body).map_err(|e| format!("write to {pane}: {e}"))?;
        guard.flush().map_err(|e| format!("flush {pane}: {e}"))?;
        std::thread::sleep(Duration::from_millis(typing.submit_gap_ms));
        guard.write_all(typing.submit_bytes).map_err(|e| format!("submit to {pane}: {e}"))?;
        guard.flush().map_err(|e| format!("flush {pane}: {e}"))
    }

    pub fn resize(&self, pane: PaneId, rows: u16, cols: u16) -> Result<(), String> {
        let panes = self.lock()?;
        let entry = panes.get(&pane).ok_or_else(|| format!("{pane} is not running"))?;
        crate::dialogs::resize(&entry.screen, rows, cols);
        entry
            .master
            .resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| format!("resize {pane}: {e}"))
    }

    /// Stop one pane. Its tab stays; a later [`PaneRegistry::spawn`] restarts it.
    ///
    /// The exit event is left to the pump, which fires it when the pty EOFs —
    /// both dropping the master and killing the child guarantee that. Emitting
    /// one here too would give the tab two deaths for one process.
    /// A pane still being woken is killable too — it is a real process, and the
    /// operator watching it animate is exactly who would want to stop it. Its
    /// bring-up notices the entry is gone and announces nothing.
    pub fn kill(&self, pane: PaneId) -> Result<(), String> {
        let mut panes = self.lock()?;
        let mut waking = self.waking()?;
        let mut entry = panes
            .remove(&pane)
            .or_else(|| waking.remove(&pane))
            .ok_or_else(|| format!("{pane} is not running"))?;
        terminate(&mut entry);
        record_live_pids(&panes, &waking, &self.registry_path);
        Ok(())
    }

    /// Whether this session has brought any pane up at all.
    ///
    /// **Existence, not liveness.** `writable` asks whether a pane accepts input,
    /// which is the wrong question here. A pane that has exited still had its
    /// `CLAUDE_CONFIG_DIR`, its worktree and its brief seeded against whatever
    /// the target was when it spawned, and [`Self::spawn`] respawns it in place
    /// — so an exited pane is every bit as committed to the old target as a live
    /// one. The map is emptied only by
    /// [`Self::kill`] and [`Self::kill_all`], which is exactly the point at
    /// which nothing is holding the old target any more.
    ///
    /// A poisoned registry answers `true`: the one caller is a guard that must
    /// fail closed, and "I cannot tell" is not "there are none."
    /// A pane still being woken counts: its config dir, its worktree and its
    /// brief were all seeded against the target as it was when it spawned, which
    /// is the whole of what this guard is asking about.
    pub fn any_pane(&self) -> bool {
        let live = self.panes.lock().map(|panes| !panes.is_empty()).unwrap_or(true);
        live || self.waking.lock().map(|waking| !waking.is_empty()).unwrap_or(true)
    }

    /// The pid of every pane process, announced or still waking.
    pub fn pane_pids(&self) -> Vec<(PaneId, i32)> {
        let (Ok(panes), Ok(waking)) = (self.panes.lock(), self.waking.lock()) else {
            return Vec::new();
        };
        panes
            .iter()
            .chain(waking.iter())
            .filter_map(|(pane, p)| Some((*pane, p.child.process_id()? as i32)))
            .collect()
    }

    /// Reap every pane. Called on window close — best-effort and deliberately
    /// silent, because there is nowhere left to report to.
    pub fn kill_all(&self) {
        let Ok(mut panes) = self.panes.lock() else { return };
        let mut going: Vec<Pane> = panes.drain().map(|(_, pane)| pane).collect();
        // Panes still coming up are reaped here too. A window closed during a
        // bring-up would otherwise leave the one thing this module's `kill_all`
        // exists to prevent: a live agent process with nobody watching it.
        if let Ok(mut waking) = self.waking.lock() {
            going.extend(waking.drain().map(|(_, pane)| pane));
        }
        terminate_all(&mut going);
        crate::orphans::write_registry(&self.registry_path, &[]);
    }

    /// Every **fleet** pane the shell is running, orch first. The hub's single
    /// source of truth for fleet membership — a pane that was never spawned must
    /// not appear here, or `fleet broadcast` fans out to somewhere that cannot
    /// receive. This one answer feeds both places the fleet gets enumerated — the
    /// `fleet roster` listing and a `fleet broadcast`'s target list (`Hub::roster`
    /// and `Hub::broadcast`, both through `app_roster`).
    pub fn roster(&self) -> Vec<PaneEntry> {
        let Ok(panes) = self.panes.lock() else { return Vec::new() };
        let mut entries: Vec<PaneEntry> = panes
            .iter()
            .map(|(pane, p)| PaneEntry::new(*pane, decode_state(p.state.load(Ordering::Relaxed))))
            .collect();
        entries.sort_by_key(|e| e.pane);
        entries
    }

    /// What each pane's process and output look like right now, for
    /// [`crate::attention`]. Atomics only, like [`Self::roster`].
    pub fn observed(&self) -> Vec<(PaneId, crate::attention::Observed)> {
        let Ok(panes) = self.panes.lock() else { return Vec::new() };
        panes
            .iter()
            .map(|(pane, p)| {
                let painted = p.last_paint.load(Ordering::Relaxed);
                let observed = crate::attention::Observed {
                    last_paint_ms: (painted > 0).then_some(painted),
                    exited: decode_state(p.state.load(Ordering::Relaxed)) == PaneState::Dead,
                    dialog: crate::dialogs::open(&p.screen, p.harness.name),
                };
                (*pane, observed)
            })
            .collect()
    }

    /// The writer for a pane that can take input, or the sentence explaining why
    /// not — which becomes the `detail` the sending model reads on stderr.
    ///
    /// **The predicate is [`PaneState::accepts_input`], never `is_live()`.**
    /// Nothing tells us when `claude` reaches its prompt; `Spawning` is a guess
    /// about a running process. Refusing on it means a healthy pane silently drops
    /// every message until the guess catches up — which is L1's shape exactly. A
    /// write to a still-booting pty is buffered by the kernel and read when the
    /// TUI starts reading; that is the failure we can live with.
    /// The harness comes back beside the writer, from the same entry, so a write
    /// is framed by the spec of the process it is actually going to.
    fn writable(&self, pane: PaneId) -> Result<(PaneWriter, &'static HarnessSpec), String> {
        let panes = self.lock()?;
        let entry = panes.get(&pane).ok_or_else(|| format!("{pane} is not running"))?;
        let state = decode_state(entry.state.load(Ordering::Relaxed));
        if !state.accepts_input() {
            return Err(format!("{pane} has exited"));
        }
        Ok((entry.writer.clone(), entry.harness))
    }

    /// The dialog `pane` shows right now, if any (D-485).
    pub fn dialog(&self, pane: PaneId) -> Option<&'static str> {
        let panes = self.panes.lock().ok()?;
        let entry = panes.get(&pane)?;
        crate::dialogs::open(&entry.screen, entry.harness.name)
    }

    /// A message or command typed into an open dialog could answer it, so it is
    /// refused, loudly, and the sender resends once the operator has answered
    /// (D-485, amending Tier 1.4 for this case). Keystrokes are never refused:
    /// they are how the operator answers.
    fn refuse_on_dialog(&self, pane: PaneId) -> Result<(), String> {
        match self.dialog(pane) {
            Some(name) => Err(format!(
                "{pane} has a dialog open ({name}); the operator answers it in {pane}'s terminal, then send again"
            )),
            None => Ok(()),
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<PaneId, Pane>>, String> {
        self.panes.lock().map_err(|e| format!("pane registry poisoned: {e}"))
    }

    /// Always taken *after* [`Self::lock`], never before — the only two places
    /// that hold both are `open`/`announce` and `kill`/`kill_all`.
    fn waking(&self) -> Result<std::sync::MutexGuard<'_, HashMap<PaneId, Pane>>, String> {
        self.waking.lock().map_err(|e| format!("pane registry poisoned: {e}"))
    }
}

/// One harness's spelling of an allowlisted slash command, arguments intact
/// (checkpoint 10).
///
/// Matched on the command **word**, the same way `fleetor_core::command`
/// allowlists it, so `/compact keep the parser` is one command and its argument
/// survives the translation. A word with no row comes back untouched — see
/// [`PaneRegistry::write_command`] for why that is a pass-through and not a
/// refusal.
fn spell(channel: &CommandChannel, command: &str) -> String {
    let word = command.split_whitespace().next().unwrap_or("");
    let Some((_, spelling)) = channel.spellings.iter().find(|(canonical, _)| *canonical == word)
    else {
        return command.to_string();
    };
    format!("{spelling}{}", &command[word.len()..])
}

/// `pty://output/orch`, `pty://output/2`.
pub fn out_channel(pane: PaneId) -> String {
    format!("pty://output/{}", channel_key(pane))
}

/// `pty://exit/orch`, `pty://exit/2`.
pub fn exit_channel(pane: PaneId) -> String {
    format!("pty://exit/{}", channel_key(pane))
}

/// `pty://boot/orch`, `pty://boot/2`.
pub fn boot_channel(pane: PaneId) -> String {
    format!("pty://boot/{}", channel_key(pane))
}

/// **Exhaustive on the identity, never on `slot()`.** This used to be
/// `match pane.slot() { Some(n) => n, None => "orch" }`, which quietly gave
/// *every* slotless name orch's channel: a second slotless pane would have had
/// its bytes rendered in the orchestrator's terminal, and there is no failure
/// signal for listening on the wrong name (which is why the pair is pinned by a
/// test at all). A `match` on the variant makes the next one a compile error.
///
/// `ui/src/fleet/types.ts::paneKey` is the other half of each of these strings.
fn channel_key(pane: PaneId) -> String {
    match pane {
        PaneId::Orch => "orch".to_string(),
        PaneId::Worker(n) => n.to_string(),
        // No pty, so no channel — this name is refused before a spawn is
        // attempted (`fleet::spawn_pane`) and nothing ever listens here.
        PaneId::Operator => "operator".to_string(),
    }
}

/// Read the pty on one thread and coalesce on another.
///
/// Two threads, not one, and the reason is a correctness bug rather than taste: a
/// single thread can only check its window *after* the next blocking `read`
/// returns, so the tail of a burst would sit unflushed until the pane happened to
/// print again — the last line of a finished turn, invisible for as long as the
/// pane stays quiet. The coalescer's `recv_timeout` has no such blind spot.
#[allow(clippy::too_many_arguments)]
fn spawn_pump(
    mut reader: Box<dyn Read + Send>,
    emit: Emit,
    out_channel: String,
    exit_channel: String,
    state: Arc<AtomicU8>,
    painted: Arc<AtomicU64>,
    last_paint: Arc<AtomicU64>,
    screen: crate::dialogs::Screen,
    mut watch: Vec<GateScanner>,
    mut ready_scan: Option<ReadyScanner>,
    mut colors: ColorQueries,
) {
    let (tx, rx) = mpsc::channel::<Vec<u8>>();

    std::thread::spawn(move || {
        let mut buf = [0u8; READ_CHUNK];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
        // Dropping `tx` here is what tells the coalescer the pane is gone.
    });

    std::thread::spawn(move || {
        while let Ok(mut batch) = rx.recv() {
            let deadline = Instant::now() + COALESCE_WINDOW;
            let mut disconnected = false;
            while batch.len() < COALESCE_MAX {
                let remaining = deadline.saturating_duration_since(Instant::now());
                match rx.recv_timeout(remaining) {
                    Ok(more) => batch.extend_from_slice(&more),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            // The pane painted something, so it is past `claude`'s startup. The
            // closest honest signal we have that it is a terminal and not a
            // process; delivery does not depend on it (see `writable`).
            state.store(LIVE, Ordering::Relaxed);
            // How much it has painted, for `wake` to ask whether it has stopped
            // (#42). Counted here rather than in the reader thread because this
            // is where a *frame* is: the reader returns on any byte available, so
            // its own idea of "a paint" is an artifact of scheduling.
            painted.fetch_add(batch.len() as u64, Ordering::Relaxed);
            // …and whether what it painted is the trust gate (#47). Here for the
            // same reason the counter is: this is where a *frame* is, and the
            // scanner carries its escape state across frames so a dialog split
            // between two reads is still one dialog.
            for scanner in &mut watch {
                scanner.feed(&batch);
            }
            if let Some(scanner) = ready_scan.as_mut() {
                scanner.feed(&batch);
            }
            colors.feed(&batch);
            crate::dialogs::feed(&screen, &batch);
            emit(&out_channel, STANDARD.encode(&batch));
            last_paint.store(crate::attention::now_ms(), Ordering::Relaxed);
            if disconnected {
                break;
            }
        }
        state.store(DEAD, Ordering::Relaxed);
        emit(&exit_channel, String::new());
    });
}

/// Press the key a splash ends on until the pane stops painting (#42, C26).
///
/// **This detects readiness; it does not wait out a guess.** The question asked
/// is one the pane answers itself — *are you still painting?* — and the answer
/// comes off the same byte stream the terminal is rendering, counted by the
/// coalescer that was already counting it. A pane that settles quickly is
/// announced quickly. Measured against `codex-cli 0.153.4` with a freshly seeded
/// `CODEX_HOME`: **ready in about 2 s, after 2 presses.**
///
/// **Why it presses rather than only watching.** A fresh codex pane's splash does
/// not end on its own — #24 left one animating for 75 s — so watching alone
/// waits forever. `\r` on an empty composer submits nothing, which is what makes
/// pressing it repeatedly safe, and it is pressed repeatedly because a press
/// written before the pane starts reading is *discarded*: measured, and the
/// reason this could not be one blind write at spawn with the pty's own ordering
/// left to deliver it.
///
/// **The two halves of the ready test are both load-bearing.** `painted > 0`
/// separates a process that has not yet become a terminal from one that has
/// gone quiet — without it every pane is "settled" the instant it is spawned.
/// Equal counts across [`QUIET_SAMPLE`] is the silence itself.
///
/// **Quiet alone is not ready** (#108). A codex pane draws its first frame, with the
/// composer, about 0.3 s in and then sits quiet for most of a second while its
/// session starts; input written into that silence is discarded. So the settle also
/// requires the harness's `ready` sequence ([`BringUp::AfterWaking`]), and a pane
/// that is quiet without it is waited on, never pressed.
///
/// **A pane that never settles is never announced, and that is the honest
/// failure** (D-034). The alternative is a deadline, which would announce a pane
/// that is still swallowing and hand back the green `accepted` this whole ticket
/// exists to stop. The operator is not left guessing: the pty is pumping to the
/// terminal from the moment it exists, so an unsettled pane is one they are
/// watching animate, and [`PaneRegistry::kill`] reaches it.
///
/// Returns early if the pane dies on the way up; [`PaneRegistry::announce`] then
/// files the corpse, so a harness that cannot start looks like one that started
/// and exited rather than like a pane that never existed.
///
/// **A wake that sees [`TRUST_GATE`] stops and says so** (#47). Measured under both
/// binaries: pressing on answers the dialog — `1. Yes, continue` is pre-selected —
/// and the vendor writes the resulting trust to disk. So the gate is checked before
/// every press and while every sleep is running, and the answer is an `Err` naming
/// the directory. This is the same judgement #42 made for a pane that never
/// settles, applied to a pane that would settle *for the wrong reason*: an
/// unannounced pane with a loud error beats a healthy-looking one FLEETOR trusted a
/// directory to produce. Nothing is queued or retried; the pane is left running and
/// still painting, so the dialog the error describes is on screen underneath it,
/// and [`PaneRegistry::kill`] reaches it.
fn wake(pane: PaneId, waking: &Waking) -> Result<(), String> {
    // Quiet first; a press only for a pane that will not settle on its own (D-098).
    // codex 0.160 comes up quiet by itself, and an Enter into its ready composer
    // types a blank line there.
    let mut noisy = 0;
    loop {
        if let Some(refusal) = parked(pane, waking) {
            return Err(refusal);
        }
        if !decode_state(waking.state.load(Ordering::Relaxed)).accepts_input() {
            return Ok(());
        }
        let before = waking.painted.load(Ordering::Relaxed);
        if watch_for_the_gate(waking, QUIET_SAMPLE) {
            return Err(parked(pane, waking).unwrap_or_default());
        }
        let after = waking.painted.load(Ordering::Relaxed);
        if after == 0 {
            continue;
        }
        if after == before {
            if waking.ready.load(Ordering::Relaxed) {
                return Ok(());
            }
            // Quiet without the ready words is a pane still starting: wait, never press.
            continue;
        }
        noisy += 1;
        if noisy < PRESS_AFTER {
            continue;
        }
        {
            let mut guard = waking.writer.lock().map_err(|e| e.to_string())?;
            guard.write_all(WAKE_KEY).map_err(|e| format!("wake {pane}: {e}"))?;
            guard.flush().map_err(|e| format!("wake {pane}: {e}"))?;
        }
        if watch_for_the_gate(waking, PRESS_SETTLE) {
            return Err(parked(pane, waking).unwrap_or_default());
        }
    }
}

/// Sleep for `window`, but stop the moment the gate appears. `true` if it did.
///
/// The gate reaches the pty about three seconds in and the presses are a second
/// apart, so a plain `sleep` would leave a whole press between seeing the dialog
/// and refusing to answer it. This is a poll on a flag the pump already set, not a
/// new wait: the total time a clean bring-up spends here is unchanged.
fn watch_for_the_gate(waking: &Waking, window: Duration) -> bool {
    const POLL: Duration = Duration::from_millis(20);
    let deadline = Instant::now() + window;
    while Instant::now() < deadline {
        if on_a_dialog(waking) {
            return true;
        }
        std::thread::sleep(POLL.min(deadline.saturating_duration_since(Instant::now())));
    }
    on_a_dialog(waking)
}

fn on_a_dialog(waking: &Waking) -> bool {
    [&waking.gate, &waking.hooks, &waking.model].iter().any(|f| f.load(Ordering::Relaxed))
}

/// The refusal for whichever dialog the pane is parked on, if any.
fn parked(pane: PaneId, waking: &Waking) -> Option<String> {
    if waking.gate.load(Ordering::Relaxed) {
        return Some(gate_refusal(pane, &waking.context));
    }
    if waking.hooks.load(Ordering::Relaxed) {
        return Some(hooks_refusal(pane, &waking.context));
    }
    waking.model.load(Ordering::Relaxed).then(|| model_refusal(pane, &waking.context))
}

/// What the operator is told when a pane stops at codex's model switch screen
/// (D-473). The model comes from their own codex config, copied into the seat's.
fn model_refusal(pane: PaneId, context: &BringUpContext) -> String {
    let file = context.config_dir.as_ref().map(|dir| dir.join(context.trust_file));
    let model = file.as_deref().and_then(model_in).map_or_else(
        || "the model in your codex config".to_string(),
        |m| format!("`model = \"{m}\"`"),
    );
    let file = file.map_or_else(|| "the pane's config".to_string(), |f| f.display().to_string());
    format!(
        "{pane} stopped at codex's model switch screen and the bring-up refused to answer \
         it.\n\n  config: {file}\n\n\
         codex is retiring {model}, which this seat took from your own codex config. \
         FLEETOR did not pick a model for you. The pane is still running on that screen and \
         was not announced. Run `codex` in your own terminal, choose a model there, then \
         restart this seat."
    )
}

/// The top-level `model` a config file names, by line scan: failure path only.
fn model_in(file: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    text.lines().take_while(|line| !line.trim_start().starts_with('[')).find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "model").then(|| value.trim().trim_matches('"').to_string())
    })
}

/// What the operator is told when a pane stops at codex's `Hooks need review`
/// (D-452). FLEETOR's own hook never draws it: workers carry the bypass and the
/// orchestrator gets no hook, so the hook is one the operator's config brought in.
fn hooks_refusal(pane: PaneId, context: &BringUpContext) -> String {
    let file = context.config_dir.as_ref().map_or_else(
        || "the pane's config".to_string(),
        |dir| dir.join(context.trust_file).display().to_string(),
    );
    format!(
        "{pane} stopped at codex's `Hooks need review` screen and the bring-up refused to \
         answer it.\n\n  config: {file}\n\n\
         The hooks it lists came from your own codex config, copied into the file above. \
         codex files hook trust per config file, so trust you gave them at home does not \
         carry over. FLEETOR did not pick an answer for you. The pane is still running on \
         that screen and was not announced. Remove those hooks from your codex config, then \
         restart it."
    )
}

/// What the operator is told when a pane's trust seeding did not cover its own cwd
/// (#47; C34, C51).
///
/// It reaches them the way every other failed spawn does — `spawn` → `spawn_pane`
/// → `pty_spawn` → the rejected `invoke`, which `TerminalPane.tsx` writes into the
/// pane itself and marks dead. **It names the keys the seed actually wrote rather
/// than recomputing the two it should have**, which is the more useful half: the
/// computation is the thing under suspicion, so its output is evidence and a second
/// run of it would only agree with itself.
fn gate_refusal(pane: PaneId, context: &BringUpContext) -> String {
    let cwd = context.cwd.as_ref().map(|p| p.display().to_string());
    let canonical = context
        .cwd
        .as_ref()
        .and_then(|p| std::fs::canonicalize(p).ok())
        .map(|p| p.display().to_string());
    let directory = match (&cwd, &canonical) {
        (Some(given), Some(real)) if given != real => format!("{given} (resolves to {real})"),
        (Some(given), _) => given.clone(),
        (None, _) => "the pane's own working directory".to_string(),
    };

    let trust_file = context.config_dir.as_ref().map(|dir| dir.join(context.trust_file));
    let seeded = match &trust_file {
        Some(file) => {
            let keys = trust_keys_in(file);
            if keys.is_empty() {
                format!("{} carries no project trust keys at all", file.display())
            } else {
                format!("{} trusts only {}", file.display(), keys.join(", "))
            }
        }
        None => format!("this pane was given no {}", context.config_env_var),
    };

    format!(
        "{pane} put up its first-run trust dialog and the bring-up refused to answer it.\n\
         \n  directory: {directory}\n  seeding:   {seeded}\n\n\
         Checkpoint 14 seeds two keys — the canonicalized working directory and the main \
         repository it resolves to — so this dialog never appears (C34, C51). Neither \
         covers the directory above, so the seeding is what is wrong, not the pane. \
         FLEETOR did not press the key that would have dismissed it: `1. Yes, continue` is \
         pre-selected, so the wake would have trusted this directory on your behalf and the \
         vendor would have written that trust to disk (#47). The pane is still running and \
         still on the dialog, and it was **not** announced — nothing can be sent to it. \
         Restart it once the seeding is fixed."
    )
}

/// The `[projects."…"]` keys a trust file carries, in the order it spells them.
///
/// A line scan rather than a TOML parse: this runs only on the failure path, the
/// answer is going into a sentence a human reads, and a malformed file that parsed
/// to nothing would be exactly the case worth *seeing*.
fn trust_keys_in(file: &std::path::Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let key = line.trim().strip_prefix("[projects.")?.strip_suffix(']')?;
            (!key.is_empty()).then(|| key.to_string())
        })
        .collect()
}

/// Durably record which pids should still be running, so a launch after a
/// crash or Force Quit — which skips [`PaneRegistry::kill_all`] entirely — has
/// something to reap them from (`orphans::sweep`).
///
/// Only called from `spawn`/`kill`/`kill_all` — a pane that exits on its own
/// (the pump thread notices EOF, `spawn_pump`) does not trigger a rewrite, so
/// the registry can briefly lag one dead pid behind reality. Harmless: the
/// sweep's own liveness+identity check already treats "gone" as a no-op, so a
/// stale entry costs nothing on the next launch — it just isn't worth a write
/// on every pty EOF to keep it byte-exact between explicit mutations.
fn record_live_pids(
    panes: &HashMap<PaneId, Pane>,
    waking: &HashMap<PaneId, Pane>,
    registry_path: &std::path::Path,
) {
    let pids: Vec<u32> =
        panes.values().chain(waking.values()).filter_map(|p| p.child.process_id()).collect();
    crate::orphans::write_registry(registry_path, &pids);
}

/// SIGTERM the child's **process group**, then SIGKILL what is left.
///
/// `openpty` puts the child in its own session, so it is a process-group leader
/// and its own children (a `claude` runs plenty) share its pgid. Killing the pid
/// alone leaves them running with no terminal and nobody watching — which for an
/// Opus session is a bill that keeps growing after the window is closed.
fn terminate(pane: &mut Pane) {
    terminate_all(std::slice::from_mut(pane));
}

/// [`terminate`] for several panes at once: every group is signalled first and
/// they share one grace period, so a teardown waits once, not once per pane.
fn terminate_all(panes: &mut [Pane]) {
    for pane in panes.iter_mut() {
        pane.state.store(DEAD, Ordering::Relaxed);
        #[cfg(unix)]
        if let Some(pid) = pane.child.process_id() {
            unsafe { libc::killpg(pid as i32, libc::SIGTERM) };
        }
    }

    let mut left: Vec<&mut Pane> = panes.iter_mut().collect();
    let deadline = Instant::now() + TERM_GRACE;
    loop {
        left.retain_mut(|pane| !matches!(pane.child.try_wait(), Ok(Some(_))));
        if left.is_empty() || Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(TERM_POLL);
    }

    for pane in left {
        #[cfg(unix)]
        if let Some(pid) = pane.child.process_id() {
            unsafe { libc::killpg(pid as i32, libc::SIGKILL) };
        }
        let _ = pane.child.kill();
        let _ = pane.child.wait();
    }
}

// --- Tauri commands (thin wrappers) -------------------------------------------

/// Off the main thread, where a synchronous command would run: a woken pane holds
/// this call for seconds, and five of them in a row froze the window while each
/// waited its turn (D-096).
#[tauri::command]
pub async fn pty_spawn(
    app: tauri::AppHandle,
    pane: PaneId,
    rows: u16,
    cols: u16,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let registry = app.state::<Arc<PaneRegistry>>();
        let fleet = app.state::<crate::fleet::FleetState>();
        crate::fleet::spawn_pane(&fleet, &registry, pane, rows, cols)
    })
    .await
    .map_err(|e| format!("spawn {pane}: {e}"))?
}

/// Tell the registry what the terminal's theme is, so panes can be answered.
#[tauri::command]
pub fn pty_colors(
    state: State<'_, Arc<PaneRegistry>>,
    fg: String,
    bg: String,
) -> Result<(), String> {
    state.set_colors(&fg, &bg)
}

#[tauri::command]
pub fn pty_write(
    state: State<'_, Arc<PaneRegistry>>,
    pane: PaneId,
    data: String,
) -> Result<(), String> {
    state.write(pane, data.as_bytes())
}

#[tauri::command]
pub fn pty_resize(
    state: State<'_, Arc<PaneRegistry>>,
    pane: PaneId,
    rows: u16,
    cols: u16,
) -> Result<(), String> {
    state.resize(pane, rows, cols)
}

#[tauri::command]
pub fn pty_kill(state: State<'_, Arc<PaneRegistry>>, pane: PaneId) -> Result<(), String> {
    state.kill(pane)
}

/// Best-effort teardown on window close.
pub fn kill_all(state: &Arc<PaneRegistry>) {
    state.kill_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The channel names the UI listens on. Pinned because a rename that only
    /// lands on one side produces a pane that renders nothing and reports no
    /// error — there is no failure signal for listening on the wrong name.
    #[test]
    fn each_pane_owns_a_distinct_pair_of_channel_names() {
        assert_eq!(out_channel(PaneId::Orch), "pty://output/orch");
        assert_eq!(out_channel(PaneId::Worker(2)), "pty://output/2");
        assert_eq!(exit_channel(PaneId::Orch), "pty://exit/orch");
        assert_eq!(exit_channel(PaneId::Worker(4)), "pty://exit/4");

        let all: Vec<String> =
            PaneId::roster(&(1..=fleetor_core::pane::SEAT_CEILING).collect::<Vec<_>>())
                .into_iter()
                .chain([PaneId::Operator])
                .flat_map(|p| [out_channel(p), exit_channel(p)])
                .collect();
        let unique: std::collections::HashSet<&String> = all.iter().collect();
        assert_eq!(all.len(), unique.len(), "two panes share a channel: {all:?}");
    }

    /// **Checkpoint 10's translation, against a table that is not Claude Code's**
    /// (WP-25 #21). Driven with a fabricated channel on purpose: Claude Code's
    /// spellings are the identity, so a test using them would pass against a
    /// `spell` that returned its argument, which is the shape of assertion the
    /// conformance suite refuses. What has to hold is that the *word* is
    /// translated, the arguments survive untouched, and a word with no row is
    /// passed through rather than refused — a post-accept refusal is the thing
    /// D-045 and Tier 1.4 both ban.
    #[test]
    fn a_commands_word_is_respelled_and_its_arguments_are_not() {
        let channel =
            CommandChannel { spellings: &[("/clear", "/reset"), ("/compact", "/squash")] };
        assert_eq!(spell(&channel, "/clear"), "/reset");
        assert_eq!(spell(&channel, "/compact keep the parser"), "/squash keep the parser");
        assert_eq!(
            spell(&channel, "/compact  two  spaces"),
            "/squash  two  spaces",
            "the tail is copied, never re-joined",
        );
        assert_eq!(
            spell(&channel, "/model opus"),
            "/model opus",
            "a word with no row is typed as it arrived — refusing here would be a second gate \
             after accept time",
        );
        assert_eq!(spell(&channel, ""), "");
    }

    /// **The gate detector, against the way the vendor actually paints** (#47).
    ///
    /// Codex draws the dialog one character at a time with a cursor move between
    /// each, inside a box, across however many pty reads scheduling produces —
    /// which is why a raw substring search over a read finds nothing and why the
    /// scanner has to carry its escape state across frames. This feeds the literal
    /// the hard way: every character in its own batch, each preceded by a cursor
    /// move, and one of the escape sequences split down the middle.
    #[test]
    fn the_trust_gate_is_detected_through_cursor_moves_and_across_reads() {
        let seen = Arc::new(AtomicBool::new(false));
        let mut scanner = GateScanner::watching(TRUST_GATE, seen.clone());

        scanner.feed(b"\x1b[2J\x1b]0;codex\x07  \xe2\x94\x8c\xe2\x94\x80 trust \xe2\x94\x80\r\n");
        assert!(!seen.load(Ordering::Relaxed), "the header is not the dialog");

        for (i, c) in TRUST_GATE[0].chars().enumerate() {
            // The split: half a CSI in one read, the rest in the next.
            scanner.feed(b"\x1b[3");
            scanner.feed(format!("{}H{c}", 10 + i).as_bytes());
        }
        assert!(
            seen.load(Ordering::Relaxed),
            "the gate reached the pty character by character and the scanner missed it — \
             which is the whole failure #47 closes, because the wake would then press `\\r` \
             into a pre-selected `1. Yes, continue`",
        );
    }

    /// …and it does not fire on ordinary output, which is the half that decides
    /// whether a healthy codex pane can ever come up at all. A pane that could
    /// never be woken is a fleet with no codex in it.
    #[test]
    fn nothing_short_of_the_gate_raises_it() {
        for (painted, expected) in [
            ("Do you trust the contents", false),
            ("Do you trust the contents of this repository", false),
            ("do you trust the contents of this directory", false),
            ("Reading /Users/x/trust the contents of this directory.md", false),
            // Whitespace carries no meaning here — the pane's own spacing is an
            // artifact of where it moved the cursor — and the window is rolling,
            // so a prefix in front of the dialog is still the dialog.
            ("  \u{2502} Do  you\ttrust the\ncontents of this directory? \u{2502}", true),
            // codex 0.167.0's wording.
            ("Trust this", false),
            ("trust this folder?", false),
            ("\u{2502} Trust this folder? \u{2502} 1. Trust and continue", true),
        ] {
            let seen = Arc::new(AtomicBool::new(false));
            let mut scanner = GateScanner::watching(TRUST_GATE, seen.clone());
            scanner.feed(painted.as_bytes());
            assert_eq!(seen.load(Ordering::Relaxed), expected, "{painted:?}");
        }
    }

    /// codex 0.167.0's hook review screen is read off the paint, and a wake that sees
    /// it refuses by name instead of waiting forever for `ready` (D-452).
    #[test]
    fn a_wake_parked_on_hook_review_refuses_by_name() {
        for (painted, expected) in [
            ("Hooks need", false),
            ("hooks need review", false),
            ("\u{2502} Hooks need review \u{2502} 1 hook is new or changed.", true),
        ] {
            let seen = Arc::new(AtomicBool::new(false));
            GateScanner::watching(HOOKS_GATE, seen.clone()).feed(painted.as_bytes());
            assert_eq!(seen.load(Ordering::Relaxed), expected, "{painted:?}");
        }

        let waking = Waking {
            writer: Arc::new(Mutex::new(Box::new(std::io::sink()))),
            painted: Arc::new(AtomicU64::new(0)),
            state: Arc::new(AtomicU8::new(LIVE)),
            gate: Arc::new(AtomicBool::new(false)),
            hooks: Arc::new(AtomicBool::new(true)),
            model: Arc::new(AtomicBool::new(false)),
            ready: Arc::new(AtomicBool::new(false)),
            context: BringUpContext {
                cwd: None,
                config_dir: Some("/tmp/pane-config/orch".into()),
                config_env_var: "CODEX_HOME",
                trust_file: "config.toml",
            },
        };
        let refusal = wake(PaneId::Orch, &waking).expect_err("a parked pane is not announced");
        assert!(refusal.contains("Hooks need review"), "{refusal}");
        assert!(refusal.contains("/tmp/pane-config/orch/config.toml"), "{refusal}");
    }

    /// A pane on codex's model switch screen is refused by name, naming the model
    /// its config carries, and nothing is pressed (D-473).
    #[test]
    fn a_wake_parked_on_the_model_switch_refuses_by_name() {
        let painted =
            "\x1b[2;3H\u{203a} 1. Try new model\x1b[3;3H  2. Use\x1b[3;9Hexisting\x1b[3;18Hmodel";
        let seen = Arc::new(AtomicBool::new(false));
        GateScanner::watching(MODEL_GATE, seen.clone()).feed(painted.as_bytes());
        assert!(seen.load(Ordering::Relaxed));

        let dir = std::env::temp_dir().join(format!("fleetor-model-gate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "model = \"gpt-5.6-sol\"\n[profiles.x]\nmodel = \"other\"\n",
        )
        .unwrap();
        let written = Arc::new(Mutex::new(Vec::new()));
        struct Tap(Arc<Mutex<Vec<u8>>>);
        impl Write for Tap {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let waking = Waking {
            writer: Arc::new(Mutex::new(Box::new(Tap(written.clone())))),
            painted: Arc::new(AtomicU64::new(0)),
            state: Arc::new(AtomicU8::new(LIVE)),
            gate: Arc::new(AtomicBool::new(false)),
            hooks: Arc::new(AtomicBool::new(false)),
            model: Arc::new(AtomicBool::new(true)),
            ready: Arc::new(AtomicBool::new(false)),
            context: BringUpContext {
                cwd: None,
                config_dir: Some(dir.clone()),
                config_env_var: "CODEX_HOME",
                trust_file: "config.toml",
            },
        };
        let refusal = wake(PaneId::Worker(1), &waking).expect_err("a parked pane is not announced");
        assert!(refusal.contains("model switch screen"), "{refusal}");
        assert!(refusal.contains("`model = \"gpt-5.6-sol\"`"), "{refusal}");
        assert!(refusal.contains(&dir.join("config.toml").display().to_string()), "{refusal}");
        assert!(written.lock().unwrap().is_empty(), "nothing is pressed (D-110)");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The ready sequence is found whole, split across reads, and not mistaken for the
    /// state that follows it (#108).
    #[test]
    fn the_ready_scanner_finds_codex_s_idle_status_and_only_that() {
        let ready = crate::placement::codex::READY;
        for (reads, expected) in [
            (vec![&b"\x1b]7501;state=idle:app=codex\x1b\\"[..]], true),
            (vec![&b"frame\x1b]7501;sta"[..], &b"te=idle:app=codex\x1b\\"[..]], true),
            (vec![&b"\x1b]7501;state=working:app=codex\x1b\\"[..]], false),
            (vec![&b"\x1b]0;worker-1\x07"[..]], false),
        ] {
            let seen = Arc::new(AtomicBool::new(false));
            let mut scanner = ReadyScanner::watching(ready, seen.clone());
            for read in &reads {
                scanner.feed(read);
            }
            assert_eq!(seen.load(Ordering::Relaxed), expected, "{reads:?}");
        }
    }

    /// Only a dead pane refuses input — asserted on the decoder the registry
    /// actually consults, so a state-encoding change can't quietly flip it.
    #[test]
    fn a_spawning_pane_still_accepts_input() {
        assert!(decode_state(SPAWNING).accepts_input(), "refusing here is L1's shape");
        assert!(decode_state(LIVE).accepts_input());
        assert!(!decode_state(DEAD).accepts_input());
    }
}
