//! The Scoreboard's reads (WP-34, D-160): archives, the task store and the live
//! stores in, [`fleetor_core::scoreboard`]'s counts out.
//!
//! Read-only and on demand. Nothing here is on the message path (Tier 1.4;
//! `tests/scoreboard_reads_nothing.rs`), nothing is persisted, and a read never
//! starts or wakes an agent (D-110).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fleetor_core::event::FleetEvent;
use fleetor_core::pane::{PaneId, PaneState};
use fleetor_core::scoreboard::{
    availability, guardrail_blocks, parse_attention_line, parse_guardrail_line, receipt_commits,
    setup_detail, setups_filtered, tally, teams_filtered, trunk_questions, AttendedRun,
    AttentionLine, Filter, FleetSeat, Guardrail, GuardrailLine, Landed, Lineage, RunBound, RunFact,
    RunFleet, Scoreboard, SetupDetail, SetupKey, Setups, SpendFigure, SpendKind, Teams, Trunk,
};
use fleetor_core::task::TaskRecord;
use serde::Serialize;

use crate::placement::harness::{by_name, registered, SessionSpend, SpendGap, TokenCount, Tokens};
use crate::runs;

#[derive(Debug, Clone, Serialize)]
pub struct RunMeta {
    pub id: String,
    pub started_ms: Option<i64>,
}

/// A file that could not be read. The view names it and keeps what did load.
#[derive(Debug, Clone, Serialize)]
pub struct ReadNote {
    pub run: String,
    pub what: String,
}

/// One amount of spend: the vendor's price when it wrote one, and the tokens it
/// counted. A price that is absent says why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Money {
    pub usd: Option<f64>,
    pub note: Option<String>,
    pub tokens: Tokens,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunMoney {
    pub run: String,
    /// What this run added; `None` when the vendor's cumulative figures for it do
    /// not subtract (the view says so).
    pub added: Option<Money>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum SeatSpendState {
    Read {
        /// The harness's own words for what these figures are.
        unit: String,
        /// Whether this vendor writes a price; when not, tokens are the figure.
        priced: bool,
        /// What the figure is not, in the harness's words.
        note: Option<String>,
        /// The lineage's total: each session's last cumulative figure, summed.
        total: Money,
        runs: Vec<RunMoney>,
        /// Compactions the vendor wrote down, beside the ones the fleet sent.
        compactions: u32,
    },
    Gap {
        gap: SpendGap,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct SeatSpend {
    pub pane: PaneId,
    pub harness: String,
    pub model: Option<String>,
    #[serde(flatten)]
    pub spend: SeatSpendState,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ScoreboardView {
    /// The newest run of the lineage (the History row's id).
    pub id: String,
    pub lineage: String,
    /// The fleet that is up, and this is its view.
    pub live: bool,
    pub runs: Vec<RunMeta>,
    pub board: Scoreboard,
    pub errors: Vec<ReadNote>,
}

fn last_seq(log: &[(i64, FleetEvent)]) -> i64 {
    log.last().map(|(seq, _)| *seq).unwrap_or(0)
}

/// Tasks an archive recorded, as the chain entries they were folded from. A task
/// touched by several runs of a lineage appears in each run's `tasks.json` with
/// its whole chain, so the longest copy is the complete one.
fn archived_chain(
    runs_dir: &Path,
    chain: &[String],
    errors: &mut Vec<ReadNote>,
) -> Vec<FleetEvent> {
    let mut best: HashMap<u64, TaskRecord> = HashMap::new();
    for run in chain {
        let Ok(dir) = runs::run_dir(runs_dir, run) else { continue };
        let file = dir.join("tasks.json");
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let parsed: Result<Vec<TaskRecord>, String> =
            serde_json::from_str::<serde_json::Value>(&text).map_err(|e| e.to_string()).and_then(
                |v| {
                    serde_json::from_value(v.get("tasks").cloned().unwrap_or_default())
                        .map_err(|e| e.to_string())
                },
            );
        match parsed {
            Ok(records) => {
                for record in records {
                    let longer =
                        best.get(&record.number).is_none_or(|b| record.chain.len() > b.chain.len());
                    if longer {
                        best.insert(record.number, record);
                    }
                }
            }
            Err(e) => errors.push(ReadNote {
                run: run.clone(),
                what: format!("tasks.json is unreadable ({e})"),
            }),
        }
    }
    into_events(best.into_values().collect())
}

fn into_events(records: Vec<TaskRecord>) -> Vec<FleetEvent> {
    let mut out = Vec::new();
    for record in records {
        for line in record.chain {
            out.push(FleetEvent::Chain {
                task: record.number,
                from: line.from,
                at: line.at,
                run: line.run,
                lineage: line.lineage,
                entry: line.entry,
            });
        }
    }
    out
}

/// Seats the log never named a harness for take it from the lineage's manifest.
fn fill_labels(runs_dir: &Path, id: &str, board: &mut Scoreboard) {
    let Some(panes) = runs::lineage_panes(runs_dir, id) else { return };
    for seat in &mut board.seats {
        if seat.harness.is_some() {
            continue;
        }
        let Some(rec) = panes.get(&seat.pane.to_string()) else { continue };
        seat.harness = rec.get("harness").and_then(|v| v.as_str()).map(str::to_string);
        seat.model = rec.get("model").and_then(|v| v.as_str()).map(str::to_string);
    }
}

/// Add up sessions: a price only if every session has one.
fn money_of<'a>(sessions: impl IntoIterator<Item = &'a SessionSpend>) -> Money {
    let mut usd = Some(0.0);
    let mut note = None;
    let mut tokens = Tokens::default();
    for s in sessions {
        tokens = tokens.plus(s.tokens);
        match s.usd {
            Some(v) => usd = usd.map(|u| u + v),
            None => {
                usd = None;
                note = note.or_else(|| s.note.clone());
            }
        }
    }
    Money { usd, note, tokens }
}

/// What a session added over `before`, its own earlier cumulative figure.
fn added(now: &SessionSpend, before: Option<&SessionSpend>) -> Option<SessionSpend> {
    let Some(before) = before else { return Some(now.clone()) };
    let usd = match (now.usd, before.usd) {
        (Some(n), Some(b)) if n >= b - 1e-9 => Some((n - b).max(0.0)),
        _ => None,
    };
    let note = if usd.is_none() { now.note.clone().or(before.note.clone()) } else { None };
    Some(SessionSpend {
        id: now.id.clone(),
        usd,
        note,
        tokens: now.tokens.minus(before.tokens)?,
        compactions: now.compactions.saturating_sub(before.compactions),
    })
}

/// One seat's spend across a lineage, oldest run first. Each run's transcripts are
/// that run's archive of the seat's sessions, whose figures are cumulative across
/// reopens, so a run adds its figure minus the same session's earlier one, and the
/// total is each session's last figure: runs always sum to the total.
fn seat_spend(
    runs_dir: &Path,
    chain: &[String],
    pane: PaneId,
    harness_name: &str,
    model: Option<String>,
    errors: &mut Vec<ReadNote>,
) -> SeatSpend {
    let gap = |gap| SeatSpend {
        pane,
        harness: harness_name.to_string(),
        model: model.clone(),
        spend: SeatSpendState::Gap { gap },
    };
    let Some(harness) = by_name(harness_name) else {
        return gap(SpendGap::Unavailable(format!("{harness_name} is not a registered harness")));
    };
    let mut latest: std::collections::BTreeMap<String, SessionSpend> = Default::default();
    let mut runs_money = Vec::new();
    let mut unit = None;
    let mut kind = (true, None);
    let mut last_gap: Option<SpendGap> = None;
    for run in chain {
        let Ok(dir) = runs::run_dir(runs_dir, run) else { continue };
        let seat_dir = dir.join("transcripts").join(pane.to_string());
        if !seat_dir.is_dir() {
            runs_money.push(RunMoney { run: run.clone(), added: Some(money_of([])) });
            continue;
        }
        match harness.read_spend(&seat_dir) {
            Ok(ledger) => {
                unit = Some(ledger.unit);
                kind = (ledger.priced, ledger.note);
                let mut deltas = Some(Vec::new());
                for session in ledger.sessions {
                    match (added(&session, latest.get(&session.id)), deltas.as_mut()) {
                        (Some(d), Some(all)) => all.push(d),
                        _ => deltas = None,
                    }
                    latest.insert(session.id.clone(), session);
                }
                runs_money
                    .push(RunMoney { run: run.clone(), added: deltas.map(|d| money_of(d.iter())) });
            }
            Err(SpendGap::Unreadable(why)) => {
                errors.push(ReadNote {
                    run: run.clone(),
                    what: format!("{pane}: its transcripts could not be read ({why})"),
                });
                return gap(SpendGap::Unreadable(why));
            }
            Err(g) => {
                last_gap = Some(g);
                runs_money.push(RunMoney { run: run.clone(), added: Some(money_of([])) });
            }
        }
    }
    let Some(unit) = unit else {
        return gap(
            last_gap.unwrap_or(SpendGap::Unavailable("this seat wrote no transcript".into()))
        );
    };
    SeatSpend {
        pane,
        harness: harness_name.to_string(),
        model,
        spend: SeatSpendState::Read {
            unit: unit.to_string(),
            priced: kind.0,
            note: kind.1.map(str::to_string),
            total: money_of(latest.values()),
            runs: runs_money,
            compactions: latest.values().map(|s| s.compactions).sum(),
        },
    }
}

fn spend_for_board(
    runs_dir: &Path,
    chain: &[String],
    board: &Scoreboard,
    errors: &mut Vec<ReadNote>,
) -> Vec<SeatSpend> {
    board
        .seats
        .iter()
        .filter_map(|seat| {
            let harness = seat.harness.clone()?;
            Some(seat_spend(runs_dir, chain, seat.pane, &harness, seat.model.clone(), errors))
        })
        .collect()
}

/// One receipt commit to place: the run's target, the fleet's sessions when its
/// integration branch should be read too, and (run, commit).
type Question = (PathBuf, Option<String>, (String, String));
type FleetKey = (PathBuf, Option<String>);

/// Which receipt commits are in the fleet's integration branch or trunk, and which in
/// trunk. Trunk is read in the target, integration in fLeetor's clone of it (D-362),
/// which lives beside `runs_dir`. A commit git cannot place is in neither map.
fn reach_of(runs_dir: &Path, questions: impl IntoIterator<Item = Question>) -> (Landed, Trunk) {
    let clones = runs_dir.parent().map(crate::placement::Layout::under);
    let mut by_fleet: HashMap<FleetKey, Vec<(String, String)>> = HashMap::new();
    for (target, sessions, pair) in questions {
        by_fleet.entry((target, sessions)).or_default().push(pair);
    }
    let (mut landed, mut trunk) = (Landed::new(), Trunk::new());
    for ((target, sessions), pairs) in by_fleet {
        let mut commits: Vec<String> = pairs.iter().map(|(_, c)| c.clone()).collect();
        commits.sort();
        commits.dedup();
        let read = |at: &Path, branch: &str| -> HashMap<String, crate::integration::StageFact> {
            crate::integration::stage_facts(at, branch, &commits)
                .into_iter()
                .map(|f| (f.commit.clone(), f))
                .collect()
        };
        let in_trunk = read(&target, "");
        let in_integration = match (&clones, sessions) {
            (Some(clones), Some(sessions)) => read(
                &clones.clone_root(&target),
                &crate::placement::integration_branch(
                    &target,
                    &crate::placement::SessionsId::new(sessions),
                ),
            ),
            _ => HashMap::new(),
        };
        for pair in pairs {
            let i_fact = in_integration.get(&pair.1);
            let i = i_fact.and_then(|f| f.in_integration);
            // A commit only the clone knows has not reached trunk yet.
            let t = in_trunk
                .get(&pair.1)
                .and_then(|f| f.in_trunk)
                .or_else(|| i_fact.filter(|f| f.known).map(|_| false));
            if t.is_some() || i.is_some() {
                landed.insert(pair.clone(), t == Some(true) || i == Some(true));
            }
            if let Some(t) = t {
                trunk.insert(pair, t);
            }
        }
    }
    (landed, trunk)
}

/// What an archived lineage's count is folded from, kept so it can be counted again
/// as its commits land.
struct Source {
    id: String,
    lineage: String,
    log: Vec<(i64, FleetEvent)>,
    chain: Vec<FleetEvent>,
    bounds: Vec<RunBound>,
}

impl Source {
    fn board(&self, runs_dir: &Path, landed: &Landed) -> Scoreboard {
        let mut board = tally(&self.log, &self.chain, &self.lineage, &self.bounds, landed);
        fill_labels(runs_dir, &self.id, &mut board);
        board
    }

    fn questions(&self, runs_dir: &Path) -> Vec<Question> {
        receipt_commits(&self.chain, &self.lineage)
            .into_iter()
            .filter_map(|pair| {
                Some((runs::recorded_target(runs_dir, &pair.0)?, Some(self.lineage.clone()), pair))
            })
            .collect()
    }
}

/// The lineage whose newest run is `id` counted once however many times it was
/// reopened (D-160), without spend and with nothing yet known to have landed.
fn archived_counts(runs_dir: &Path, id: &str) -> Result<(ScoreboardView, Source), String> {
    let chain = runs::lineage_runs(runs_dir, id);
    let lineage = runs::run_dir(runs_dir, id)
        .ok()
        .and_then(|dir| runs::manifest_of(&dir))
        .and_then(|m| m.get("run")?.get("sessions")?.as_str().map(str::to_string))
        .unwrap_or_else(|| chain.first().cloned().unwrap_or_default());

    let mut errors = Vec::new();
    let mut bounds = Vec::new();
    let mut metas = Vec::new();
    let mut newest: Option<Vec<(i64, FleetEvent)>> = None;
    for run in &chain {
        match runs::events(runs_dir, run, 0) {
            Ok(log) => {
                bounds.push(RunBound { run: run.clone(), last_seq: last_seq(&log) });
                metas.push(RunMeta { id: run.clone(), started_ms: None });
                newest = Some(log);
            }
            Err(e) => errors.push(ReadNote {
                run: run.clone(),
                what: format!("its log could not be read ({e})"),
            }),
        }
    }
    let log = newest.ok_or_else(|| format!("no run {id}"))?;
    let events = archived_chain(runs_dir, &chain, &mut errors);
    let source =
        Source { id: id.to_string(), lineage: lineage.clone(), log, chain: events, bounds };
    let board = source.board(runs_dir, &Landed::new());
    let view =
        ScoreboardView { id: id.to_string(), lineage, live: false, runs: metas, board, errors };
    Ok((view, source))
}

/// A running seat's spend from its own directory: the lineage's sessions so far,
/// in tokens, with no price for a session that has not ended.
fn live_spend(
    seats_dir: &Path,
    pane: PaneId,
    harness_name: &str,
    model: Option<String>,
) -> SeatSpend {
    let state = match by_name(harness_name) {
        None => SeatSpendState::Gap {
            gap: SpendGap::Unavailable(format!("{harness_name} is not a registered harness")),
        },
        Some(harness) => {
            let dir = seats_dir.join(pane.to_string()).join(harness.spec().transcript.subdir);
            match harness.read_spend(&dir) {
                Ok(ledger) => SeatSpendState::Read {
                    unit: ledger.unit.to_string(),
                    priced: ledger.priced,
                    note: ledger.note.map(str::to_string),
                    total: money_of(&ledger.sessions),
                    runs: Vec::new(),
                    compactions: ledger.sessions.iter().map(|s| s.compactions).sum(),
                },
                Err(gap) => SeatSpendState::Gap { gap },
            }
        }
    };
    SeatSpend { pane, harness: harness_name.to_string(), model, spend: state }
}

/// One seat's tokens in the live run, on one harness.
#[derive(Debug, Clone, Serialize)]
pub struct SeatTokens {
    pub pane: PaneId,
    pub harness: String,
    pub model: Option<String>,
    pub tokens: TokenCount,
    /// Why the seat's files could not be read, when they could not.
    pub unread: Option<String>,
}

/// Each seat's tokens since the live run started (D-495). Every harness is asked
/// about every seat, so a seat that changed harness keeps what it used before; one
/// that is up and has used nothing is a zero.
pub fn run_tokens(seats_dir: &Path, log: &[(i64, FleetEvent)], since_ms: i64) -> Vec<SeatTokens> {
    let mut seats = std::collections::BTreeMap::new();
    for (_, event) in log {
        let FleetEvent::PaneState { pane, to, harness, model, .. } = event else { continue };
        let seat = seats.entry(*pane).or_insert((*to, None, None));
        seat.0 = *to;
        if harness.is_some() {
            (seat.1, seat.2) = (harness.clone(), model.clone());
        }
    }
    let mut rows = Vec::new();
    for (pane, (state, on, model)) in seats {
        for harness in registered() {
            let spec = harness.spec();
            let current = on.as_deref() == Some(spec.name);
            let dir = seats_dir.join(pane.to_string()).join(spec.transcript.subdir);
            let (tokens, unread) = match harness.tokens_since(&dir, since_ms) {
                Ok(tokens) => (tokens, None),
                Err(SpendGap::Unavailable(_)) => (TokenCount::default(), None),
                Err(SpendGap::Unreadable(why)) => (TokenCount::default(), Some(why)),
            };
            let up = current && state != PaneState::Dead;
            if up || unread.is_some() || tokens != TokenCount::default() {
                rows.push(SeatTokens {
                    pane,
                    harness: spec.name.to_string(),
                    model: model.clone().filter(|_| current),
                    tokens,
                    unread,
                });
            }
        }
    }
    rows
}

/// The live fleet's counts from its two stores. A fleet reopened from an archive
/// carries its parent's log, so the parents' bounds keep the live run's own count apart.
pub fn live_counts(
    runs_dir: &Path,
    shell: &Path,
    run_id: &str,
    lineage: &str,
    log: &[(i64, FleetEvent)],
    chain: &[FleetEvent],
    target: &Path,
) -> ScoreboardView {
    let parents = runs::live_parent(shell)
        .map(|parent| runs::lineage_runs(runs_dir, &parent))
        .unwrap_or_default();
    let mut bounds = Vec::new();
    let mut metas = Vec::new();
    for run in parents {
        if let Ok(old) = runs::events(runs_dir, &run, 0) {
            bounds.push(RunBound { run: run.clone(), last_seq: last_seq(&old) });
            metas.push(RunMeta { id: run, started_ms: None });
        }
    }
    bounds.push(RunBound { run: run_id.to_string(), last_seq: i64::MAX });
    metas.push(RunMeta { id: run_id.to_string(), started_ms: None });
    let asked = receipt_commits(chain, lineage)
        .into_iter()
        .map(|p| (target.to_path_buf(), Some(lineage.to_string()), p));
    let (landed, _) = reach_of(runs_dir, asked);
    let mut board = tally(log, chain, lineage, &bounds, &landed);
    fill_labels(runs_dir, run_id, &mut board);
    ScoreboardView {
        id: run_id.to_string(),
        lineage: lineage.to_string(),
        live: true,
        runs: metas,
        board,
        errors: Vec::new(),
    }
}

/// Setup rows across every archived lineage and the live run (WP-38, D-204).
#[derive(Debug, Clone, Default, Serialize)]
pub struct SetupsView {
    #[serde(flatten)]
    pub setups: Setups,
    pub lineages: usize,
    pub errors: Vec<ReadNote>,
}

/// Team rows across every archived lineage and the live run (WP-38, D-204).
#[derive(Debug, Clone, Default, Serialize)]
pub struct TeamsView {
    #[serde(flatten)]
    pub teams: Teams,
    pub lineages: usize,
    pub errors: Vec<ReadNote>,
}

/// How a run's spend reads in the Scoreboard's cost column, by the ledger's own flags:
/// a vendor price is list price, a bare token count is tokens only, and a count the
/// vendor caveats (re-sent context) is not comparable.
fn spend_kind(priced: bool, note: &Option<String>, usd: Option<f64>) -> SpendKind {
    match (priced, usd, note) {
        (true, Some(_), _) => SpendKind::Priced,
        (true, None, _) => SpendKind::NotAvailable,
        (false, _, Some(_)) => SpendKind::NotComparable,
        (false, _, None) => SpendKind::TokensOnly,
    }
}

/// A seat's spend run by run, in the cost column's terms. A seat with no ledger has
/// no figure, which the core reads as not available.
fn figures_of(seat: &SeatSpend) -> Vec<SpendFigure> {
    let SeatSpendState::Read { priced, note, runs, .. } = &seat.spend else { return Vec::new() };
    runs.iter()
        .map(|r| {
            let usd = r.added.as_ref().and_then(|m| m.usd);
            let kind = match &r.added {
                Some(_) => spend_kind(*priced, note, usd),
                None => SpendKind::NotAvailable,
            };
            SpendFigure { pane: seat.pane, run: r.run.clone(), kind, usd }
        })
        .collect()
}

/// The live run's spend per seat. A running seat has tokens and no price (D-164), so a
/// priced harness is not available until the run is archived.
fn live_figures(seats_dir: &Path, run: &str, board: &Scoreboard) -> Vec<SpendFigure> {
    board
        .seats
        .iter()
        .filter_map(|seat| {
            let harness = seat.harness.clone()?;
            let live = live_spend(seats_dir, seat.pane, &harness, seat.model.clone());
            let kind = match live.spend {
                SeatSpendState::Read { priced, note, .. } => spend_kind(priced, &note, None),
                SeatSpendState::Gap { .. } => SpendKind::NotAvailable,
            };
            Some(SpendFigure { pane: seat.pane, run: run.to_string(), kind, usd: None })
        })
        .collect()
}

/// What the live fleet adds to the read: where its seats live and its own run facts.
pub struct LiveRun<'a> {
    pub view: &'a ScoreboardView,
    pub seats_dir: &'a Path,
    pub started_ms: Option<i64>,
    pub repo: Option<String>,
    pub attention: &'a Path,
}

fn attention_of(file: &Path) -> Option<Vec<AttentionLine>> {
    let text = std::fs::read_to_string(file).ok()?;
    Some(text.lines().filter_map(parse_attention_line).collect())
}

fn attentions_of(runs_dir: &Path, runs: &[String]) -> Vec<Option<Vec<AttentionLine>>> {
    runs.iter()
        .map(|run| {
            attention_of(&runs::run_dir(runs_dir, run).ok()?.join(crate::attention_record::FILE))
        })
        .collect()
}

fn facts_of(runs_dir: &Path, runs: &[String]) -> Vec<RunFact> {
    runs.iter()
        .map(|run| {
            let (started_ms, repo) = runs::run_fact(runs_dir, run);
            RunFact { run: run.clone(), started_ms, repo }
        })
        .collect()
}

/// The seats a run launched with, from its own manifest; no seats when it recorded none.
fn fleet_of(runs_dir: &Path, run: &str) -> RunFleet {
    let panes = runs::run_dir(runs_dir, run)
        .ok()
        .and_then(|dir| runs::manifest_of(&dir))
        .and_then(|m| m.get("panes").and_then(|p| p.as_object().cloned()))
        .unwrap_or_default();
    let seats = panes
        .iter()
        .filter_map(|(name, rec)| {
            Some(FleetSeat {
                pane: name.parse().ok()?,
                harness: rec.get("harness").and_then(|v| v.as_str()).map(str::to_string),
                model: rec.get("model").and_then(|v| v.as_str()).map(str::to_string),
            })
        })
        .collect();
    RunFleet { run: run.to_string(), seats }
}

fn fleets_of(runs_dir: &Path, runs: &[String]) -> Vec<RunFleet> {
    runs.iter().map(|run| fleet_of(runs_dir, run)).collect()
}

/// One archived lineage as the Scoreboard reads it, with the stamp of the files it came
/// from. Archived runs do not change, so the entry is good until a stamp differs; what
/// has landed does change, so `source` is counted again on every read.
#[derive(Clone)]
struct CachedLineage {
    stamp: Vec<Option<std::time::SystemTime>>,
    lineage: String,
    board: Scoreboard,
    /// `None` for the live run, whose board arrives already counted.
    source: Option<Arc<Source>>,
    facts: Vec<RunFact>,
    fleets: Vec<RunFleet>,
    attention: Vec<Option<Vec<AttentionLine>>>,
    spend: Vec<SpendFigure>,
    count_errors: Vec<ReadNote>,
    spend_errors: Vec<ReadNote>,
}

/// Archived lineages' facts and spend, in memory only and filled on first read. The live
/// run is never in it. `misses` counts the full reads (spend included) it has done.
#[derive(Default)]
pub struct LineageCache {
    entries: std::sync::Mutex<HashMap<String, CachedLineage>>,
    misses: std::sync::atomic::AtomicUsize,
}

impl LineageCache {
    pub fn misses(&self) -> usize {
        self.misses.load(std::sync::atomic::Ordering::Relaxed)
    }
}

static CACHE: std::sync::LazyLock<LineageCache> = std::sync::LazyLock::new(LineageCache::default);

pub fn cache() -> &'static LineageCache {
    &CACHE
}

fn stamp_of(runs_dir: &Path, chain: &[String]) -> Vec<Option<std::time::SystemTime>> {
    let mtime = |p: std::path::PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    chain
        .iter()
        .flat_map(|run| {
            let dir = runs_dir.join(run);
            [
                mtime(dir.join("manifest.json")),
                mtime(dir.join("state.db")),
                mtime(dir.join("tasks.json")),
                mtime(dir.join("transcripts")),
                mtime(dir.join(crate::attention_record::FILE)),
            ]
        })
        .collect()
}

fn lineage_read(cache: &LineageCache, runs_dir: &Path, id: &str) -> Result<CachedLineage, String> {
    let chain = runs::lineage_runs(runs_dir, id);
    let stamp = stamp_of(runs_dir, &chain);
    if let Some(hit) = cache.entries.lock().ok().and_then(|m| m.get(id).cloned()) {
        if hit.stamp == stamp {
            return Ok(hit);
        }
    }
    let (view, source) = archived_counts(runs_dir, id)?;
    let mut spend_errors = Vec::new();
    let seats = spend_for_board(runs_dir, &chain, &view.board, &mut spend_errors);
    cache.misses.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let entry = CachedLineage {
        stamp,
        lineage: view.lineage,
        facts: facts_of(runs_dir, &chain),
        fleets: fleets_of(runs_dir, &chain),
        attention: attentions_of(runs_dir, &chain),
        spend: seats.iter().flat_map(figures_of).collect(),
        board: view.board,
        source: Some(Arc::new(source)),
        count_errors: view.errors,
        spend_errors,
    };
    if let Ok(mut m) = cache.entries.lock() {
        m.insert(id.to_string(), entry.clone());
    }
    Ok(entry)
}

struct Read {
    entry: CachedLineage,
    live: bool,
}

fn read_lineages(
    cache: &LineageCache,
    runs_dir: &Path,
    live: Option<LiveRun<'_>>,
) -> (Vec<Read>, Vec<ReadNote>) {
    let mut reads: Vec<Read> = Vec::new();
    let mut errors = Vec::new();
    for row in runs::list(runs_dir) {
        match lineage_read(cache, runs_dir, &row.id) {
            Ok(mut entry) => {
                errors.append(&mut entry.count_errors);
                if live.as_ref().is_some_and(|l| l.view.lineage == entry.lineage) {
                    continue;
                }
                errors.append(&mut entry.spend_errors);
                reads.push(Read { entry, live: false });
            }
            Err(e) => errors.push(ReadNote { run: row.id.clone(), what: e }),
        }
    }
    if let Some(live) = live {
        let ids: Vec<String> = live.view.runs.iter().map(|r| r.id.clone()).collect();
        let (own, parents) = ids.split_last().map_or((None, &ids[..0]), |(o, p)| (Some(o), p));
        let mut facts = facts_of(runs_dir, parents);
        let mut fleets = fleets_of(runs_dir, parents);
        let mut attention = attentions_of(runs_dir, parents);
        let mut spend: Vec<SpendFigure> =
            spend_for_board(runs_dir, parents, &live.view.board, &mut errors)
                .iter()
                .flat_map(figures_of)
                .collect();
        if let Some(own) = own {
            facts.push(RunFact { run: own.clone(), started_ms: live.started_ms, repo: live.repo });
            attention.push(attention_of(live.attention));
            spend.extend(live_figures(live.seats_dir, own, &live.view.board));
            fleets.push(RunFleet {
                run: own.clone(),
                seats: live
                    .view
                    .board
                    .seats
                    .iter()
                    .map(|s| FleetSeat {
                        pane: s.pane,
                        harness: s.harness.clone(),
                        model: s.model.clone(),
                    })
                    .collect(),
            });
        }
        let entry = CachedLineage {
            stamp: Vec::new(),
            lineage: live.view.lineage.clone(),
            board: live.view.board.clone(),
            source: None,
            facts,
            fleets,
            attention,
            spend,
            count_errors: Vec::new(),
            spend_errors: Vec::new(),
        };
        reads.push(Read { entry, live: true });
    }
    let questions: Vec<_> = reads
        .iter()
        .filter_map(|r| r.entry.source.as_ref())
        .flat_map(|s| s.questions(runs_dir))
        .collect();
    let (landed, _) = reach_of(runs_dir, questions);
    for read in &mut reads {
        if let Some(source) = &read.entry.source {
            read.entry.board = source.board(runs_dir, &landed);
        }
    }
    (reads, errors)
}

fn lineages_of(reads: &[Read]) -> impl Iterator<Item = Lineage<'_>> {
    reads.iter().map(|r| {
        let e = &r.entry;
        Lineage { board: &e.board, runs: &e.facts, spend: &e.spend }
    })
}

/// Regroup the archives and the live run by setup, kept by `filter`. The live run,
/// when it is a reopen, already holds its lineage's archived runs, so that lineage is
/// read once, from the live stores.
pub fn setups_cached(
    cache: &LineageCache,
    runs_dir: &Path,
    live: Option<LiveRun<'_>>,
    filter: &Filter,
) -> SetupsView {
    let (reads, errors) = read_lineages(cache, runs_dir, live);
    let setups = setups_filtered(lineages_of(&reads), filter);
    SetupsView { setups, lineages: reads.len(), errors }
}

/// Team rows from the same cached lineages as the Setups table, kept by `filter`.
pub fn teams_cached(
    cache: &LineageCache,
    runs_dir: &Path,
    live: Option<LiveRun<'_>>,
    filter: &Filter,
) -> TeamsView {
    let (reads, errors) = read_lineages(cache, runs_dir, live);
    let teams =
        teams_filtered(lineages_of(&reads).zip(reads.iter().map(|r| &r.entry.fleets[..])), filter);
    TeamsView { teams, lineages: reads.len(), errors }
}

/// The evidence behind one setup's row (WP-38, D-204): the same lineages and filter as
/// the table, with confirmed commits checked against trunk by read-only git. `live` is
/// the fleet that is up and its target; `journal` is the guardrail journal.
pub fn setup_detail_cached(
    cache: &LineageCache,
    runs_dir: &Path,
    live: Option<(LiveRun<'_>, &Path)>,
    journal: &Path,
    key: &SetupKey,
    filter: &Filter,
) -> SetupDetail {
    let target = live.as_ref().map(|(_, t)| t.to_path_buf());
    let live_runs: Vec<String> = live
        .as_ref()
        .map(|(l, _)| l.view.runs.iter().map(|r| r.id.clone()).collect())
        .unwrap_or_default();
    let (reads, _) = read_lineages(cache, runs_dir, live.map(|(l, _)| l));

    let lineage_of: HashMap<&str, &str> = reads
        .iter()
        .flat_map(|r| r.entry.facts.iter().map(|f| (f.run.as_str(), r.entry.lineage.as_str())))
        .collect();
    let asked = trunk_questions(lineages_of(&reads), filter, key).into_iter().filter_map(|pair| {
        let at = if live_runs.contains(&pair.0) {
            target.clone()
        } else {
            runs::recorded_target(runs_dir, &pair.0)
        };
        let sessions = lineage_of.get(pair.0.as_str()).map(|l| l.to_string());
        Some((at?, sessions, pair))
    });
    let (_, trunk) = reach_of(runs_dir, asked);

    let mut detail = setup_detail(lineages_of(&reads), filter, key, &trunk);
    for line in &mut detail.tasks {
        line.open_in_app = live_runs.contains(&line.run);
    }
    detail.guardrail = guardrail_of(journal, &reads, filter, key, detail.n);
    detail.availability = availability(
        reads.iter().flat_map(|r| {
            r.entry.fleets.iter().zip(&r.entry.attention).map(|(fleet, lines)| AttendedRun {
                facts: &r.entry.facts,
                fleet,
                lines: lines.as_deref(),
            })
        }),
        filter,
        key,
    );
    detail
}

/// The journal belongs to the newest run, whether or not its fleet is still up, so its
/// lines are placed on the live lineage or else the newest archived one. A journal that
/// cannot be read is not available, never zero.
fn guardrail_of(
    journal: &Path,
    reads: &[Read],
    filter: &Filter,
    key: &SetupKey,
    n: u32,
) -> Guardrail {
    let Ok(text) = std::fs::read_to_string(journal) else { return Guardrail::NotAvailable };
    let Some(Read { entry: read, .. }) = reads.iter().find(|r| r.live).or(reads.first()) else {
        return Guardrail::NotAvailable;
    };
    let kept = read.facts.last().is_some_and(|f| filter.keeps(&read.facts, &f.run));
    let lines: Vec<GuardrailLine> =
        if kept { text.lines().filter_map(parse_guardrail_line).collect() } else { Vec::new() };
    guardrail_blocks(&lines, &read.board, key, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fleetor_core::pane::PaneId;
    use fleetor_core::task::{ChainEntry, ChainLine, Kind, TaskBlock, TaskStatus};
    use fleetor_core::Store;
    use fleetor_db::SqliteStore;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fleetor-scoreboard-{}-{name}-{}",
            std::process::id(),
            fleetor_core::ids::new_id("t")
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn archived_spend(runs_dir: &Path, id: &str) -> (ScoreboardView, Vec<SeatSpend>) {
        let mut view = archived_counts(runs_dir, id).unwrap().0;
        let chain = runs::lineage_runs(runs_dir, id);
        let spend = spend_for_board(runs_dir, &chain, &view.board, &mut view.errors);
        (view, spend)
    }

    fn command(to: PaneId) -> FleetEvent {
        FleetEvent::Command {
            id: fleetor_core::ids::new_id("cmd"),
            from: PaneId::Orch,
            to,
            command: "/clear".into(),
            why: "w".into(),
            accepted: true,
            detail: None,
        }
    }

    fn archive_run(runs: &Path, id: &str, parent: Option<&str>, sessions: &str, cmds: usize) {
        let dir = runs.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        if let Some(parent) = parent {
            std::fs::copy(runs.join(parent).join("state.db"), dir.join("state.db")).unwrap();
        }
        let store = SqliteStore::open(&dir.join("state.db")).unwrap();
        for _ in 0..cmds {
            store.append_event(&command(PaneId::Worker(1))).unwrap();
        }
        drop(store);
        fleetor_db::archive::freeze(&dir.join("state.db")).unwrap();
        let manifest = serde_json::json!({
            "run": { "sessions": sessions, "parent": parent },
            "panes": {
                "orch": { "harness": "claude-code", "model": "opus",
                          "transcript_format": "claude-code-jsonl" },
                "worker-1": { "harness": "claude-code", "model": "sonnet",
                              "transcript_format": "claude-code-jsonl" } },
        });
        std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
    }

    fn task(
        number: u64,
        run: &str,
        lineage: &str,
        entries: Vec<(PaneId, ChainEntry)>,
    ) -> TaskRecord {
        let block = TaskBlock {
            kind: Kind::Task,
            outcome: "x".into(),
            technical: vec![],
            vision: vec!["v".into()],
            owner: None,
            instructions: None,
            parent: None,
            converges_on: None,
            kill: None,
        };
        TaskRecord {
            number,
            block,
            creator: PaneId::Orch,
            status: TaskStatus::Planned,
            owner: None,
            chain: entries
                .into_iter()
                .enumerate()
                .map(|(i, (from, entry))| ChainLine {
                    from,
                    at: i as i64,
                    run: run.into(),
                    lineage: lineage.into(),
                    entry,
                })
                .collect(),
        }
    }

    fn write_tasks(runs: &Path, id: &str, records: &[TaskRecord]) {
        let json = serde_json::json!({ "run": id, "tasks": records });
        std::fs::write(runs.join(id).join("tasks.json"), json.to_string()).unwrap();
    }

    #[test]
    fn a_second_read_with_another_filter_reuses_the_cache_and_a_changed_file_rereads() {
        let runs = scratch("cache");
        let take = || ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None };
        archive_run(&runs, "a", None, "a", 0);
        write_tasks(&runs, "a", &[task(1, "a", "a", vec![(PaneId::Worker(1), take())])]);
        let cache = LineageCache::default();
        let first = setups_cached(&cache, &runs, None, &Filter::default());
        assert_eq!((first.setups.rows.len(), cache.misses()), (1, 1));
        let other = Filter { repo: Some("nowhere".into()), since_ms: None };
        let second = setups_cached(&cache, &runs, None, &other);
        assert_eq!((second.setups.rows.len(), cache.misses()), (0, 1), "no spend read again");
        setups_cached(&cache, &runs, None, &Filter::default());
        assert_eq!(cache.misses(), 1);

        let file = std::fs::File::options().write(true).open(runs.join("a/tasks.json")).unwrap();
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
            .unwrap();
        setups_cached(&cache, &runs, None, &Filter::default());
        assert_eq!(cache.misses(), 2, "a changed mtime reads again");
    }

    /// A reopened run repeats its parent's log, so the lineage counts each
    /// command once and each run shows only what it added.
    #[test]
    fn a_lineage_counts_a_copied_log_once_and_splits_it_by_run() {
        let runs = scratch("lineage");
        archive_run(&runs, "a", None, "a", 3);
        archive_run(&runs, "b", Some("a"), "a", 2);
        let view = archived_counts(&runs, "b").unwrap().0;
        let seat = view.board.seats.iter().find(|s| s.pane == PaneId::Worker(1)).unwrap();
        assert_eq!(seat.total.sent_clear, 5, "3 inherited by b, not counted twice, plus 2 new");
        assert_eq!(seat.runs.iter().map(|r| r.counts.sent_clear).collect::<Vec<_>>(), vec![3, 2]);
        assert_eq!(seat.harness.as_deref(), Some("claude-code"), "label from the manifest");
        assert_eq!(view.runs.len(), 2);
    }

    /// Tasks come from every run's `tasks.json`, the longest chain winning, and a
    /// bad file is named without blanking the view.
    #[test]
    fn tasks_merge_across_the_lineage_and_a_bad_file_is_named() {
        let runs = scratch("tasks");
        archive_run(&runs, "a", None, "a", 1);
        archive_run(&runs, "b", Some("a"), "a", 0);
        let w1 = PaneId::Worker(1);
        let first = task(
            1,
            "a",
            "a",
            vec![(
                w1,
                ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None },
            )],
        );
        let mut full = first.clone();
        full.chain.push(ChainLine {
            from: w1,
            at: 9,
            run: "b".into(),
            lineage: "a".into(),
            entry: ChainEntry::Receipt {
                check: "c".into(),
                status: "exit 0".into(),
                branch: None,
                commit: None,
                uncommitted: false,
                accepted: true,
                tail: None,
            },
        });
        write_tasks(&runs, "a", &[first]);
        write_tasks(&runs, "b", &[full]);
        let view = archived_counts(&runs, "b").unwrap().0;
        let seat = view.board.seats.iter().find(|s| s.pane == w1).unwrap();
        assert_eq!(
            (seat.total.claimed, seat.total.receipts_ok, seat.total.receipt_only),
            (1, 1, 1)
        );
        assert_eq!(seat.runs[0].counts.claimed, 1);
        assert_eq!(seat.runs[1].counts.receipts_ok, 1);

        std::fs::write(runs.join("a").join("tasks.json"), "{ not json").unwrap();
        let view = archived_counts(&runs, "b").unwrap().0;
        assert_eq!(view.errors.len(), 1);
        assert_eq!(view.errors[0].run, "a");
        assert_eq!(view.board.seats.iter().find(|s| s.pane == w1).unwrap().total.claimed, 1);
    }

    #[test]
    fn an_unknown_run_is_an_error_not_an_empty_board() {
        let runs = scratch("none");
        assert!(archived_counts(&runs, "nope").is_err());
    }

    fn cost(usd: f64, unknown: bool, input: u64) -> String {
        serde_json::json!({
            "type": "cost-state", "totalCostUSD": usd, "hasUnknownModelCost": unknown,
            "modelUsage": { "m": { "inputTokens": input, "outputTokens": 1,
                "cacheReadInputTokens": 0, "cacheCreationInputTokens": 0, "thinkingTokens": 0 } },
        })
        .to_string()
    }

    fn transcript(runs: &Path, run: &str, session: &str, line: &str) {
        let dir = runs.join(run).join("transcripts/worker-1");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{session}.jsonl")), format!("{line}\n")).unwrap();
    }

    fn worker_spend(spend: &[SeatSpend]) -> &SeatSpend {
        spend.iter().find(|s| s.pane == PaneId::Worker(1)).expect("worker-1 spend")
    }

    fn read(spend: &SeatSpend) -> (&Money, &Vec<RunMoney>) {
        match &spend.spend {
            SeatSpendState::Read { total, runs, .. } => (total, runs),
            other => panic!("expected a ledger, got {other:?}"),
        }
    }

    /// A reopened run's cost-state repeats its parent's, so a run adds its figure
    /// minus the same session's earlier one, a new session adds whole, and the runs
    /// always sum to the lineage total (D-164).
    #[test]
    fn spend_is_child_minus_parent_per_session_and_never_double_counted() {
        let runs = scratch("spend");
        archive_run(&runs, "a", None, "a", 1);
        archive_run(&runs, "b", Some("a"), "a", 0);
        archive_run(&runs, "c", Some("b"), "a", 0);
        transcript(&runs, "a", "s1", &cost(4.43, false, 100));
        transcript(&runs, "b", "s1", &cost(8.90, false, 250));
        transcript(&runs, "b", "s2", &cost(1.00, false, 10));
        transcript(&runs, "c", "s1", &cost(8.90, false, 250));
        transcript(&runs, "c", "s2", &cost(1.00, false, 10));
        let (_, spend) = archived_spend(&runs, "c");
        let (total, per_run) = read(worker_spend(&spend));
        let usd = |m: &Money| m.usd.unwrap();
        assert!((usd(total) - 9.90).abs() < 1e-9, "{total:?}");
        let added: Vec<f64> = per_run.iter().map(|r| usd(r.added.as_ref().unwrap())).collect();
        assert!((added[0] - 4.43).abs() < 1e-9, "{added:?}");
        assert!((added[1] - 5.47).abs() < 1e-9, "{added:?}");
        assert!(added[2].abs() < 1e-9, "a reopen with no new work adds nothing: {added:?}");
        assert!((added.iter().sum::<f64>() - usd(total)).abs() < 1e-9);
        assert_eq!(total.tokens.input, 260);
    }

    /// A price the vendor flagged unknown makes the lineage price unavailable, and
    /// the tokens still count.
    #[test]
    fn an_unknown_model_cost_makes_the_lineage_price_unavailable() {
        let runs = scratch("unknown");
        archive_run(&runs, "a", None, "a", 1);
        transcript(&runs, "a", "s1", &cost(3.0, true, 40));
        let (_, spend) = archived_spend(&runs, "a");
        let (total, _) = read(worker_spend(&spend));
        assert_eq!(total.usd, None);
        assert!(total.note.as_deref().unwrap().contains("unknown"));
        assert_eq!(total.tokens.input, 40);
    }

    /// A seat that wrote nothing is unavailable, never a zero price.
    #[test]
    fn a_seat_with_no_transcripts_has_a_gap_not_a_zero() {
        let runs = scratch("nogap");
        archive_run(&runs, "a", None, "a", 1);
        let (_, spend) = archived_spend(&runs, "a");
        assert!(matches!(
            worker_spend(&spend).spend,
            SeatSpendState::Gap { gap: SpendGap::Unavailable(_) }
        ));
    }

    /// One unreadable transcript fails that seat's spend, names the run, and leaves
    /// the counts alone.
    #[test]
    fn an_unreadable_transcript_fails_one_seats_spend_only() {
        use std::os::unix::fs::PermissionsExt;
        let runs = scratch("bad");
        archive_run(&runs, "a", None, "a", 1);
        transcript(&runs, "a", "s1", &cost(3.0, false, 40));
        let file = runs.join("a/transcripts/worker-1/s1.jsonl");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        let (view, spend) = archived_spend(&runs, "a");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(matches!(
            worker_spend(&spend).spend,
            SeatSpendState::Gap { gap: SpendGap::Unreadable(_) }
        ));
        assert_eq!(view.errors.len(), 1);
        assert_eq!(
            view.board.seats.iter().find(|s| s.pane == PaneId::Worker(1)).unwrap().total.sent_clear,
            1
        );
    }

    /// Runs that launched with the same seats share a team row; a run whose manifest
    /// names no seats counts in none; and the read reuses the lineages the Setups
    /// table cached instead of walking the archives again.
    #[test]
    fn teams_group_runs_by_their_launched_seats_and_reuse_the_cache() {
        let runs = scratch("teams");
        let take = || ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None };
        for id in ["a", "c", "d"] {
            archive_run(&runs, id, None, id, 0);
            write_tasks(&runs, id, &[task(1, id, id, vec![(PaneId::Worker(1), take())])]);
        }
        std::fs::write(
            runs.join("d/manifest.json"),
            serde_json::json!({ "run": { "sessions": "d" }, "panes": {} }).to_string(),
        )
        .unwrap();
        let cache = LineageCache::default();
        setups_cached(&cache, &runs, None, &Filter::default());
        let misses = cache.misses();
        let view = teams_cached(&cache, &runs, None, &Filter::default());
        assert_eq!(cache.misses(), misses, "no second walk of the archives");
        assert_eq!(view.teams.rows.len(), 1, "{:?}", view.teams.rows);
        let row = &view.teams.rows[0];
        assert_eq!((row.name.as_str(), row.runs, row.n), ("opus orch + 1\u{d7} sonnet", 2, 2));
    }

    /// Two lineages add up under one setup; a reopened lineage is one lineage; the
    /// live run replaces the archived copy of its own lineage.
    #[test]
    fn setups_regroup_every_lineage_once_and_the_live_run_replaces_its_own() {
        let runs = scratch("setups");
        let w1 = PaneId::Worker(1);
        let take = || ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None };
        archive_run(&runs, "a", None, "a", 0);
        archive_run(&runs, "b", Some("a"), "a", 0);
        archive_run(&runs, "c", None, "c", 0);
        let t1 = task(1, "a", "a", vec![(w1, take())]);
        write_tasks(&runs, "a", std::slice::from_ref(&t1));
        write_tasks(&runs, "b", &[t1]);
        write_tasks(&runs, "c", &[task(1, "c", "c", vec![(w1, take())])]);

        let all = setups_cached(&LineageCache::default(), &runs, None, &Filter::default());
        assert_eq!(all.lineages, 2, "a and b are one lineage");
        let row = &all.setups.rows[0];
        assert_eq!(
            (row.n, row.harness.as_deref(), row.model.as_deref()),
            (2, Some("claude-code"), Some("sonnet"))
        );

        let live = ScoreboardView { lineage: "c".into(), live: true, ..Default::default() };
        let live_run = LiveRun {
            view: &live,
            seats_dir: &runs,
            started_ms: None,
            repo: None,
            attention: &runs.join(crate::attention_record::FILE),
        };
        let with_live =
            setups_cached(&LineageCache::default(), &runs, Some(live_run), &Filter::default());
        assert_eq!(with_live.lineages, 2);
        assert_eq!(with_live.setups.rows[0].n, 1, "c's archive is replaced by the live view");
    }

    #[test]
    fn a_ledger_reads_as_the_cost_wording_its_flags_give() {
        let note = Some("counts re-sent context".to_string());
        assert_eq!(spend_kind(true, &None, Some(0.3)), SpendKind::Priced);
        assert_eq!(
            spend_kind(true, &None, None),
            SpendKind::NotAvailable,
            "a priced vendor with no price"
        );
        assert_eq!(spend_kind(false, &None, None), SpendKind::TokensOnly);
        assert_eq!(spend_kind(false, &note, None), SpendKind::NotComparable);
    }

    #[test]
    fn a_seat_with_no_ledger_has_no_figure_and_a_run_that_did_not_subtract_is_not_available() {
        let gap = SeatSpend {
            pane: PaneId::Worker(1),
            harness: "gone".into(),
            model: None,
            spend: SeatSpendState::Gap { gap: SpendGap::Unavailable("none".into()) },
        };
        assert!(figures_of(&gap).is_empty());
        let money = |usd| Money { usd, note: None, tokens: Tokens::default() };
        let read = SeatSpend {
            pane: PaneId::Worker(2),
            harness: "claude-code".into(),
            model: None,
            spend: SeatSpendState::Read {
                unit: "list price".into(),
                priced: true,
                note: None,
                total: money(Some(1.0)),
                runs: vec![
                    RunMoney { run: "r1".into(), added: Some(money(Some(0.5))) },
                    RunMoney { run: "r2".into(), added: None },
                ],
                compactions: 0,
            },
        };
        let kinds: Vec<_> = figures_of(&read).iter().map(|f| (f.kind, f.usd)).collect();
        assert_eq!(kinds, [(SpendKind::Priced, Some(0.5)), (SpendKind::NotAvailable, None)]);
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn receipt_commit(commit: &str) -> ChainEntry {
        ChainEntry::Receipt {
            check: "c".into(),
            status: "exit 0".into(),
            branch: None,
            commit: Some(commit.into()),
            uncommitted: false,
            accepted: true,
            tail: None,
        }
    }

    #[test]
    fn the_detail_reads_availability_from_a_runs_record_and_collecting_without_one() {
        use fleetor_core::scoreboard::{Availability, Role};
        let runs = scratch("availability");
        archive_run(&runs, "a", None, "a", 0);
        archive_run(&runs, "b", None, "b", 0);
        let w1 = PaneId::Worker(1);
        let take = || ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None };
        let done = |n, run: &str| task(n, run, run, vec![(w1, take()), (w1, receipt_commit("c"))]);
        write_tasks(&runs, "a", &[done(1, "a")]);
        write_tasks(&runs, "b", &[done(1, "b")]);
        let record = [
            r#"{"ts":0,"pane":"worker-1","word":"working"}"#,
            r#"{"ts":60000,"pane":"worker-1","word":"rate-limited"}"#,
            r#"{"ts":120000,"pane":"worker-1","word":"working"}"#,
            r#"{"ts":600000,"pane":"worker-1","word":"working"}"#,
        ]
        .join("\n");

        let cache = LineageCache::default();
        let row = setups_cached(&cache, &runs, None, &Filter::default()).setups.rows.remove(0);
        let key = (Role::Worker, row.harness, row.model);
        let journal = runs.join("guardrail.jsonl");
        let read = || setup_detail_cached(&cache, &runs, None, &journal, &key, &Filter::default());
        assert_eq!(read().availability, Availability::Collecting, "no run recorded attention");

        std::fs::write(runs.join("a").join(crate::attention_record::FILE), record).unwrap();
        assert_eq!(
            read().availability,
            Availability::Read {
                rate_limited_ms: 60_000,
                errored_ms: 0,
                exited: 0,
                runs: 1,
                share: Some(0.1),
            },
            "the second run has no record and is not counted; the first was read past the cache"
        );
    }

    #[test]
    fn the_detail_checks_commits_against_trunk_and_reads_the_journal() {
        use crate::placement::{integration_branch, Layout, SessionsId};
        use fleetor_core::scoreboard::{Guardrail, Role, Survival};
        let root = scratch("detail");
        let runs = root.join("runs");
        let repo = scratch("detail-repo");
        git(&repo, &["init", "-b", "main"]);
        std::fs::write(repo.join("f"), "1").unwrap();
        git(&repo, &["add", "f"]);
        git(&repo, &["commit", "-m", "one"]);
        let landed = git(&repo, &["rev-parse", "HEAD"]);
        git(&repo, &["checkout", "-b", "side"]);
        std::fs::write(repo.join("f"), "2").unwrap();
        git(&repo, &["commit", "-am", "two"]);
        let stray = git(&repo, &["rev-parse", "HEAD"]);
        git(&repo, &["checkout", "main"]);
        // Integration lives only in fLeetor's clone (D-362).
        let clone = Layout::under(&root).clone_root(&repo);
        std::fs::create_dir_all(clone.parent().unwrap()).unwrap();
        git(&root, &["clone", "-q", repo.to_str().unwrap(), clone.to_str().unwrap()]);
        let branch = integration_branch(&repo, &SessionsId::new("a"));
        git(&clone, &["checkout", "-b", &branch, "main"]);
        std::fs::write(clone.join("g"), "3").unwrap();
        git(&clone, &["add", "g"]);
        git(&clone, &["commit", "-m", "three"]);
        let merged = git(&clone, &["rev-parse", "HEAD"]);

        archive_run(&runs, "a", None, "a", 0);
        let manifest = runs.join("a/manifest.json");
        let mut m: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
        m["run"]["target"] = repo.to_string_lossy().to_string().into();
        std::fs::write(&manifest, m.to_string()).unwrap();
        let w1 = PaneId::Worker(1);
        let take = || ChainEntry::TakenUp { note: None, files: vec![], approach: None, out: None };
        let done =
            |n, commit: &str| task(n, "a", "a", vec![(w1, take()), (w1, receipt_commit(commit))]);
        write_tasks(&runs, "a", &[done(1, &landed), done(2, &stray), done(3, &merged)]);

        let cache = LineageCache::default();
        let row = setups_cached(&cache, &runs, None, &Filter::default()).setups.rows.remove(0);
        assert_eq!(row.confirmed.k, 2, "trunk and integration count as landed; a side branch no");
        let key = (Role::Worker, row.harness, row.model);
        let journal = runs.join("guardrail.jsonl");
        let read =
            |journal: &Path, f: &Filter| setup_detail_cached(&cache, &runs, None, journal, &key, f);

        let d = read(&journal, &Filter::default());
        assert_eq!(d.n, 3);
        assert_eq!(d.context.survival, Survival::Reached { k: 1, n: 2 });
        assert!(d.tasks.iter().all(|t| !t.open_in_app), "an archived task has no page to open");
        assert_eq!(d.guardrail, Guardrail::NotAvailable, "no journal file is not zero");

        std::fs::write(&journal, "").unwrap();
        let d = read(&journal, &Filter::default());
        assert_eq!(d.guardrail, Guardrail::Read { blocks: 0, tasks: 3, latest: None });

        let line =
            r#"{"ts": 1, "pane": "worker-1", "tool": "Write", "paths": ["/x"], "level": "warn"}"#;
        std::fs::write(&journal, format!("{line}\nnot json\n")).unwrap();
        let Guardrail::Read { blocks, .. } = read(&journal, &Filter::default()).guardrail else {
            panic!("a readable journal is read");
        };
        assert_eq!(blocks, 1);

        let none = Filter { repo: Some("nowhere".into()), since_ms: None };
        assert_eq!(read(&journal, &none).n, 0);

        git(&repo, &["merge", "--no-ff", "-m", "land", "side"]);
        let row = setups_cached(&cache, &runs, None, &Filter::default()).setups.rows.remove(0);
        assert_eq!(row.confirmed.k, 3, "a later merge is seen past the cache");
    }

    /// A seat that changed harness keeps both counts, one that is up and idle is a
    /// zero, and one that closed having used nothing is not listed.
    #[test]
    fn run_tokens_lists_each_seats_harnesses() {
        let seats = std::env::temp_dir()
            .join(format!("fleetor-run-tokens-{}", fleetor_core::ids::new_id("t")));
        let write = |pane: &str, harness: &str, name: &str, line: String| {
            let sub = by_name(harness).unwrap().spec().transcript.subdir;
            let dir = seats.join(pane).join(sub);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(name), line).unwrap();
        };
        write(
            "worker-1",
            "opencode",
            "ses_a.jsonl",
            serde_json::json!({ "created": 2_000, "type": "session.step.ended",
                "data": { "tokens": { "input": 3, "output": 4 } } })
            .to_string(),
        );
        write(
            "worker-1",
            "claude-code",
            "s1.jsonl",
            serde_json::json!({ "type": "assistant", "timestamp": "2026-10-18T02:07:11.123Z",
                "message": { "id": "m1", "usage": { "input_tokens": 1, "output_tokens": 2 } } })
            .to_string(),
        );
        let state = |pane, to, harness: Option<&str>| {
            let event = FleetEvent::PaneState {
                pane,
                from: PaneState::Spawning,
                to,
                harness: harness.map(Into::into),
                mark: None,
                model: harness.map(|h| format!("{h}-model")),
            };
            (0, event)
        };
        let log = [
            state(PaneId::Orch, PaneState::Spawning, Some("codex")),
            state(PaneId::Worker(1), PaneState::Spawning, Some("opencode")),
            state(PaneId::Worker(1), PaneState::Spawning, Some("claude-code")),
            state(PaneId::Worker(1), PaneState::Live, None),
            state(PaneId::Worker(2), PaneState::Spawning, Some("claude-code")),
            state(PaneId::Worker(2), PaneState::Dead, None),
        ];
        let rows: Vec<_> = run_tokens(&seats, &log, 1_000)
            .into_iter()
            .map(|r| (r.pane, r.harness, r.model, r.tokens.input + r.tokens.output))
            .collect();
        let named = |h: &str| (h.to_string(), Some(format!("{h}-model")));
        let (codex, claude) = (named("codex"), named("claude-code"));
        assert_eq!(
            rows,
            [
                (PaneId::Orch, codex.0, codex.1, 0),
                (PaneId::Worker(1), claude.0, claude.1, 3),
                (PaneId::Worker(1), "opencode".to_string(), None, 7),
            ]
        );
    }
}
