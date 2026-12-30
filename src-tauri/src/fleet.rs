//! The embedded fleet: store, event bus, hub, and where the panes run (D-030).
//!
//! What this module was through Phase 2: a shell that spawned four headless
//! standby workers and bound a *dynamic* hub, so the lead's `assign` turned into a
//! supervised process. That apparatus is gone. In the TUI fleet there are no
//! headless workers — every agent is a live `claude` terminal, and the only thing
//! crossing the socket is a message.
//!
//! What is here now:
//!
//!  - the **store** and the live **event bus**, pumped to the webview by
//!    [`spawn_follower`] (unchanged, and the reason the feed still streams);
//!  - a plain [`Hub`] bound to the unix socket, whose pane ops are
//!    served by [`crate::deliver`] out of the real pty registry;
//!  - the **target** the fleet works on: the operator's repo if
//!    `~/.fleetor/config.json` names one, else a seeded [`testbed`];
//!  - [`spawn_pane`] — the one place the app asks [`crate::placement`] to bring a
//!    pane up, and hands what came back to the registry, the feed and the gauge.
//!
//! **What is deliberately not here any more (WP-21, D-075):** how a pane is
//! brought up, and where anything lives on disk. The bring-up was a long untested
//! match in this file with three shapes in it, beside a guardrail helper and a
//! brief helper only one of those shapes used; the locations were six free
//! functions each deriving the `~/.fleetor` tree from `$HOME` on its own. The first
//! is `placement::place`, reached once; the second is a [`Layout`] resolved at
//! bootstrap and held on [`Fleet`]. This module keeps the store, the bus, the hub,
//! the target, the operator's composer and the run commands.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use fleetor_core::brief::Startup;
use fleetor_core::event::{FleetEvent, NoticeLevel};
use fleetor_core::order::OrderView;
use fleetor_core::pane::{PaneEntry, PaneId, PaneState, Slot, DEFAULT_WORKERS};
use fleetor_core::seats::{SeatOptions, SeatPick};
use fleetor_core::wire::{Op, OpResult, OrderAction, SeatAction, TaskAction};
use fleetor_core::Store;
use fleetor_db::SqliteStore;
use fleetor_ipc::UnixTransport;
use fleetor_server::order::OrderPaths;
use fleetor_server::{AddedSeat, AppCommand, BroadcastStore, Hub, TaskContext};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, oneshot, Notify};

use crate::context_gauge::GaugeSources;
use crate::credential_source::{Gap, PlanOffer};
use crate::peers::PaneAncestry;
use crate::placement::{self, harness, Host, Layout, PaneSpec};
use crate::prompts::PaneContext;
use crate::pty::PaneRegistry;
use crate::{deliver, guardrail, prompts, runs, testbed};

/// Emitted for every appended event, in `seq` order, the moment it persists.
const EVENT_FLEET: &str = "fleet://event";
/// A launch's verdict passed: the UI drops the old run's state on this, so a
/// refused launch changes nothing on screen.
const EVENT_LAUNCHING: &str = "fleet://launching";
const EVENT_LAUNCH_STEP: &str = "fleet://launch-step";
/// The run a launch left behind is in History: its row is no longer archiving.
const EVENT_ARCHIVED: &str = "fleet://archived";
/// Chain entries from the fleet target's task store (D-100).
const EVENT_TASK: &str = "fleet://task";

/// One event as the webview sees it: the `seq` cursor plus the flattened
/// [`FleetEvent`] (its `#[serde(tag = "type")]` discriminator carries through, so
/// the UI matches on `type`).
#[derive(Serialize, Clone)]
pub struct WireEvent {
    seq: i64,
    #[serde(flatten)]
    event: FleetEvent,
}

/// What the UI gets back from a launch. The feed itself arrives
/// entirely over [`EVENT_FLEET`] — the follower replays history from 0 — so all
/// this carries is the cursor. It used to carry the board too; there is no board.
#[derive(Debug, Serialize)]
pub struct BootSnapshot {
    latest_seq: i64,
    /// Worker slots switched off (D-222), which the grid never spawns.
    off: Vec<String>,
    /// orch, then every live worker in slot order.
    seats: Vec<String>,
    /// Live seats suspended now (D-335): mounted, never spawned.
    suspended: Vec<String>,
}

/// The fleet's live configuration, surfaced to the top bar so it shows *facts*
/// rather than placeholders.
#[derive(Serialize, Clone)]
pub struct FleetConfig {
    /// The repo the fleet operates on (display name — the target's directory).
    target: String,
    /// Its full path, for the spend gate and the target picker.
    target_path: String,
    /// That repo's current git branch (best-effort).
    branch: String,
    /// The model in the orchestrator seat — the operator's own Opus.
    lead_model: String,
    /// A short, honest label for the quality gate workers pass through.
    gate: String,
    /// Uncommitted changes in the folder, which a fleet's clone does not carry (D-362).
    dirty: usize,
    /// The folder's HEAD commit, short; `None` outside git or before a first commit.
    head: Option<String>,
    /// Whether Start must first make a repository or a commit there (D-504).
    repo: placement::RepoState,
    /// The folder picked, inside `target_path`, when the fleet works on the whole
    /// repository around it (D-504).
    part: Option<String>,
}

// --- the start gate's seats (WP-25 #35; M1, M2, M3, M15, C23) -----------------

/// **One seat's choice: a harness and the model it starts with** (M1).
///
/// The selection unit is a *pair*, which is M1 unamended — not a harness alone and
/// not a named profile. Both halves travel together because a model name only means
/// something relative to the harness that would accept it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SeatChoice {
    /// The harness's [`harness::HarnessSpec`] name — the same string `manifest.json`
    /// records (M24) and the same one [`harness::by_name`] resolves. One spelling,
    /// three readers.
    pub harness: String,
    /// The model this seat starts with, or `None` for the seat's own default: the
    /// `default (your login)` sentinel (M2), where the vendor's own login chooses.
    pub model: Option<String>,
}

/// **What the operator picked, for every seat that may carry a choice** (C23).
///
/// The orchestrator and one or more worker seats, with no cap (D-498).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct FleetSeats {
    /// The operator's own seat.
    pub orch: SeatChoice,
    /// The fenced workers: index + 1 is the slot, and the list only grows while a
    /// fleet runs. `None` is an `off` seat (D-222): never spawned, never checked by
    /// the gate, never named in a brief.
    pub workers: Vec<Option<SeatChoice>>,
}

impl FleetSeats {
    /// The fleet nobody has picked yet: Claude Code everywhere, every seat on its
    /// sentinel.
    fn unpicked() -> Self {
        let claude = harness::claude_code().spec().name.to_string();
        let worker = SeatChoice { harness: claude.clone(), model: None };
        let workers = vec![Some(worker); DEFAULT_WORKERS as usize];
        Self { orch: SeatChoice { harness: claude, model: None }, workers }
    }

    /// The same selection, refused if it names something that cannot be placed.
    ///
    /// **Two checks, and neither is about models.** A harness name that no longer
    /// resolves is a fleet that cannot spawn, and a wrong number of workers is a
    /// fleet with a seat nobody chose for. A *model* that no longer exists is the
    /// other kind of problem entirely — it is real, it is #36's, and refusing it
    /// here would refuse it silently at the wrong moment.
    fn validated(self) -> Result<Self, String> {
        if self.workers.is_empty() {
            return Err("a fleet has at least one worker seat".into());
        }
        for seat in std::iter::once(&self.orch).chain(self.workers.iter().flatten()) {
            if seat.harness == "cursor" {
                return Err("cursor is no longer supported (D-238)".into());
            }
            if harness::by_name(&seat.harness).is_none() {
                let registered: Vec<&str> =
                    harness::registered().iter().map(|h| h.spec().name).collect();
                return Err(format!(
                    "`{}` is not a harness this build can place — the registered ones are {}",
                    seat.harness,
                    registered.join(", "),
                ));
            }
        }
        Ok(self)
    }

    /// The seats a past run ended with, each on what it ran (D-095, D-443). A
    /// worker the run never placed comes back off, and a recorded one comes back
    /// even if the gate has since switched it off. A seat on a harness this build
    /// lacks keeps the gate's pick, and the reopen gate refuses it anyway. An
    /// empty record changes nothing.
    fn with_recorded(
        mut self,
        recorded: &std::collections::BTreeMap<String, runs::PaneRecord>,
    ) -> Self {
        if recorded.is_empty() {
            return self;
        }
        let placeable = |pane: PaneId| {
            recorded
                .get(&pane.to_string())
                .filter(|rec| harness::by_name(&rec.harness).is_some())
                .map(|rec| SeatChoice { harness: rec.harness.clone(), model: rec.model.clone() })
        };
        if let Some(orch) = placeable(PaneId::Orch) {
            self.orch = orch;
        }
        // D-443: exactly the recorded workers, grown past the gate's count if orch added seats.
        let last = recorded
            .keys()
            .filter_map(|pane| pane.parse::<PaneId>().ok()?.slot())
            .max()
            .map_or(0, |slot| slot as usize);
        self.workers.resize(last.max(1), None);
        for (seat, slot) in self.workers.iter_mut().zip(1..) {
            let pane = PaneId::Worker(slot);
            *seat = match placeable(pane) {
                Some(choice) => Some(choice),
                None if recorded.contains_key(&pane.to_string()) => seat.take(),
                None => None,
            };
        }
        self
    }

    /// Every live worker, as orch names what it runs (D-507).
    fn running_workers(&self) -> Vec<fleetor_core::seats::RunningSeat> {
        self.live()
            .map(|(slot, seat)| fleetor_core::seats::RunningSeat {
                pane: PaneId::Worker(slot),
                run: SeatPick { harness: seat.harness.clone(), model: seat.model.clone() },
                at_limit: None,
            })
            .collect()
    }

    /// Worker `slot` runs `to` from its next spawn on; answers what it ran before.
    fn rerun(&mut self, slot: Slot, to: SeatPick) -> Option<SeatPick> {
        let seat = self.workers.get_mut(slot as usize - 1)?.as_mut()?;
        let was = std::mem::replace(seat, SeatChoice { harness: to.harness, model: to.model });
        Some(SeatPick { harness: was.harness, model: was.model })
    }

    /// Append one worker seat (D-247). Slots are never reused. `pick` gets the live
    /// worker count and answers with D-248's pick; with none, the seat copies the
    /// last live worker.
    fn add_seat(&mut self, pick: impl FnOnce(usize) -> Option<SeatChoice>) -> (Slot, SeatChoice) {
        let choice = pick(self.live().count()).unwrap_or_else(|| {
            self.live().last().map_or_else(
                || SeatChoice { harness: self.orch.harness.clone(), model: None },
                |(_, seat)| seat.clone(),
            )
        });
        self.workers.push(Some(choice.clone()));
        (self.workers.len() as Slot, choice)
    }

    /// The spec one seat places as, resolved against the registry.
    ///
    /// `None` for the operator, who carries no choice, so the caller keeps the arm
    /// it already had rather than growing a branch here.
    /// What orch's brief says each worker runs (D-123).
    fn worker_seats(&self) -> Vec<fleetor_core::brief::WorkerSeat> {
        self.live()
            .map(|(slot, seat)| fleetor_core::brief::WorkerSeat {
                pane: PaneId::Worker(slot),
                harness: seat.harness.clone(),
                model: seat.model.clone(),
            })
            .collect()
    }

    /// Every worker seat that is not `off`, with its slot (D-222).
    fn live(&self) -> impl Iterator<Item = (Slot, &SeatChoice)> {
        self.workers
            .iter()
            .zip(1..)
            .filter_map(|(seat, slot)| seat.as_ref().map(|seat| (slot, seat)))
    }

    /// Whether this pane is a worker slot with no live seat: `off` (D-222), or not
    /// in the list.
    fn is_off(&self, pane: PaneId) -> bool {
        match pane {
            PaneId::Worker(slot) => !self.live().any(|(live, _)| live == slot),
            _ => false,
        }
    }

    fn spec_for(&self, pane: PaneId) -> Option<PaneSpec> {
        let seat = match pane {
            PaneId::Orch => &self.orch,
            PaneId::Worker(slot) => {
                self.workers.get(usize::try_from(slot).ok()?.checked_sub(1)?)?.as_ref()?
            }
            PaneId::Operator => return None,
        };
        let harness = harness::by_name(&seat.harness)?;
        let placed = match pane {
            PaneId::Orch => PaneSpec::orch(harness),
            // Every worker runs on the operator's login (D-118).
            PaneId::Worker(slot) => PaneSpec::worker(slot, harness),
            _ => return None,
        };
        Some(match &seat.model {
            Some(model) => placed.with_model(model),
            None => placed,
        })
    }
}

// --- what a click will cost, and what would refuse it (WP-25 #36) -------------
//
// Three properties live in this section, and they are together because they are
// three readings of one value: the [`FleetSeats`] the pickers write and
// [`spawn_pane`] places against (M15). None of them can be computed from a seat
// alone — each needs what the harnesses reported about *this machine* — and all
// three fail silently if they are wrong, which is why the spec singles them out:
//
//  1. a seat on a harness that is not logged in must **refuse the start**, so the
//     operator never watches a pane spawn into a login prompt (story 11);
//  2. the cost line must say what **each** harness will actually spend, with C9's
//     orchestrator/worker split intact rather than flattened to "it will spend
//     tokens" (story 12);
//  3. a model the harness's own catalog no longer lists must **fall back with a
//     visible notice rather than spawn** (story 14).
//
// **The model half is here and only here.** `FleetSeats::validated` deliberately
// checks harness names and seat count and not models (#35), because a model needs
// the live catalog and `validated` has no reading to check one against. Splitting
// the model rule across the two would have put its quiet half in the function that
// looks like it handles validation.

/// The orchestrator's sentinel, in the one place both sides read it (M2).
///
/// A *seat* default rather than a model name — `None` on the wire — so it keeps
/// reachable exactly the command the orchestrator ran before the pickers existed:
/// the operator's own login, naming no model at all. `ui/src/fleet/types.ts` spells
/// the same string and `tests/gate_refusal.rs` fails if the two drift, because a
/// fallback that named a different default on each side would be invisible.
pub const DEFAULT_YOUR_LOGIN: &str = "default (your login)";

/// **One seat the fleet will not start with, and why** (story 11).
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct StartRefusal {
    /// The seat, by the label its picker row wears.
    seat: String,
    /// The harness that seat is on.
    harness: String,
    /// The vendor's own sentence about this machine — the operator's only
    /// actionable line, so it is carried verbatim rather than summarised.
    reason: String,
}

/// **What one harness will actually spend, in one role** (story 12, C9).
///
/// One line per *role*, not per seat: four workers on one harness spend one
/// credential in one way, and four identical sentences would be the gate padding a
/// single-screen cost statement into something nobody reads to the end of.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct CostLine {
    /// Which seats this sentence is about — `orchestrator`, `worker seats 1 and 3`.
    seats: String,
    /// The harness those seats are on.
    harness: String,
    /// The whole sentence, assembled in [`orchestrator_cost`] or [`worker_cost`].
    sentence: String,
}

/// **A model the harness's own catalog does not list, and what the seat fell back
/// to** (story 14).
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ModelFallback {
    seat: String,
    harness: String,
    /// The model that was asked for and is not there any more.
    asked: String,
    /// The words the row now shows — the seat's own default, spelled the way the
    /// row spells it rather than as `null`.
    fell_back_to: String,
}

/// **What a click will do, read off the seats that will place** (M15).
///
/// Computed in Rust and rendered by the interface rather than derived on both
/// sides. The gate's summary and the rule that refuses a start are then the same
/// answer to the same question: an interface that re-derived "can this start" from
/// the same inputs would be a second implementation of the rule, and the one that is
/// wrong is the one somebody reads.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct StartVerdict {
    /// Empty exactly when the fleet may start. Non-empty is a refusal, not a
    /// warning: the interface disables the button and [`fleet_launch`] refuses.
    refusals: Vec<StartRefusal>,
    /// One sentence per harness per role, in seat order.
    cost: Vec<CostLine>,
    /// What was quietly replaced, said out loud.
    fallbacks: Vec<ModelFallback>,
    /// **How many seats are about to spend the operator's plan, before Start**
    /// (#49, C75) — `None` when none are.
    ///
    /// **A count and not a flag**, because the number is the thing an operator
    /// has to weigh: fleetor applies no per-pane budget anywhere, so four seats on
    /// one subscription is four uncapped consumers and one seat is one. It is
    /// separate from the [`cost`](Self::cost) lines rather than folded into them
    /// because those are per-harness and this is per-fleet — a mixed fleet has two
    /// cost sentences and still exactly one answer to "how many".
    plan_seats: Option<String>,
}

/// The reading for one harness by name, or `None` when this build has no such
/// harness at all.
fn reading_for<'a>(
    readings: &'a [harness::HarnessReadiness],
    name: &str,
) -> Option<&'a harness::HarnessReadiness> {
    readings.iter().find(|reading| reading.harness.name == name)
}

/// **The operator's half of C9's split, as one sentence** (story 12).
///
/// The orchestrator runs the operator's *own* login and the provider that login
/// resolved — inherited and displayed, never picked (C2 as amended by C9) — so a
/// turn in this seat spends whatever that credential bills. On a subscription that
/// is the operator's own quota, which is precisely the warning "it will spend
/// tokens" does not carry.
///
/// **No plan tier is promised anywhere in it.** The shape comes from
/// `AccountShape::display`, which reports what the vendor's diagnostic said and
/// nothing more (C14 as narrowed by C58) — so a tier can only appear here if a
/// vendor reported one, and none does today.
fn orchestrator_cost(harness: &str, reading: Option<&harness::HarnessReadiness>) -> String {
    use harness::{AccountShape, LoginState};
    let (shape, bills) = match reading.map(|r| &r.login) {
        Some(LoginState::LoggedIn(account)) => (
            account.display(),
            match account {
                AccountShape::SubscriptionPlan { .. } => "your own subscription quota".to_string(),
                AccountShape::ApiKey => "the key that login stores".to_string(),
                AccountShape::CustomProvider { name, .. } => format!("whatever {name} bills"),
            },
        ),
        // Not logged in, unreadable, or a harness this build does not have. The row
        // above and — for the two that refuse — the refusal say which; this sentence
        // still has to be true, so it names no shape it did not read.
        _ => ("credential unread".to_string(), "whatever that credential bills".to_string()),
    };
    let provider = match reading.and_then(|r| r.provider.as_deref()) {
        Some(provider) => format!(", on {provider}"),
        None => String::new(),
    };
    format!(
        "{harness} in the orchestrator seat runs your own login ({shape}){provider}. \
         Turns there spend {bills}."
    )
}

/// **What the worker seats on one harness spend, as one sentence** (story 12).
///
/// **No plan tier is promised** (C14 as narrowed by C58): "your own login" is
/// what fleetor knows, and the tier is a thing only a vendor's diagnostic may say.
fn worker_cost(harness: &str, seats: &str) -> String {
    format!(
        "{harness} in {seats} runs your own {harness} login, copied into each pane at \
         spawn. Turns there spend your own subscription quota. fleetor applies \
         no per-pane budget, and a seat that exhausts your quota stops responding \
         rather than reporting an error."
    )
}

/// **What a worker seat is refused with when its harness has no readable login.**
///
/// It carries the harness's own [`LoginInstruction`] (C72), the one thing the
/// operator can act on.
///
/// [`LoginInstruction`]: harness::LoginInstruction
fn credential_gap(harness: &str, gap: Gap) -> String {
    let Gap::NoLogin = gap;
    let how = match harness::by_name(harness).map(|h| &h.spec().login) {
        Some(login) => {
            let then = login.then.map(|t| format!(" and {t}")).unwrap_or_default();
            format!(": run `{}`{then}, then press Re-check logins", login.command)
        }
        None => String::new(),
    };
    format!("no {harness} login was readable on this machine{how}")
}

/// `worker seat 3`, `worker seats 1 and 2`, `all 4 worker seats`.
fn worker_seat_phrase(slots: &[Slot], all: usize) -> String {
    if slots.len() == all && all > 1 {
        return format!("all {all} worker seats");
    }
    let named: Vec<String> = slots.iter().map(|slot| slot.to_string()).collect();
    match named.split_last() {
        None => "no worker seat".to_string(),
        Some((last, [])) => format!("worker seat {last}"),
        Some((last, rest)) => format!("worker seats {} and {last}", rest.join(", ")),
    }
}

/// The label a seat wears on its picker row, which is the label a refusal, a cost
/// line and a fallback all name it by. One spelling, four readers.
fn seat_label(pane: PaneId) -> String {
    match pane {
        PaneId::Orch => "orchestrator".to_string(),
        PaneId::Worker(slot) => format!("worker {slot}"),
        other => other.to_string(),
    }
}

impl StartVerdict {
    /// **What this fleet would do if the operator clicked now.**
    ///
    /// Every worker seat is described and, if it cannot start, refused.
    fn for_seats(
        seats: &FleetSeats,
        readings: &[harness::HarnessReadiness],
        fallbacks: Vec<ModelFallback>,
        offer: &PlanOffer,
    ) -> Self {
        let orch = &seats.orch;
        let orch_reading = reading_for(readings, &orch.harness);
        let mut refusals = Vec::new();
        let mut plan_slots: Vec<Slot> = Vec::new();
        let mut cost = vec![CostLine {
            seats: seat_label(PaneId::Orch),
            harness: orch.harness.clone(),
            sentence: orchestrator_cost(&orch.harness, orch_reading),
        }];
        for reason in refusal_for(orch_reading).into_iter().chain(posture_refusal(orch_reading)) {
            refusals.push(StartRefusal {
                seat: seat_label(PaneId::Orch),
                harness: orch.harness.clone(),
                reason,
            });
        }

        // Grouped by harness, in first-seat order.
        let mut grouped: Vec<(String, Vec<Slot>)> = Vec::new();
        for (slot, seat) in seats.live() {
            match grouped.iter_mut().find(|(name, _)| name == &seat.harness) {
                Some((_, slots)) => slots.push(slot),
                None => grouped.push((seat.harness.clone(), vec![slot])),
            }
            let reading = reading_for(readings, &seat.harness);
            let cannot_log_in = refusal_for(reading);
            // The vendor's own sentence stands alone when it already refuses.
            let no_login = match cannot_log_in {
                Some(_) => None,
                None => offer.gap_for(&seat.harness).map(|gap| credential_gap(&seat.harness, gap)),
            };
            for reason in cannot_log_in.into_iter().chain(posture_refusal(reading)).chain(no_login)
            {
                refusals.push(StartRefusal {
                    seat: seat_label(PaneId::Worker(slot)),
                    harness: seat.harness.clone(),
                    reason,
                });
            }
        }
        for (name, slots) in grouped {
            let phrase = worker_seat_phrase(&slots, seats.workers.len());
            plan_slots.extend(slots.iter().copied());
            cost.push(CostLine {
                seats: phrase.clone(),
                sentence: worker_cost(&name, &phrase),
                harness: name,
            });
        }

        // **Said once per fleet, and only when it is true.** A sentence that
        // appeared reading "0 seats" every launch is a sentence an operator stops
        // reading, which is the failure this one exists to avoid.
        plan_slots.sort_unstable();
        let plan_seats = (!plan_slots.is_empty()).then(|| {
            format!(
                "{} will spend your own plan. fleetor applies no per-pane budget, and an \
                 exhausted plan looks like an idle pane rather than an error.",
                match plan_slots.len() {
                    1 => format!("1 of the {} worker seats", seats.workers.len()),
                    n if n == seats.workers.len() => format!("All {n} worker seats"),
                    n => format!("{n} of the {} worker seats", seats.workers.len()),
                }
            )
        });

        Self { refusals, cost, fallbacks, plan_seats }
    }

    /// The refusal as one sentence, or `None` when the fleet may start.
    ///
    /// Assembled here rather than at the two call sites so the operator reads the
    /// same words whether the interface stopped them or [`fleet_launch`] did.
    fn why_it_will_not_start(&self) -> Option<String> {
        if self.refusals.is_empty() {
            return None;
        }
        let each: Vec<String> = self
            .refusals
            .iter()
            .map(|refused| {
                // An em dash rather than "which": the vendor's own line is a whole
                // sentence ("~/.claude.json records no completed `claude` login"),
                // and a conjunction in front of one reads as a grammar bug in the
                // gate rather than as a quotation of the harness.
                format!("{} is on `{}` — {}", refused.seat, refused.harness, refused.reason)
            })
            .collect();
        Some(format!(
            "the fleet will not start: {}. Put those seats on a harness that can take one, or \
             log in and press Re-check logins.",
            each.join("; "),
        ))
    }
}

/// Why a seat on `name` cannot spawn, or `None`.
///
/// The two arms are one rule read from two ends: a harness this build does not
/// register at all, and one it registers that this machine cannot log into. The
/// first is what [`FleetSeats::validated`] already refuses to *store*; it is
/// repeated here because a stored selection can outlive the build that stored it.
fn refusal_for(reading: Option<&harness::HarnessReadiness>) -> Option<String> {
    match reading {
        None => Some("no harness by that name is registered in this build".to_string()),
        Some(reading) => reading.refusal(),
    }
}

/// **Why a seat on this harness would spawn under a containment nobody chose, or
/// `None`** (WP-25 #37; C8).
///
/// The posture tripwire's one call site. Everything it knows is
/// [`harness::HarnessReadiness::posture_disagreements`]'s; what this adds is the
/// decision that a disagreement is a **refusal** rather than a warning, and the
/// reason is the failure class the whole arc is shaped around: a fleet that spawns
/// clean and cannot talk, or can talk and cannot write, with nothing on screen to
/// say so. By the time a pane is up, the only evidence is silence.
///
/// **One sentence per seat, not one per key.** Every disagreeing key is named
/// inside it — that is acceptance criterion 4 and it is the actionable half — but
/// three keys times five seats would be fifteen refusals for one broken vendor
/// release, and a refusal nobody reads to the end of is a refusal that did not
/// happen.
///
/// **It goes through `StartRefusal` rather than beside it**, so the interface needs
/// no new wire: `StartGate.tsx` already renders every refusal and disables Start on
/// a non-empty list, and [`fleet_launch`] already refuses on the same list. A
/// second channel would have been a second implementation of "may this fleet start",
/// which is the disagreement M15 exists to prevent.
///
/// **A harness this build does not register produces nothing here**, because
/// [`refusal_for`] has already refused it by name and a second sentence about a
/// fleet that is already stopped tells the operator nothing new.
fn posture_refusal(reading: Option<&harness::HarnessReadiness>) -> Option<String> {
    let reading = reading?;
    let disagreements = reading.posture_disagreements();
    if disagreements.is_empty() {
        return None;
    }
    let each: Vec<String> =
        disagreements.iter().map(harness::PostureDisagreement::sentence).collect();
    Some(format!(
        "the containment fleetor writes is not the containment `{}` resolved. {}",
        reading.invoked,
        each.join(" "),
    ))
}

/// **A model the harness's own catalog does not list, replaced by the seat's own
/// default and named out loud** (story 14).
///
/// The gate is the last moment a retired model id can be a sentence instead of a
/// dead pane: `--model` reaches the vendor at spawn, and by then the operator has
/// been told the fleet started. So the selection that will place is settled here,
/// where the live catalog is, and the substitution is reported rather than done
/// quietly — a gate that silently ran a different model than the row showed is the
/// same lie M15 refuses about harnesses.
///
/// Every seat is checked (D-126). A harness with a list checks against it; one with
/// none (Claude Code) drops a slug it does not recognise, and codex keeps a name
/// typed by hand.
fn settle_models(
    mut seats: FleetSeats,
    readings: &[harness::HarnessReadiness],
) -> (FleetSeats, Vec<ModelFallback>) {
    let mut fallbacks = Vec::new();
    let panes = std::iter::once(PaneId::Orch).chain((1..).map(PaneId::Worker));
    let all =
        std::iter::once(Some(&mut seats.orch)).chain(seats.workers.iter_mut().map(Option::as_mut));
    for (pane, seat) in panes.zip(all) {
        let Some(seat) = seat else { continue };
        let Some(asked) = seat.model.clone() else { continue };
        let Some(reading) = reading_for(readings, &seat.harness) else { continue };
        let stands = if reading.models.is_empty() {
            seat.harness != harness::claude_code().spec().name
                || crate::placement::claude_code::claude_code_recognises(&asked)
        } else {
            reading.models.iter().any(|model| model.slug == asked)
        };
        if stands {
            continue;
        }
        fallbacks.push(ModelFallback {
            seat: seat_label(pane),
            harness: seat.harness.clone(),
            asked,
            fell_back_to: DEFAULT_YOUR_LOGIN.to_string(),
        });
        seat.model = None;
    }
    (seats, fallbacks)
}

/// **What each harness reports about this machine, held for the gate** (C58).
///
/// **Held rather than re-probed, and the mutex is the whole of the waiting.** The
/// probe costs a subprocess per harness and, for codex, a live provider reachability
/// request measured at about 1.4 s — so it may run once, it may not run on the path
/// between a click and a pty, and two callers arriving together must produce one
/// probe rather than two. A `Mutex` held *across* the probe gives all three: the
/// second caller blocks until the first has finished, then finds the answer already
/// there. That is deliberate, not a lock held too long.
///
/// **This is not [`Host`] kept at bootstrap**, and the distinction is D13's. The
/// spawn path still discovers the machine at every spawn and never reads this; what
/// is cached here is the *gate's* reading, which exists because the operator is
/// waiting on one screen and not because anything wanted a snapshot.
#[derive(Default)]
struct HarnessGate(Mutex<Option<Vec<harness::HarnessReadiness>>>);

/// One reading of the harnesses, and the sentences it produced for the feed.
type HarnessReading = (Vec<harness::HarnessReadiness>, Vec<(NoticeLevel, String)>);

impl HarnessGate {
    /// What the harnesses said, probing once if nobody has yet.
    ///
    /// Returns the notices too, and empty ones when the answer was already there:
    /// the operator is told what a probe found at the moment it finds it, and a
    /// cached read has found nothing new to say.
    fn read(&self) -> HarnessReading {
        let mut held = self.held();
        match held.as_ref() {
            Some(known) => (known.clone(), Vec::new()),
            None => {
                let (fresh, notices) = probe_the_harnesses();
                *held = Some(fresh.clone());
                (fresh, notices)
            }
        }
    }

    /// **Ask again, whatever is held** — the re-check button (M17, user story 10).
    ///
    /// The operator pressing it has just logged in from another terminal, and that
    /// is a fact no cached answer can contain. Re-rendering a held snapshot here
    /// would be the control that looks like it worked and did nothing.
    fn refresh(&self) -> HarnessReading {
        let mut held = self.held();
        let (fresh, notices) = probe_the_harnesses();
        *held = Some(fresh.clone());
        (fresh, notices)
    }

    /// Forget what is held, without paying for a new reading.
    ///
    /// Called when the target changes: codex resolves trust and project identity
    /// against a directory (C34), so a fleet pointed somewhere else has been told
    /// about a machine in a state it is no longer in. Invalidating costs nothing and
    /// the next [`Self::read`] pays for the truth, which is the right way round —
    /// the operator who just retyped a path is not the one waiting on a probe.
    fn invalidate(&self) {
        *self.held() = None;
    }

    /// The cell, recovered from a poisoned lock rather than propagated.
    ///
    /// A panic inside the probe must not turn every later gate render into an error:
    /// what is behind this mutex is a cache, and the worst a poisoned one can hold
    /// is a stale reading the re-check button already exists to replace.
    fn held(&self) -> std::sync::MutexGuard<'_, Option<Vec<harness::HarnessReadiness>>> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// **Where the start gate's two answers live — before there is a fleet to hold
/// them** (WP-25 #36).
///
/// The gate is the screen that runs *before* [`fleet_launch`], and both of the
/// things it renders from are things a fleet that does not exist yet cannot own:
/// what each harness reports about this machine, and which harness and model the
/// operator put on each seat. #35 hung both off [`Fleet`], where [`fleet_gate`]
/// could only ever answer `no fleet is running` — the pickers were unreachable in
/// the one state they exist for, and nothing failed a compile or a run to say so.
///
/// They live here instead, managed for the app's lifetime, and [`Fleet`] holds **the
/// same `Arc`** rather than a second copy of the values. That is the idiom
/// [`Target`] already uses in this file, for the identical reason:
/// two copies of one fact means the copy that is wrong is the one somebody reads.
#[derive(Default)]
pub struct GateHold {
    /// What each harness reports about this machine, probed once (C58).
    harnesses: HarnessGate,
    /// What the operator picked, which is what a click will spawn.
    ///
    /// `None` until something asks. The fleet nobody has picked yet is a function of
    /// the launch configuration's worker model, which is resolved from `prompts/`
    /// rather than known here — so the default is built by the first reader that has
    /// one to hand, and never guessed.
    seats: Mutex<Option<FleetSeats>>,
    /// **Sentences from a probe that ran before there was a feed to put them on.**
    ///
    /// The gate probes at app launch, when no store exists; the Activity feed is
    /// opened by [`fleet_launch`]. Without this the operator's first reading of
    /// their own machine — including the caveat about what a passing check does not
    /// prove — would be discovered and then dropped.
    pending: Mutex<Vec<(NoticeLevel, String)>>,
    /// The seats came from `--launch` (D-221), so the UI must not restore remembered
    /// picks over them.
    from_spec: AtomicBool,
    /// The last pre-fill the gate offered, recorded with the run it launches (D-248).
    picks: Mutex<BTreeMap<String, crate::seat_pick::Pick>>,
    /// The Scoreboard rows that pre-fill read, so `fleet seat add` picks from the
    /// same evidence without reading the Scoreboard on the delivery loop (D-331).
    rows: Mutex<Vec<fleetor_core::scoreboard::SetupRow>>,
    /// The next fleet's limits (D-259).
    limits: Mutex<crate::limits::Limits>,
    /// Hosts the operator added for the next fleet's workers, beside D-233's (D-263).
    hosts: Mutex<Vec<String>>,
}

impl GateHold {
    pub(crate) fn mark_from_spec(&self) {
        self.from_spec.store(true, Ordering::Relaxed);
    }

    /// What is picked right now, defaulting to the fleet nobody has picked yet.
    fn seats(&self) -> FleetSeats {
        self.held().get_or_insert_with(FleetSeats::unpicked).clone()
    }

    /// Record a selection and hand back what is now stored.
    fn store_seats(&self, seats: FleetSeats) -> FleetSeats {
        let mut held = self.held();
        *held = Some(seats.clone());
        seats
    }

    /// Probe the harnesses if nobody has, keeping the sentences for the next feed.
    /// Slow, so it runs off the main thread and before the fleet lock (D-491).
    pub(crate) fn warm(&self) {
        let mut held = self.harnesses.held();
        if held.is_none() {
            let (fresh, notices) = probe_the_harnesses();
            self.remember(notices);
            *held = Some(fresh);
        }
    }

    /// The harnesses this machine can seat, from the probe the gate already ran.
    fn available(&self) -> Vec<crate::seat_pick::Available> {
        let (readings, _) = self.harnesses.read();
        readings
            .iter()
            .filter(|r| r.login.can_take_a_seat())
            .map(|r| crate::seat_pick::Available {
                name: r.harness.name.to_string(),
                orchestrator: r.harness.takes_the_operators_seat(),
            })
            .collect()
    }

    /// The same harnesses with the models each accepts and its Scoreboard record (D-507).
    fn offered(
        &self,
        rows: &[fleetor_core::scoreboard::SetupRow],
    ) -> Vec<fleetor_core::seats::HarnessOption> {
        let (readings, _) = self.harnesses.read();
        let record = |harness: &str| {
            rows.iter()
                .filter(|r| r.role == fleetor_core::scoreboard::Role::Worker)
                .filter(|r| r.harness.as_deref() == Some(harness))
                .map(|r| fleetor_core::seats::ModelRecord {
                    model: r.model.clone(),
                    accepted: r.confirmed.k,
                    tasks: r.confirmed.n,
                })
                .collect()
        };
        readings
            .iter()
            .filter(|r| r.login.can_take_a_seat())
            .map(|r| fleetor_core::seats::HarnessOption {
                harness: r.harness.name.to_string(),
                models: r.models.iter().map(|m| m.slug.clone()).collect(),
                at_limit: false,
                record: record(r.harness.name),
            })
            .collect()
    }

    /// Keep what a probe said until there is a feed for it.
    fn remember(&self, notices: Vec<(NoticeLevel, String)>) {
        self.pending().extend(notices);
    }

    /// Everything kept, handed over once.
    fn take_pending(&self) -> Vec<(NoticeLevel, String)> {
        std::mem::take(&mut *self.pending())
    }

    /// Recovered from a poisoned lock rather than propagated, for the reason
    /// [`HarnessGate::held`] gives: a panic in a probe must not wedge the gate.
    fn held(&self) -> std::sync::MutexGuard<'_, Option<FleetSeats>> {
        self.seats.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn pending(&self) -> std::sync::MutexGuard<'_, Vec<(NoticeLevel, String)>> {
        self.pending.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The gate's one reading of the machine, with the sentences it produced.
///
/// The sentences and the conditions are placement's (`Host::harness_notices`); every
/// caller here does the emit and nothing more, exactly as `machine_notices` is used
/// on the spawn path.
fn probe_the_harnesses() -> HarnessReading {
    let host = Host::discover_for_the_gate();
    let notices = host.harness_notices();
    (host.harnesses, notices)
}

/// One harness as the start gate offers it — the facts beside the model (M17, C14).
#[derive(Serialize, Clone)]
pub struct HarnessOffer {
    /// The harness's name, which is also the value a [`SeatChoice`] carries.
    name: String,
    /// The program name as invoked, resolved on the operator's own `PATH`.
    invoked: String,
    /// **Which of the four states this machine is in**, as one word the interface
    /// switches on. The spellings are mirrored in `ui/src/fleet/types.ts` and the
    /// two lists are pinned against each other by `tests/gate_pickers.rs` — a fifth
    /// state added on one side and not the other renders as nothing at all.
    status: &'static str,
    /// The account shape, where this machine is logged in (C14 as narrowed by C58 —
    /// the *shape*, never a plan tier).
    account: Option<String>,
    /// **Why this harness cannot take a seat, in the vendor's own words.** Present
    /// for every state but `logged-in`, and rendered *inline beside the disabled
    /// option* rather than in place of it: a supported feature must never look
    /// unimplemented (user story 9).
    reason: Option<String>,
    /// **What a passing check does not prove** (#34's caveat, M17's twin). Present
    /// exactly when this machine looks logged in, because that is the only state
    /// where an unqualified green would mislead anybody.
    caveat: Option<&'static str>,
    /// **What the operator can do about it** (#51) — the move out of the state
    /// `reason` describes, which until this ticket was a dead end.
    ///
    /// Computed by `HarnessReadiness::login_guidance` off `HarnessSpec::login`, so
    /// the card renders whatever the harness declared and a third one registered
    /// tomorrow needs no interface edit. `None` for a harness that is logged in and
    /// for one that is not installed, where `reason` already carries the only
    /// actionable sentence there is.
    guidance: Option<LoginHelp>,
    /// The vendor's own version string.
    version: Option<String>,
    /// The provider the vendor resolved — a fact, never a control (C2, C9).
    provider: Option<String>,
    /// What the vendor's own catalog resolution offers, in the vendor's order. Empty
    /// is an answer: the gate offers no list and the operator types a name.
    models: Vec<ModelOffer>,
    /// Whether the `PATH` name and the vendor binary behind it agreed (C47). `false`
    /// with a resolved binary means a wrapper is injecting flags, and what a pane
    /// runs under is not what this row describes.
    readings_agree: bool,
    /// The vendor binary the `PATH` name resolved to, absolutely (C47).
    resolved: Option<String>,
    /// Whether this harness may run the orchestrator seat.
    orchestrator: bool,
}

/// One model a harness would accept, as the vendor names it.
#[derive(Serialize, Clone)]
pub struct ModelOffer {
    slug: String,
    display_name: String,
}

/// **The way out of a harness that cannot take a seat**, in the shape the card
/// renders (#51).
///
/// Three slots and no verdict word: the interface lays out whichever are present and
/// switches on nothing. `harness::LoginGuidance` decided which of the three shapes
/// this machine is in, and it decided it once.
#[derive(Serialize, Clone)]
pub struct LoginHelp {
    /// Why the operator rather than fleetor is the one who has to act.
    sentence: String,
    /// What to type. Absent when no command would help.
    command: Option<&'static str>,
    /// The second step, for a harness whose login lives inside what `command`
    /// starts.
    then: Option<&'static str>,
    /// The environment variable to set, for the shape no command fixes.
    variable: Option<String>,
}

impl From<harness::LoginGuidance> for LoginHelp {
    fn from(guidance: harness::LoginGuidance) -> Self {
        Self {
            sentence: guidance.sentence,
            command: guidance.command,
            then: guidance.then,
            variable: guidance.variable,
        }
    }
}

/// **The whole of what the start gate renders from** (M15).
///
/// One value, so the pickers and the summary cannot be reading two things. The
/// summary is generated from `seats`, and `seats` is what [`spawn_pane`] places
/// against — that is the chain M15 asks for, and it has no branch in it.
#[derive(Serialize, Clone)]
pub struct GateState {
    /// Every registered harness, offered or refused, **never filtered**.
    harnesses: Vec<HarnessOffer>,
    /// What is currently picked, which is what a click will spawn.
    seats: FleetSeats,
    /// **What a click will cost and whether it is allowed at all** (#36), computed
    /// from `seats` above and the same readings `harnesses` was built from.
    ///
    /// On the gate's own value rather than derived by the interface, so the summary
    /// the operator reads and the rule [`fleet_launch`] enforces are one answer.
    verdict: StartVerdict,
    /// Which harnesses this machine has a readable operator login for.
    harnesses_with_a_login: Vec<String>,
    /// The seats came from `--launch` (D-221): the gate's restore leaves them alone.
    from_spec: bool,
}

impl HarnessOffer {
    /// One harness's readiness, in the shape the interface reads.
    ///
    /// **The four status words are decided here and nowhere else.** `unreadable` is
    /// deliberately not a refusal (C14): a vendor that changed its report format is
    /// a working installation the gate could not parse, and treating that as "logged
    /// out" would refuse a seat on the strength of a parse error.
    fn from(readiness: &harness::HarnessReadiness) -> Self {
        use harness::LoginState;
        let (status, account, reason) = match &readiness.login {
            LoginState::LoggedIn(shape) => ("logged-in", Some(shape.display()), None),
            LoginState::NoCredential { summary, .. } => {
                ("no-credential", None, Some(summary.clone()))
            }
            // The sentence is `harness::not_on_the_path`'s rather than this file's,
            // because the start refusal says the same thing about the same machine
            // (#36) and an operator told two different things about one installation
            // trusts neither.
            LoginState::NotInstalled => {
                ("not-installed", None, Some(harness::not_on_the_path(&readiness.invoked)))
            }
            LoginState::Unreadable { why } => ("unreadable", None, Some(why.clone())),
        };
        let models = readiness
            .models
            .iter()
            .map(|m| ModelOffer { slug: m.slug.clone(), display_name: m.display_name.clone() })
            .collect();
        Self {
            name: readiness.harness.name.to_string(),
            invoked: readiness.invoked.clone(),
            status,
            account,
            reason,
            caveat: readiness.login.caveat(),
            guidance: readiness.login_guidance().map(LoginHelp::from),
            version: readiness.version.clone(),
            provider: readiness.provider.clone(),
            models,
            readings_agree: readiness.readings_agree,
            resolved: readiness.resolved.as_ref().map(|p| p.display().to_string()),
            orchestrator: readiness.harness.takes_the_operators_seat(),
        }
    }
}

/// The live backend, built by a [`launch`] and dropped by the next one or by quit. Owns the tokio runtime the follower, hub, and delivery loop run on.
struct Fleet {
    rt: Runtime,
    store: Arc<dyn Store>,
    /// The fleet target's task store (D-100); `None` if it would not open.
    tasks: Option<Arc<dyn Store>>,
    /// Fired on window close so the hub stops serving and unlinks its socket.
    shutdown: Arc<Notify>,
    config: FleetConfig,
    /// Fixed at launch (D-099): the gate's target for a fresh fleet, the
    /// recorded one for a reopen. Editing the gate's target never moves it.
    ///
    /// **The handoff watch holds a clone of this same cell, not a copy of its
    /// value** (D14) — see [`Target`] for what that fixed.
    target: Target,
    /// The seats this fleet places: the gate's settled picks for a fresh launch,
    /// the run's recorded ones for a reopen (D-095), plus what orch adds (D-247).
    /// Editing the gate afterwards describes the next fleet, never this one.
    seats: Arc<Mutex<FleetSeats>>,
    /// Seats whose process orch or the operator stopped (D-335); `spawn_pane` refuses them.
    suspended: Arc<Mutex<HashSet<PaneId>>>,
    /// Seats moved in this run (D-508): they start fresh, never on a recorded session.
    moved: Arc<Mutex<HashSet<PaneId>>>,
    /// The id this run is archived under and its lineage's seat directory, which
    /// differ on a reopen. Neither is shared with any other run or lineage.
    /// Held for the task store (D-099, Coordination D).
    #[allow(dead_code)]
    run_id: String,
    #[allow(dead_code)]
    sessions: placement::SessionsId,
    /// The briefs and launch settings every pane spawns with, from `prompts/`
    /// and the operator's `~/.fleetor/prompts/`. Resolved once for the same
    /// reason the target is: a fleet whose panes were briefed from two revisions
    /// of a file being edited is not a fleet anyone can reason about.
    context: PaneContext,
    /// Where each worker's own transcript lives, recorded at spawn — the WP-04
    /// live gauge's source of truth. Empty until a worker has actually spawned.
    gauges: Arc<GaugeSources>,
    /// The run's limits (D-259): the gate's for a fresh launch, then the approved order's.
    limits: Arc<Mutex<crate::limits::Limits>>,
    /// A clone of the sender [`Hub`] was built with. `fleet_roster` sends
    /// [`AppCommand::Roster`] into it directly — the identical op the CLI's
    /// `fleet roster` reaches over the socket — so the UI's poll and the CLI
    /// converge on the one place ([`deliver::spawn_delivery`]'s `Roster` arm)
    /// that samples gauges and guards the once-per-session Notice.
    app: mpsc::UnboundedSender<AppCommand>,
    /// Where this fleet lives on disk (D1, D-075). **Resolved once, at bootstrap,
    /// and held**: the state root cannot move under a running fleet, and every
    /// command that reaches for a path while the fleet is up now reads the value
    /// the panes were placed against rather than re-deriving one from `$HOME`.
    ///
    /// **[`Host`] is deliberately not here beside it (D13).** The layout is where
    /// this installation writes and that is fixed for the session; the host is what
    /// the machine has, and that changes while the session runs — a rustup
    /// installed mid-session, an `.env` saved, a `fleet` binary built. Caching it
    /// would make those invisible until relaunch, which is the exact staleness D13
    /// exists to avoid, and it would do so silently. [`spawn_pane`] discovers it per
    /// spawn instead: a handful of filesystem checks, six times a session.
    layout: Layout,
    /// The routing hub, held so the operator's composer can call it (WP-07).
    ///
    /// The human has no pane and therefore no socket to dial, but their
    /// messages must take the same route a pane's do or "operator → pane rides
    /// the existing path unmodified" is a claim rather than a fact.
    /// [`fleet_send`] calls `Hub::handle` with `from: PaneId::Operator` — the
    /// identical function `Hub::serve_conn` calls after reading a `Hello`, with
    /// the socket the only thing missing.
    hub: Arc<Hub>,
    /// Records the panes' attention changes until the fleet's panes are torn down.
    recorder: Option<crate::attention_record::Recorder>,
}

/// Managed Tauri state: at most one embedded fleet.
#[derive(Default)]
pub struct FleetState(Mutex<Option<Fleet>>);

/// The repo the fleet works on — **one value, shared by everything that reads it**
/// (WP-21, D14).
///
/// [`build`] sets it once and [`spawn_pane`] reads it, through one cell rather
/// than two copies.
///
/// A poisoned lock hands back the value anyway, since a target nobody can read
/// is a fleet that cannot spawn.
#[derive(Clone)]
struct Target(Arc<Mutex<PathBuf>>);

impl Target {
    fn new(path: PathBuf) -> Self {
        Self(Arc::new(Mutex::new(path)))
    }

    /// What the fleet is pointed at right now.
    fn get(&self) -> PathBuf {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// **Archive the session that ended, as the app opens** (D-085).
///
/// Rotation used to run only inside [`fleet_launch`], so the session the operator
/// had just closed was still the live slot on the start gate — not a History row —
/// and "reopen the app, go back to what I was doing" found nothing to click. Called
/// from `setup` straight after `orphans::sweep`, so the panes that wrote the slot
/// are gone before it is frozen, and before anything could open it: bootstrap is
/// the slot's only opener, and it still rotates too (a reopen archives the fleet
/// being left there).
///
/// The notices wait on the gate, drained onto the feed by bootstrap — there is no
/// feed yet, and "previous run archived" is worth saying rather than dropping.
pub fn archive_previous_run(gate: &GateHold) {
    let layout = Layout::for_operator();
    archive_previous_run_under(&layout.shell(), &runs::runs_dir(layout.root()), gate);
}

fn archive_previous_run_under(shell: &Path, runs_dir: &Path, gate: &GateHold) {
    gate.remember(runs::rotate(shell, runs_dir, fleetor_core::time::now_ms()));
}

// --- locations ----------------------------------------------------------------

/// The operator's own layout: `~/.fleetor` and everything under it.
///
/// **The tree itself is [`Layout`], and since D-075 this is the only free function
/// left that names it.** There were six — `fleetor_dir`, `shell_dir`,
/// `testbed_dir`, `config_path`, `socket_path` and this one — each an accessor on
/// `Layout::for_operator()` wearing a different name, kept while the improvised
/// bring-up sequence still called them. The sequence is gone, so they are: a
/// running fleet reads [`Fleet::layout`], and the handful of commands that run
/// before bootstrap (the start gate's configuration, the History list, the orphan
/// sweep) call this and then one accessor, which is one spelling
/// of where a thing lives rather than six.
pub(crate) fn layout() -> Layout {
    Layout::for_operator()
}

/// The target named in `~/.fleetor/config.json`, if there is a usable one.
/// `Ok(None)` means nothing is configured (the ordinary first-run case); `Err`
/// means something *is* configured and can't be used, which the operator has to
/// be told about rather than silently working somewhere else. A folder inside a bigger
/// repository answers as that repository (D-504).
fn configured_target(layout: &Layout) -> Result<Option<PathBuf>, String> {
    Ok(picked_target(layout)?.map(|picked| whole_repository(&picked).unwrap_or(picked)))
}

fn whole_repository(folder: &Path) -> Option<PathBuf> {
    placement::whole_repository(folder, std::env::var_os("HOME").map(PathBuf::from).as_deref())
}

/// The folder the config names, as the operator picked it.
fn picked_target(layout: &Layout) -> Result<Option<PathBuf>, String> {
    let path = layout.config_file();
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("could not read {}: {e}", path.display())),
    };
    let Some(target) = parse_target(&text).map_err(|e| format!("{}: {e}", path.display()))? else {
        return Ok(None);
    };
    if !target.is_dir() {
        return Err(format!("target {} is not a directory", target.display()));
    }
    Ok(Some(target))
}

/// Pull the `target` out of config text. `Ok(None)` for a config that simply
/// doesn't set one; `Err` only for text that isn't JSON at all — a typo'd config
/// must not read as "no target configured". Kept pure so it is unit-tested
/// without touching the filesystem.
fn parse_target(text: &str) -> Result<Option<PathBuf>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("not valid JSON ({e})"))?;
    let Some(target) = value.get("target") else { return Ok(None) };
    let Some(s) = target.as_str() else {
        return Err("\"target\" must be a path string".to_string());
    };
    let s = s.trim();
    Ok((!s.is_empty()).then(|| PathBuf::from(s)))
}

// --- launch (D-099) -----------------------------------------------------------

/// What a launch brings up: a new fleet on the gate's picks, or a past run.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum LaunchSource {
    /// `label` names the run from the start; without one it is named from its log.
    Fresh {
        #[serde(default)]
        label: Option<String>,
    },
    Reopen {
        id: String,
    },
}

/// Why a launch brought no fleet up. `torn_down` is false for a refusal at the
/// verdict, which leaves whatever was running exactly as it was.
#[derive(Debug, Clone, Serialize)]
pub struct LaunchFailure {
    pub reason: String,
    pub torn_down: bool,
}

/// What a launch is doing, for the steps on screen (D-491).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum LaunchStep {
    /// Reading each harness's login and models.
    Checking,
    /// Stopping and saving the fleet that is running.
    Closing,
    /// Setting up the project's copy and the seats.
    Opening,
}

/// What a launch tells the webview.
enum Signal {
    Step(LaunchStep),
    /// The verdict passed and the old fleet is down; the new log is not open
    /// yet, so everything after this belongs to the new run.
    Launching,
    /// The background finish of the run this launch staged is done.
    Archived,
    Event(WireEvent),
    /// One chain entry from the task store, on its own pipe.
    Task(WireEvent),
}

/// How a [`Signal`] reaches the webview; `false` once nobody is listening. A
/// callback rather than an `AppHandle`, so [`launch`] runs without a window.
type FeedEmit = Arc<dyn Fn(Signal) -> bool + Send + Sync>;

/// What the verdict settled, and what the rest of the launch builds from.
struct LaunchPlan {
    seats: FleetSeats,
    /// The run to reopen and the target it recorded. `None` on a fresh launch.
    reopen: Option<(String, Option<PathBuf>)>,
    label: Option<String>,
    probe_notices: Vec<(NoticeLevel, String)>,
}

/// **The one way a fleet comes up** (D-099): verdict, teardown, archive, build.
/// Replaces `fleet_bootstrap` and `run_reopen`.
///
/// On a blocking thread: a synchronous command holds the window's own thread, and a
/// `Runtime` may not be dropped on an async one (D-096, D-491).
#[tauri::command]
pub async fn fleet_launch(
    app: AppHandle,
    source: LaunchSource,
) -> Result<BootSnapshot, LaunchFailure> {
    tauri::async_runtime::spawn_blocking(move || {
        let feed = app.clone();
        let emit: FeedEmit = Arc::new(move |signal| match signal {
            Signal::Step(step) => feed.emit(EVENT_LAUNCH_STEP, step).is_ok(),
            Signal::Launching => feed.emit(EVENT_LAUNCHING, ()).is_ok(),
            Signal::Archived => feed.emit(EVENT_ARCHIVED, ()).is_ok(),
            Signal::Event(event) => feed.emit(EVENT_FLEET, event).is_ok(),
            Signal::Task(event) => feed.emit(EVENT_TASK, event).is_ok(),
        });
        let (state, registry) = (app.state::<FleetState>(), app.state::<Arc<PaneRegistry>>());
        let gate = app.state::<Arc<GateHold>>();
        launch(&state, &registry, &gate, Layout::for_operator(), &plan_offer(), source, emit)
    })
    .await
    .unwrap_or_else(|e| Err(LaunchFailure { reason: format!("launch: {e}"), torn_down: true }))
}

/// [`fleet_launch`] with no Tauri state, so a test drives it over a scratch layout.
///
/// **The order is the contract.** Nothing is touched before the verdict, so a
/// launch that was never going to work costs the running fleet nothing. A launch
/// issued while another is in flight waits on the fleet lock behind it.
fn launch(
    state: &FleetState,
    registry: &Arc<PaneRegistry>,
    gate: &GateHold,
    layout: Layout,
    offer: &PlanOffer,
    source: LaunchSource,
    emit: FeedEmit,
) -> Result<BootSnapshot, LaunchFailure> {
    let refused = |reason: String| LaunchFailure { reason, torn_down: false };
    let failed = |reason: String| LaunchFailure { reason, torn_down: true };
    emit(Signal::Step(LaunchStep::Checking));
    gate.warm();
    // A pane mid-placement writes the live `run.json`; it finishes before the slot
    // is archived. Same order as `spawn_pane`: placing, then the fleet.
    let _placing = PLACING.lock().map_err(|e| refused(e.to_string()))?;
    let mut slot = state.0.lock().map_err(|e| refused(e.to_string()))?;

    let plan = verdict(&layout, gate, offer, &source).map_err(refused)?;
    if slot.is_some() {
        emit(Signal::Step(LaunchStep::Closing));
    }
    teardown(&mut slot, registry);
    // On every launch, and after the teardown so no event of the old fleet can
    // follow it.
    emit(Signal::Launching);
    emit(Signal::Step(LaunchStep::Opening));
    let started_ms = fleetor_core::time::now_ms();
    let (shell, runs_dir) = (layout.shell(), runs::runs_dir(layout.root()));
    let (staged, staging) = runs::stage(&shell, &runs_dir, started_ms);
    let built = build(layout, registry, gate, plan, started_ms, staging, emit.clone())
        .and_then(|fleet| snapshot(&fleet).map(|snap| (fleet, snap)));
    let feed =
        built.as_ref().ok().map(|(fleet, _)| (fleet.rt.handle().clone(), fleet.store.clone()));
    if let Some(id) = staged {
        finish_in_background(shell, runs_dir, id, feed, emit);
    }
    let (fleet, snap) = built.map_err(failed)?;
    *slot = Some(fleet);
    Ok(snap)
}

/// Hand the staged run's finish to a thread, so its cost never delays the new
/// fleet. Its notices go on the new fleet's feed through that fleet's own
/// runtime, so nothing here can hold a store open past its teardown; a fleet
/// already gone by then simply never hears them.
fn finish_in_background(
    shell: PathBuf,
    runs_dir: PathBuf,
    id: String,
    feed: Option<(tokio::runtime::Handle, Arc<dyn Store>)>,
    emit: FeedEmit,
) {
    let (done, finished) = tokio::sync::oneshot::channel::<Vec<(NoticeLevel, String)>>();
    if let Some((rt, store)) = feed {
        rt.spawn(async move {
            for (level, text) in finished.await.unwrap_or_default() {
                note(&store, level, &text);
            }
        });
    }
    std::thread::spawn(move || {
        let _ = done.send(runs::finish(&shell, &runs_dir, &id));
        emit(Signal::Archived);
    });
}

/// **Whether this launch can start, decided before anything is torn down**
/// (WP-25 #36, R8). A seat on a harness this machine cannot log into would come up
/// on a login prompt; a reopen whose sessions or target are gone would kill the
/// live fleet for nothing.
fn verdict(
    layout: &Layout,
    gate: &GateHold,
    offer: &PlanOffer,
    source: &LaunchSource,
) -> Result<LaunchPlan, String> {
    let runs_dir = runs::runs_dir(layout.root());
    let cannot_open =
        |id: &str, why: String| format!("\u{201c}{id}\u{201d} can\u{2019}t be opened: {why}");
    let reopen = match source {
        LaunchSource::Fresh { .. } => None,
        LaunchSource::Reopen { id } => {
            if let Some(why) = runs::reopen_blocker_for(&runs_dir, id) {
                return Err(cannot_open(id, why));
            }
            let target = runs::recorded_target(&runs_dir, id);
            if let Some(gone) = target.as_ref().filter(|t| !t.is_dir()) {
                let why = format!("its target {} is no longer a folder", gone.display());
                return Err(cannot_open(id, why));
            }
            Some((id.clone(), target, runs::recorded_panes(&runs_dir, id)))
        }
    };

    // The gate has almost always probed already; a launch reached without a
    // reading pays for the probe here.
    let (readings, probe_notices) = gate.harnesses.read();
    // A reopen places what the run recorded, not what the gate holds (D-095).
    let asked = match &reopen {
        Some((_, _, recorded)) => gate.seats().with_recorded(recorded),
        None => gate.seats(),
    };
    // Settled first, so a model the vendor no longer lists has already fallen
    // back rather than reaching a `--model` flag (story 14).
    let (settled, model_fallbacks) = settle_models(asked, &readings);
    // A fresh launch writes what it settled back into the gate; a reopen leaves
    // the gate's selection for the next new fleet.
    let seats = if reopen.is_some() { settled } else { gate.store_seats(settled) };
    let start = StartVerdict::for_seats(&seats, &readings, model_fallbacks, offer);
    if let Some(why) = start.why_it_will_not_start() {
        return Err(match source {
            LaunchSource::Fresh { .. } => why,
            LaunchSource::Reopen { id } => cannot_open(id, why),
        });
    }
    let label = match source {
        LaunchSource::Fresh { label } => {
            label.as_deref().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string)
        }
        LaunchSource::Reopen { .. } => None,
    };
    Ok(LaunchPlan {
        seats,
        reopen: reopen.map(|(id, target, _)| (id, target)),
        label,
        probe_notices,
    })
}

/// Kill every pane and drop the live fleet, which closes its store and frees
/// `state.db` for the archive. The one teardown: launch and quit both call it.
///
/// The runtime goes before the hub can unlink its socket, so the socket is
/// removed here.
fn teardown(slot: &mut Option<Fleet>, registry: &Arc<PaneRegistry>) {
    if let Some(fleet) = slot.as_mut() {
        drop(fleet.recorder.take());
    }
    crate::needs_you::open(None);
    if let Ok(mut slot) = ORDER_HUB.lock() {
        *slot = None;
    }
    crate::limits::set_live(None);
    crate::pty::kill_all(registry);
    if let Some(fleet) = slot.take() {
        fleet.shutdown.notify_one();
        let socket = fleet.layout.socket();
        drop(fleet);
        let _ = std::fs::remove_file(socket);
    }
}

/// Bring the new fleet up in the empty live slot: seed it for a reopen, open the
/// store, fix the target and seats, start the hub.
fn build(
    layout: Layout,
    registry: &Arc<PaneRegistry>,
    gate: &GateHold,
    plan: LaunchPlan,
    started_ms: i64,
    archived: Vec<(NoticeLevel, String)>,
    emit: FeedEmit,
) -> Result<Fleet, String> {
    let dir = layout.shell();
    let runs_dir = runs::runs_dir(layout.root());
    std::fs::create_dir_all(&dir).map_err(|e| format!("create shell dir: {e}"))?;

    // Resolved once per fleet, for the reason the target is.
    let mut context = PaneContext::resolve(&prompts::override_dir(layout.root()));

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("start runtime: {e}"))?;

    // **A reopen is this same path with a seeded slot** (WP-27, R2): the archive
    // has just emptied it and nothing has opened it yet.
    let (reopened, recorded_target) = match plan.reopen {
        Some((id, target)) => (Some(runs::seed_reopen(&dir, &runs_dir, &id)?), target),
        None => (None, None),
    };
    let no_recorded_target = reopened.is_some() && recorded_target.is_none();

    // The observability core: real store, wrapped once so every append publishes.
    let bcast = Arc::new(BroadcastStore::new(Arc::new(
        SqliteStore::open(&dir.join("state.db")).map_err(|e| format!("open store: {e}"))?,
    )));
    let store: Arc<dyn Store> = bcast.clone();

    spawn_follower(&rt, bcast.clone(), emit.clone(), Signal::Event);

    for (level, text) in &archived {
        note(&store, *level, text);
    }

    // **Fixed here for the fleet's life** (D-099). A reopen runs against the
    // target it recorded and writes no config; a run that recorded none, like a
    // fresh launch, takes the gate's.
    let target = match recorded_target {
        Some(target) => {
            note(&store, NoticeLevel::Info, &format!("target: {}", target.display()));
            target
        }
        None => resolve_target(&layout, &store)?,
    };
    if no_recorded_target {
        note(
            &store,
            NoticeLevel::Warn,
            &format!(
                "this run recorded no target, so it reopened on the gate\u{2019}s: {}",
                target.display()
            ),
        );
    }
    let config = fleet_config_for(&target);
    // The hosts the operator added on the first screen join `[fence] host` (D-263).
    for host in gate.hosts.lock().map(|h| h.clone()).unwrap_or_default() {
        if !context.launch.fence_hosts.contains(&host) {
            context.launch.fence_hosts.push(host);
        }
    }

    // What the gate's probe said before there was a feed, and what this launch's
    // own probe said if nothing had probed.
    for (level, text) in gate.take_pending().into_iter().chain(plan.probe_notices) {
        note(&store, level, &text);
    }

    // **Which seat directory this run's panes live in** (WP-27, R4). A fresh run
    // gets its own; a reopened one inherits its lineage's, which is what lets its
    // panes resume in place with no copy.
    let run_id = runs::new_run_id(&dir, &runs_dir, started_ms);
    let sessions = match &reopened {
        Some(r) => r.sessions.clone(),
        None => placement::SessionsId::new(run_id.clone()),
    };
    let parent = reopened.as_ref().map(|r| r.parent.as_str());
    // Every fleet works in fleetor's clone of the target; a reopen does not refresh it (D-362).
    let operator_home = std::env::var_os("HOME").map(PathBuf::from);
    let (_, made) =
        placement::ensure_project(&layout, &target, operator_home.as_deref(), reopened.is_none())?;
    for text in made.into_iter().chain(placement::ensure_fleet(&layout, &target, &sessions)?) {
        note(&store, NoticeLevel::Info, &text);
    }
    let clone = layout.clone_root(&target);
    let integration = placement::integration_branch(&target, &sessions);
    runs::begin_as(
        &dir,
        &run_id,
        started_ms,
        &target,
        &sessions,
        parent,
        Some((&clone, &integration)),
    );
    if reopened.is_none() && !gate.from_spec.load(Ordering::Relaxed) {
        let picked = gate.picks.lock().map(|p| p.clone()).unwrap_or_default();
        runs::record_picked(&dir, picked);
    }
    if let Some(label) = &plan.label {
        runs::record_label(&dir, label);
    }
    context.sessions = sessions.clone();
    // A pure function of the target (R26): the spawn path renders briefs from a
    // worktree and cannot recover the target from one.
    context.branch_prefix = placement::worker_branch_prefix(&target, &sessions);
    // Which session each seat reopens (R6), through the lineage: a reopen quit
    // before its panes registered still knows its seats. Empty on a fresh launch.
    context.resume = match &reopened {
        Some(r) => runs::lineage_session_ids(&runs_dir, &r.parent),
        None => Default::default(),
    };
    // Read at each launch, so the toggle takes effect at the next session start.
    // A reopen follows the setting too (D-109).
    context.startup = match (reopened.is_some(), startup_tasks_at(&layout.config_file())) {
        (false, false) => Startup::Ask,
        (false, true) => Startup::Resume,
        (true, false) => Startup::ReopenedAsk,
        (true, true) => Startup::ReopenedResume,
    };
    if let Some(r) = &reopened {
        note(
            &store,
            NoticeLevel::Info,
            &format!(
                "reopened from run {} — {} of {} seats resume their own session",
                r.parent,
                context.resume.len(),
                1 + plan.seats.live().count()
            ),
        );
    }

    for (level, text) in &context.notices {
        note(&store, *level, text);
    }

    // The hub↔app seam: the hub routes, the app owns the terminals. Unbounded on
    // purpose — a bounded channel would make a busy fleet block a send (D-034).
    let (app_tx, app_rx) = mpsc::unbounded_channel();
    let gauges = Arc::new(GaugeSources::default());
    let seats = Arc::new(Mutex::new(plan.seats));
    // A reopen's log is its parent's, so seats it ended with suspended stay so (D-335).
    let suspended = Arc::new(Mutex::new(suspended_in(store.as_ref(), &running(&seats))));
    let moved: Arc<Mutex<HashSet<PaneId>>> = Arc::default();
    let rows = gate.rows.lock().map(|r| r.clone()).unwrap_or_default();
    let (worktrees, branches) = (layout.clone(), (target.clone(), sessions.clone()));
    deliver::spawn_delivery(
        &rt,
        registry.clone(),
        app_rx,
        store.clone(),
        gauges.clone(),
        RunningSeats {
            add: seat_adder(seats.clone(), gate.available(), rows.clone()),
            offered: gate.offered(&rows),
            gauges: gauges.clone(),
            seats: seats.clone(),
            suspended: suspended.clone(),
            moved: moved.clone(),
            registry: registry.clone(),
            place: Box::new(move |slot| {
                let (target, sessions) = &branches;
                let branch = placement::worker_branch(target, sessions, slot);
                match git_tip(&worktrees.worktree(target, sessions, slot)) {
                    Some(tip) => format!("{branch} @ {tip}"),
                    None => branch,
                }
            }),
        },
    );
    // The hub takes its own clone; `fleet_roster` sends into the original (see the
    // `Fleet::app` doc).
    // The fleet target's task store, never the gate's (D-099, Coordination B).
    let tasks: Option<Arc<dyn Store>> = open_task_store(&layout, &target, &store).map(|tasks| {
        spawn_follower(&rt, tasks.clone(), emit, Signal::Task);
        tasks as Arc<dyn Store>
    });
    let ctx = TaskContext { run: run_id.clone(), lineage: sessions.to_string() };
    let (hub, shutdown) = spawn_hub(
        &rt,
        store.clone(),
        tasks.clone().map(|t| (t, ctx)),
        app_tx.clone(),
        layout.socket(),
        registry.clone(),
        Some(OrderPaths {
            file: layout.shell().join(crate::runs::ORDER_FILE),
            standing: Some(layout.target_dir(&target).join(fleetor_core::standing_orders::FILE)),
        }),
    );
    let hub = hub.with_suspended(suspended.lock().unwrap_or_else(|e| e.into_inner()).clone());

    // The write guardrail's own feed (WP-17), started with the run and emptied by it.
    spawn_guardrail_feed(&rt, store.clone(), &dir);

    crate::needs_you::open(Some(dir.join(crate::needs_you::FILE)));
    crate::limits::clear(&dir);
    let limits = Arc::new(Mutex::new(gate.limits.lock().map(|l| *l).unwrap_or_default()));
    let live = Arc::new(crate::limits::Live::new(limits.clone()));
    crate::limits::set_live(Some(live.clone()));
    spawn_limits(
        &rt,
        LimitWatch {
            store: store.clone(),
            tasks: tasks.clone(),
            gauges: gauges.clone(),
            live,
            shell: dir.clone(),
            run: run_id.clone(),
            started_ms,
        },
    );

    if let Ok(mut slot) = ORDER_HUB.lock() {
        *slot = Some((hub.clone(), rt.handle().clone()));
    }
    crate::needs_you::on_resolved("amend:", decide_amendment);
    Ok(Fleet {
        rt,
        store,
        tasks,
        suspended,
        moved,
        shutdown,
        config,
        target: Target::new(target),
        seats,
        run_id,
        sessions,
        context,
        recorder: Some(crate::attention_record::Recorder::start(
            dir.join(crate::attention_record::FILE),
            registry.clone(),
            gauges.clone(),
            std::time::Duration::from_millis(crate::attention_record::ATTENTION_SAMPLE_MS),
        )),
        gauges,
        limits,
        app: app_tx,
        layout,
        hub,
    })
}

/// Append one seat to the running fleet: orch's pick (D-507), or else D-248's from
/// what the gate read at launch (D-331). The pane spawns through
/// [`spawn_pane`] like any other.
fn seat_adder(
    seats: Arc<Mutex<FleetSeats>>,
    available: Vec<crate::seat_pick::Available>,
    rows: Vec<fleetor_core::scoreboard::SetupRow>,
) -> impl Fn(Option<SeatPick>) -> AddedSeat + Send + 'static {
    move |asked| {
        let pick = |spread| {
            if let Some(SeatPick { harness, model }) = asked {
                return Some(SeatChoice { harness, model });
            }
            let role = fleetor_core::scoreboard::Role::Worker;
            crate::seat_pick::pick_seat(role, &available, &rows, spread)
                .map(|p| SeatChoice { harness: p.harness, model: p.model })
        };
        let (slot, choice) = running(&seats).add_seat(pick);
        AddedSeat { pane: PaneId::Worker(slot), harness: choice.harness, model: choice.model }
    }
}

/// What the app does with the running fleet's seats (D-247, D-335).
struct RunningSeats<A> {
    add: A,
    /// What the gate could seat at launch (D-331); only the limits are read again.
    offered: Vec<fleetor_core::seats::HarnessOption>,
    gauges: Arc<GaugeSources>,
    seats: Arc<Mutex<FleetSeats>>,
    suspended: Arc<Mutex<HashSet<PaneId>>>,
    moved: Arc<Mutex<HashSet<PaneId>>>,
    registry: Arc<PaneRegistry>,
    /// Where a worker's work sits, `<branch> @ <commit>`.
    place: Box<dyn Fn(Slot) -> String + Send>,
}

impl<A: Fn(Option<SeatPick>) -> AddedSeat + Send + 'static> deliver::SeatOps for RunningSeats<A> {
    fn add(&self, picks: Vec<SeatPick>) -> Result<Vec<AddedSeat>, String> {
        if picks.is_empty() {
            return Ok(vec![(self.add)(None)]);
        }
        let options = self.options();
        picks.iter().try_for_each(|pick| options.can_start(pick))?;
        Ok(picks.into_iter().map(|pick| (self.add)(Some(pick))).collect())
    }

    fn options(&self) -> SeatOptions {
        let usage = crate::plan_usage::read(&self.gauges);
        let reached = |harness: &str| usage.iter().any(|u| u.reached && u.harness == harness);
        let mut harnesses = self.offered.clone();
        harnesses.iter_mut().for_each(|h| h.at_limit = reached(&h.harness));
        let mut workers = running(&self.seats).running_workers();
        for w in &mut workers {
            w.at_limit = crate::plan_usage::at_limit(&self.gauges, w.pane);
        }
        SeatOptions { harnesses, workers }
    }

    fn suspend(&self, pane: PaneId) -> Result<String, String> {
        let PaneId::Worker(slot) = pane else {
            return Err(format!("{pane} is not a worker seat"));
        };
        if running(&self.seats).is_off(pane) {
            return Err(format!("{pane} is not a seat in this fleet"));
        }
        if !self.suspended.lock().unwrap_or_else(|e| e.into_inner()).insert(pane) {
            return Err(format!("{pane} is already suspended"));
        }
        // A pane that already exited has nothing to stop.
        let _ = self.registry.kill(pane);
        Ok((self.place)(slot))
    }

    fn resume(&self, pane: PaneId) -> Result<(), String> {
        if !self.suspended.lock().unwrap_or_else(|e| e.into_inner()).remove(&pane) {
            return Err(format!("{pane} is not suspended"));
        }
        Ok(())
    }

    /// The handover is kept before anything stops, so a move that cannot write one
    /// leaves the worker as it was.
    fn move_to(
        &self,
        pane: PaneId,
        to: SeatPick,
        handover: fleetor_core::Handover,
    ) -> Result<SeatPick, String> {
        let PaneId::Worker(slot) = pane else {
            return Err(format!("{pane} is not a worker seat"));
        };
        self.options().can_move(pane, &to)?;
        let source =
            self.gauges.source(pane).ok_or_else(|| format!("{pane} has not started yet"))?;
        crate::handover::write(handover, &source)?;
        let was = running(&self.seats)
            .rerun(slot, to)
            .ok_or_else(|| format!("{pane} is not a seat in this fleet"))?;
        self.moved.lock().unwrap_or_else(|e| e.into_inner()).insert(pane);
        let _ = self.registry.kill(pane);
        self.gauges.retire(pane);
        Ok(was)
    }
}

/// The live seats the log leaves suspended: each one's last suspend or resume wins.
fn suspended_in(store: &dyn fleetor_core::Store, seats: &FleetSeats) -> HashSet<PaneId> {
    let mut out = HashSet::new();
    for (_, event) in store.events_since(0).unwrap_or_default() {
        match event {
            FleetEvent::SeatSuspended { pane, .. } => out.insert(pane),
            FleetEvent::SeatResumed { pane, .. } => out.remove(&pane),
            _ => false,
        };
    }
    out.retain(|&pane| !seats.is_off(pane));
    out
}

/// The short commit `dir` is checked out at.
fn git_tip(dir: &Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(dir)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8(out.stdout).ok()?.trim().to_string()).filter(|s| !s.is_empty())
}

/// The running fleet's seats. A poisoned lock still hands them back.
fn running(seats: &Mutex<FleetSeats>) -> std::sync::MutexGuard<'_, FleetSeats> {
    seats.lock().unwrap_or_else(|e| e.into_inner())
}

// --- panes --------------------------------------------------------------------

/// Bring one pane up and hand it to the registry.
///
/// **Every pane kind that can exist comes up through [`crate::placement`]**
/// (WP-21). That module owns the order — cwd, config seed, guardrail, notices,
/// command — against a [`Layout`] and a [`Host`] handed to it, so the identical
/// code path runs in a test against a scratch directory.
///
/// **What is left here is four lines of wiring and one refusal (D-075):** the
/// `PaneId` this pane's `PaneSpec` is, the name with nothing to spawn, and putting
/// what placement returned where it goes — the notices on the feed, the gauge
/// source in the map, the command in the registry. It knows no step of the
/// sequence and no path under `~/.fleetor`. Adding a pane kind is a variant in
/// `PaneSpec` and an arm in `place`, not a new branch here.
///
/// **The L1 re-seed requirement is met structurally, and now entirely inside
/// [`placement::place`].** `hasTrustDialogAccepted` is keyed by absolute project
/// path, so a fleet pointed at a new target needs its seed re-applied for every
/// pane cwd — otherwise all four workers sit on a trust dialog while every `fleet
/// send` reports success. Seeding inside the placement that also chooses the cwd,
/// rather than at the target picker, means that can only be got wrong by deleting
/// a line, not by forgetting a code path.
/// The spec for a pane the gate offers no choice for.
///
/// **The operator arm is the one `spawn_pane` always had**, lifted out whole when
/// the picked seats moved above it, and matched exhaustively rather than with a
/// wildcard so a new pane kind still has to say what places it.
///
/// The other is the one this ticket added: a seat the gate *does* carry a choice
/// for, whose choice would not resolve. `FleetSeats::spec_for` refuses rather than
/// substituting — a fleet that quietly placed a different harness than the gate
/// promised is the failure M15 exists to prevent — and `fleet_set_seats` is what
/// stops such a value being stored. This arm is the belt to that pair of braces.
fn spec_without_a_choice(pane: PaneId, seats: &FleetSeats) -> Result<PaneSpec, String> {
    match pane {
        // Never spawnable, and refused here rather than left to fail somewhere
        // deeper: there is no command to run for a human, no cwd that is theirs, and
        // no config dir to seed. WP-07's "the operator is never spawnable or
        // killable" is this arm plus the fact that nothing in the UI offers the
        // button (`pty_kill` on a name with no pty already answers "operator is not
        // running").
        PaneId::Operator => {
            let why = "the operator is a participant, not a pane — there is nothing to spawn";
            Err(why.to_string())
        }
        PaneId::Orch | PaneId::Worker(_) => {
            let named = match pane {
                PaneId::Orch => seats.orch.harness.clone(),
                _ => seats.live().map(|(_, s)| s.harness.as_str()).collect::<Vec<_>>().join("/"),
            };
            Err(format!(
                "no registered harness answers to `{named}`, so this seat cannot be placed",
            ))
        }
    }
}

static PLACING: Mutex<()> = Mutex::new(());

pub(crate) fn spawn_pane(
    fleet: &FleetState,
    registry: &Arc<PaneRegistry>,
    pane: PaneId,
    rows: u16,
    cols: u16,
) -> Result<(), String> {
    // Placement writes files the panes share (`run.json`, the worktrees), so it is
    // one pane at a time. The lock is dropped before the wake, which takes seconds
    // and runs for every pane at once (D-096).
    let placing = PLACING.lock().map_err(|e| e.to_string())?;
    // StrictMode's second mount, or a caller racing the first: nothing to place.
    if registry.is_up(pane)? {
        return Ok(());
    }
    let (target, layout, store, mut context, gauges, seats, moved) = {
        let guard = fleet.0.lock().map_err(|e| e.to_string())?;
        let f = guard.as_ref().ok_or("fleet not bootstrapped")?;
        if f.suspended.lock().unwrap_or_else(|e| e.into_inner()).contains(&pane) {
            let slot = pane.to_string().replace("worker-", "");
            return Err(format!("{pane} is suspended — `fleet seat resume {slot}` brings it back"));
        }
        let seats = running(&f.seats).clone();
        let moved = f.moved.lock().unwrap_or_else(|e| e.into_inner()).contains(&pane);
        (
            f.target.get(),
            f.layout.clone(),
            f.store.clone(),
            f.context.clone(),
            f.gauges.clone(),
            seats,
            moved,
        )
    };
    if moved {
        context.resume.remove(&pane.to_string());
    }

    // The seam. The layout comes off `Fleet`, resolved once at bootstrap; the host
    // is discovered *here*, at every spawn, and is deliberately not held beside it
    // (D13). That is what the code did before placement existed, so a toolchain
    // installed mid-session still takes effect on the next pane restart. Between
    // them they are the whole of what placement would otherwise have had to read
    // from the process.
    //
    // Every kind but one is placed. Matched exhaustively rather than with a
    // wildcard, so a new pane kind has to say what places it instead of silently
    // getting somebody else's arm.
    //
    // **Which harness and which model each seat runs is the operator's answer, read
    // here** (WP-25 #35; M1, M15, C23). #33 carried the choice on `PaneSpec` with
    // one call site that said Claude Code twice; this is that call site asking the
    // gate instead. `FleetSeats::spec_for` answers `None` for the operator, who
    // carries no choice and is refused below, so the arm after it is the arm it
    // always was.
    //
    // **The whole of M15 is this line.** The gate renders its summary from the same
    // `seats` value, so a fleet the gate described and a fleet that spawns cannot be
    // two different fleets without one of them being read from somewhere else.
    if seats.is_off(pane) {
        return Err(format!("`{pane}` is off in this fleet"));
    }
    let spec = match seats.spec_for(pane) {
        Some(picked) => picked,
        None => spec_without_a_choice(pane, &seats)?,
    };

    // One discovery, read twice: the warnings below and the placement itself see
    // the same machine (D-075). They were two independent reads of `fleet_bin_path`
    // and `operator_toolchain` — a third and fourth spelling of "what does this
    // machine have" beside `Host`'s, which is what `Host` exists to end.
    let host = Host::discover();

    // What this machine is missing, said before placement is asked to do anything:
    // these have to land even when the placement that follows fails, so a machine
    // with no worker key still tells the operator what *else* is wrong instead of
    // only naming the key. The sentences and the conditions are placement's
    // (D-075) — this is the emit, and nothing more.
    for (level, text) in placement::machine_notices(&host, pane) {
        note(&store, level, &text);
    }
    let context = PaneContext {
        worker_seats: seats.worker_seats(),
        live_workers: seats.live().map(|(slot, _)| slot).collect(),
        ..context
    };
    let placed = placement::place(spec, &layout, &host, &target, &context)?;
    for (level, text) in &placed.notices {
        note(&store, *level, text);
    }
    if let Some(source) = placed.gauge {
        gauges.record(pane, source);
    }

    // **What this pane was placed as, written down twice — once for the archive
    // and once for the feed** (M24, #39).
    //
    // The archive's copy goes into the live run's own `run.json`, because that is
    // the only place it can survive to reach `manifest.json`: rotation archives the
    // *previous* run, whose panes and whose fleet are both gone, and a
    // configuration directory is named for its seat and says nothing about which
    // vendor was pointed at it (C33). The feed's copy is the spawn event, so an
    // operator watching a mixed fleet come up is not poorer than a reader of the
    // same run afterwards.
    //
    // Both are the values placement *returned*, never re-derived from `spec`: a
    // fact the caller recomputes is a fact that can disagree with the one the pane
    // was actually brought up on.
    //
    // Neither is on the message path and neither can become so (Tier 1.4) — this is
    // the spawn path, several filesystem writes deep already, and a `fleet send`
    // reads none of it.
    runs::record_pane(&layout.shell(), &pane.to_string(), placed.harness, placed.model.as_deref());
    if let Err(e) = store.append_event(&FleetEvent::PaneState {
        pane,
        // A pane with no pty is `Dead` to every reader in the fleet — the roster
        // included — so that is what it was a moment ago, rather than a fifth state
        // meaning "never existed".
        from: PaneState::Dead,
        to: PaneState::Spawning,
        harness: Some(placed.harness.name.to_string()),
        // The rail's mark, off the same spec the name came off — so the interface
        // never has to ask which harness this is (#50).
        mark: Some(placed.harness.mark.to_string()),
        model: placed.model.clone(),
    }) {
        eprintln!("fleet: could not append the spawn event: {e}");
    }

    drop(placing);
    registry.spawn(pane, placed.command, placed.harness, rows, cols)
}

/// Poll the guardrail's refusal journal onto the Activity feed.
///
/// **A silent denial is the wrong answer.** A pane that cannot tell a guardrail
/// from a broken path retries forever or reports confident nonsense, and an
/// operator who never learns a pane was refused cannot tell a mission that is
/// going badly from one that is fenced badly.
///
/// A task of its own on the fleet's runtime, deliberately not a hook into
/// anything the message path touches (Tier 1.4): a refusal is at most a second
/// late reaching the feed, and no delivery ever waits on one.
struct LimitWatch {
    store: Arc<dyn Store>,
    tasks: Option<Arc<dyn Store>>,
    gauges: Arc<GaugeSources>,
    live: Arc<crate::limits::Live>,
    shell: PathBuf,
    run: String,
    started_ms: i64,
}

/// Seconds between limit checks: a breach halts panes at their next tool call after it.
const LIMIT_TICK_SECS: u64 = 30;

/// Check the run's limits every tick, or at once after the operator answers one: halts
/// follow the breaches, and a new breach becomes a needs-you item (D-366).
fn spawn_limits(rt: &Runtime, w: LimitWatch) {
    rt.spawn(async move {
        let mut check = LimitCheck::default();
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(LIMIT_TICK_SECS));
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                _ = w.live.wake.notified() => {}
            }
            check.run(&w, &|item| crate::needs_you::raise(item), &|key| {
                let _ = crate::needs_you::withdraw(key);
            });
        }
    });
}

/// What one limit check remembers for the next.
#[derive(Default)]
struct LimitCheck {
    /// Keys with an item raised and still breached.
    raised: std::collections::HashSet<String>,
    /// The order change last applied (D-367).
    order_mark: Option<String>,
}

type RaiseItem<'a> = &'a dyn Fn(crate::needs_you::Item) -> Result<(), String>;

impl LimitCheck {
    /// One check: apply a newly approved or amended order, sync the halts to the
    /// breaches, raise an item for each new breach and withdraw the ones that cleared.
    fn run(&mut self, w: &LimitWatch, raise: RaiseItem<'_>, withdraw: &dyn Fn(&str)) {
        if let Ok(events) = w.store.events_since(0) {
            let view = fleetor_core::order::fold(events.iter().map(|(_, e)| e));
            if let Some((mark, order)) =
                crate::limits::order_update(&view, self.order_mark.as_deref())
            {
                if let Ok(mut l) = w.live.limits.lock() {
                    *l = crate::limits::with_order(*l, &order);
                }
                self.order_mark = Some(mark);
            }
        }
        let Ok(limits) = w.live.limits.lock().map(|l| *l) else { return };
        let found = crate::limits::breaches(&limits, &limit_reading(w));
        if let Err(e) = crate::limits::sync_halts(&w.shell, &found) {
            note(&w.store, NoticeLevel::Error, &format!("limit: could not halt: {e}"));
        }
        let mut now = std::collections::HashSet::new();
        for b in found {
            if !self.raised.contains(&b.key) {
                if let Err(e) = raise(crate::limits::item(&b, &limits)) {
                    note(&w.store, NoticeLevel::Warn, &format!("limit: {} ({e})", b.text));
                    continue;
                }
            }
            now.insert(b.key);
        }
        for gone in self.raised.difference(&now) {
            withdraw(gone);
        }
        self.raised = now;
    }
}

fn limit_reading(w: &LimitWatch) -> crate::limits::Reading {
    let elapsed_min = ((fleetor_core::time::now_ms() - w.started_ms).max(0) / 60_000) as u64;
    let spent_usd = w
        .gauges
        .with_past()
        .into_iter()
        .filter_map(|s| {
            s.harness.read_spend(&s.config_dir.join(s.harness.spec().transcript.subdir)).ok()
        })
        .flat_map(|ledger| ledger.sessions.into_iter().filter_map(|s| s.usd))
        .sum();
    let failed = w
        .tasks
        .as_ref()
        .and_then(|t| t.events_since(0).ok())
        .map(|events| {
            let records = fleetor_core::task::board(events.iter().map(|(_, e)| e));
            crate::limits::failed_attempts(&records, &w.run)
        })
        .unwrap_or_default();
    let total_failed = failed.clone();
    let failed = w.live.net_failed(failed);
    crate::limits::Reading { spent_usd, elapsed_min, failed, total_failed }
}

/// Replace the live run's limits and check them again at once.
#[tauri::command]
pub fn fleet_set_limits(
    state: State<'_, FleetState>,
    limits: crate::limits::Limits,
) -> Result<(), String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let fleet = guard.as_ref().ok_or("no fleet is running")?;
    *fleet.limits.lock().map_err(|e| e.to_string())? = limits;
    if let Some(live) = crate::limits::live() {
        live.wake.notify_one();
    }
    Ok(())
}

/// How many package-registry hosts every worker may reach by default (D-233), for New fleet.
#[tauri::command]
pub fn fleet_worker_hosts() -> usize {
    crate::guardrail::WORKER_HOSTS.len()
}

/// The next fleet's extra worker hosts (D-263): read, or replace with `hosts`. Each is a
/// bare hostname or `*.` and one, as `[fence] host` takes.
#[tauri::command]
pub fn fleet_gate_hosts(
    gate: State<'_, Arc<GateHold>>,
    hosts: Option<Vec<String>>,
) -> Result<Vec<String>, String> {
    let mut held = gate.hosts.lock().map_err(|e| e.to_string())?;
    if let Some(hosts) = hosts {
        let mut clean = Vec::new();
        for host in hosts {
            let name = crate::prompts::host_name(host.trim()).ok_or_else(|| {
                format!("`{host}` is not a hostname (e.g. docs.rs or *.github.io)")
            })?;
            if !clean.contains(&name) {
                clean.push(name);
            }
        }
        *held = clean;
    }
    Ok(held.clone())
}

/// The next fleet's limits, set on the first screen (D-259).
#[tauri::command]
pub fn fleet_gate_limits(
    gate: State<'_, Arc<GateHold>>,
    limits: Option<crate::limits::Limits>,
) -> Result<crate::limits::Limits, String> {
    let mut held = gate.limits.lock().map_err(|e| e.to_string())?;
    if let Some(l) = limits {
        *held = l;
    }
    Ok(*held)
}

fn spawn_guardrail_feed(rt: &Runtime, store: Arc<dyn Store>, shell: &Path) {
    let mut journal = guardrail::Journal::fresh(guardrail::journal_path(shell));
    rt.spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(1));
        loop {
            tick.tick().await;
            for (level, text) in journal.drain() {
                note(&store, level, &text);
            }
        }
    });
}

/// Decide where the fleet works, announcing the choice on the feed so it is never
/// a silent surprise. A configured target wins; anything else falls back to the
/// seeded testbed, which is the only case that has to create anything.
fn resolve_target(layout: &Layout, store: &Arc<dyn Store>) -> Result<PathBuf, String> {
    match configured_target(layout) {
        Ok(Some(target)) => {
            note(store, NoticeLevel::Info, &format!("target: {}", target.display()));
            Ok(target)
        }
        Ok(None) => fall_back_to_testbed(layout, store, None),
        Err(e) => fall_back_to_testbed(layout, store, Some(e)),
    }
}

fn fall_back_to_testbed(
    layout: &Layout,
    store: &Arc<dyn Store>,
    problem: Option<String>,
) -> Result<PathBuf, String> {
    let testbed = testbed::ensure(&layout.testbed())?;
    let (level, why) = match problem {
        Some(e) => (NoticeLevel::Warn, format!("{e} — ")),
        None => (NoticeLevel::Info, String::new()),
    };
    note(
        store,
        level,
        &format!(
            "{why}working in the seeded testbed at {}. Set \"target\" in {} to point the fleet at your own repo.",
            testbed.display(),
            layout.config_file().display()
        ),
    );
    Ok(testbed)
}

/// Open the target's `tasks.db` and note the target's path beside it, so a
/// moved repo can be re-linked. A store that will not open is reported and the
/// fleet comes up without one: `fleet task` then refuses and says why.
fn open_task_store(
    layout: &Layout,
    target: &Path,
    feed: &Arc<dyn Store>,
) -> Option<Arc<BroadcastStore>> {
    let path = layout.task_store(target);
    match SqliteStore::open(&path) {
        Ok(store) => {
            let canonical = target.canonicalize().unwrap_or_else(|_| target.to_path_buf());
            let _ = std::fs::write(
                layout.target_dir(target).join("target.txt"),
                canonical.to_string_lossy().as_bytes(),
            );
            Some(Arc::new(BroadcastStore::new(Arc::new(store))))
        }
        Err(e) => {
            note(feed, NoticeLevel::Error, &format!("the task store at {} would not open, so goals and tasks are unavailable this session: {e}", path.display()));
            None
        }
    }
}

/// Pump every appended event of one store to the webview, oldest-first then
/// live, for the fleet's lifetime.
fn spawn_follower(
    rt: &Runtime,
    bcast: Arc<BroadcastStore>,
    emit: FeedEmit,
    signal: fn(WireEvent) -> Signal,
) {
    rt.spawn(async move {
        let mut follower = match bcast.follow(0) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("fleet: follower failed to start: {e}");
                return;
            }
        };
        while let Ok(Some((seq, event))) = follower.next().await {
            if !emit(signal(WireEvent { seq, event })) {
                break; // webview gone
            }
        }
    });
}

/// Bind the hub on `sock` and serve until the app closes. Returns the shutdown
/// gate. (The socket is a parameter, not [`socket_path`], so this is exercisable
/// over a real unix socket in a test.)
///
/// A bind failure is the one error that takes messaging down completely, so it is
/// reported on the feed rather than only to stderr — a shell that looks fine while
/// every `fleet send` fails is the worst version of this failure.
/// Returns the hub itself alongside the gate, because the operator's composer
/// calls it in-process (WP-07) — it is built here rather than inside the served
/// task so there is exactly one, shared by the socket and the UI.
fn spawn_hub(
    rt: &Runtime,
    store: Arc<dyn Store>,
    tasks: Option<(Arc<dyn Store>, TaskContext)>,
    app: mpsc::UnboundedSender<AppCommand>,
    sock: PathBuf,
    registry: Arc<PaneRegistry>,
    order: Option<OrderPaths>,
) -> (Arc<Hub>, Arc<Notify>) {
    let _ = std::fs::remove_file(&sock); // clear a stale socket from a prior run
    let transport = Arc::new(UnixTransport::new(&sock));

    let shutdown = Arc::new(Notify::new());
    let gate = shutdown.clone();
    let for_note = store.clone();
    let hub = match tasks {
        Some((tasks, ctx)) => Hub::with_tasks(store, app, tasks, ctx),
        None => Hub::new(store, app),
    }
    .verify_peers(Arc::new(PaneAncestry::new(registry)), cfg!(debug_assertions));
    let hub = match order {
        Some(paths) => hub.with_order(paths),
        None => hub,
    };
    let serving = hub.clone();
    rt.spawn(async move {
        let hub = serving;
        tokio::select! {
            result = hub.run(transport) => {
                if let Err(e) = result {
                    eprintln!("fleet: hub stopped: {e}");
                    note(&for_note, NoticeLevel::Error, &format!("fleet socket unavailable — messaging is down: {e}"));
                }
            }
            _ = gate.notified() => {}
        }
        let _ = std::fs::remove_file(&sock);
    });
    (hub, shutdown)
}

// --- commands -----------------------------------------------------------------

/// The fleet configuration for the top bar and the spend gate. Works before
/// bootstrap (reads config.json directly) so the start gate can show what a
/// click will launch without actually launching it.
#[tauri::command(async)]
pub fn fleet_config(state: State<'_, FleetState>) -> Result<FleetConfig, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    if let Some(fleet) = guard.as_ref() {
        return Ok(fleet.config.clone());
    }
    drop(guard);
    fleet_next_config()
}

/// What the next fresh launch will run on: the gate's target, whatever fleet
/// is running (D-099).
#[tauri::command]
pub fn fleet_next_config() -> Result<FleetConfig, String> {
    // The same layout, the same accessor, the same question the bootstrap path
    // asks — one spelling of "what is the target", not a third (D-075). This path
    // still *propagates* a broken `target` where `resolve_target` falls back to the
    // testbed with a warning, and that difference is deliberate: the start gate is
    // showing the operator what a click will launch, and showing them the testbed
    // when their config names a directory that is not there would be a lie the
    // click then makes true.
    let layout = layout();
    let Some(picked) = picked_target(&layout)? else {
        return Ok(fleet_config_for(&layout.testbed()));
    };
    let Some(root) = whole_repository(&picked) else { return Ok(fleet_config_for(&picked)) };
    let part = git_stdout(&picked, &["rev-parse", "--show-prefix"]);
    Ok(FleetConfig {
        part: part.map(|p| p.trim_end_matches('/').to_string()),
        ..fleet_config_for(&root)
    })
}

/// One task operation by the operator, through the hub as `operator` — the
/// path the composer's messages take. The UI never writes the store itself.
/// Resolves to the task's number; rejects with the hub's refusal.
#[tauri::command]
pub fn fleet_task(state: State<'_, FleetState>, action: TaskAction) -> Result<String, String> {
    match as_operator(&state, Op::Task { action }, "start a fleet to change tasks")? {
        OpResult::Recorded { record_id } => Ok(record_id),
        OpResult::Error { message } => Err(message),
        other => Err(format!("the hub answered a task change with something else: {other:?}")),
    }
}

/// The operator suspends or resumes a seat, as orch's `fleet seat` does (D-335).
/// Resolves to the pane; rejects with the hub's refusal.
#[tauri::command]
pub fn fleet_seat(state: State<'_, FleetState>, action: SeatAction) -> Result<String, String> {
    match as_operator(&state, Op::Seat { action }, "start a fleet to change its seats")? {
        OpResult::Recorded { record_id } => Ok(record_id),
        OpResult::Error { message } => Err(message),
        other => Err(format!("the hub answered a seat change with something else: {other:?}")),
    }
}

/// The order as it stands, or after the operator's act (WP-42). `Show` when the
/// panel only reads it.
#[tauri::command]
pub fn fleet_order(state: State<'_, FleetState>, action: OrderAction) -> Result<OrderView, String> {
    match as_operator(&state, Op::Order { action }, "start a fleet to see its order")? {
        OpResult::Order { order } => Ok(*order),
        OpResult::Error { message } => Err(message),
        other => Err(format!("the hub answered an order act with something else: {other:?}")),
    }
}

/// A pane's HTML and Markdown files for the worktree viewer (D-264).
#[tauri::command(async)]
pub fn worktree_docs(
    state: State<'_, FleetState>,
    pane: String,
) -> Result<Vec<crate::worktree_docs::DocEntry>, String> {
    Ok(crate::worktree_docs::list(&pane_root(&state, &pane)?))
}

/// One of those files' text; refused outside the worktree or through a link.
#[tauri::command(async)]
pub fn worktree_doc(
    state: State<'_, FleetState>,
    pane: String,
    path: String,
) -> Result<String, String> {
    crate::worktree_docs::read(&pane_root(&state, &pane)?, &path)
}

/// Write the operator's edit of one Markdown file, if it still reads `base` (D-502).
/// No agent is told.
#[tauri::command(async)]
pub fn worktree_doc_save(
    state: State<'_, FleetState>,
    pane: String,
    path: String,
    base: String,
    text: String,
) -> Result<crate::worktree_docs::Saved, String> {
    crate::worktree_docs::save(&pane_root(&state, &pane)?, &path, &base, &text)
}

/// Where a pane works: each seat's own checkout in the fleet's clone (D-362).
fn pane_root(state: &State<'_, FleetState>, pane: &str) -> Result<PathBuf, String> {
    let pane = pane.parse::<PaneId>().map_err(|e| e.to_string())?;
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let fleet = guard.as_ref().ok_or("start a fleet to see its files")?;
    let target = fleet.target.get();
    match pane {
        PaneId::Orch => Ok(fleet.layout.orch_worktree(&target, &fleet.sessions)),
        PaneId::Worker(slot) => Ok(fleet.layout.worktree(&target, &fleet.sessions, slot)),
        other => Err(format!("{other} has no worktree")),
    }
}

/// One store-only op as the operator: the one call site the D-110 guard counts
/// for board and order acts, neither of which reaches a terminal.
fn as_operator(state: &State<'_, FleetState>, op: Op, idle: &str) -> Result<OpResult, String> {
    let (hub, handle) = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let fleet = guard.as_ref().ok_or(idle)?;
        (fleet.hub.clone(), fleet.rt.handle().clone())
    };
    Ok(operator_op_on(&hub, &handle, op))
}

fn operator_op_on(hub: &Arc<Hub>, handle: &tokio::runtime::Handle, op: Op) -> OpResult {
    handle.block_on(hub.handle(PaneId::Operator, op))
}

/// The live fleet's hub, for a needs-you resolution, which arrives with no state.
static ORDER_HUB: Mutex<Option<(Arc<Hub>, tokio::runtime::Handle)>> = Mutex::new(None);

/// Accept or Reject picked on an `amend:<n>` item: the same decide the panel
/// sends (D-348). The message to orch is the choice's draft in the composer.
fn decide_amendment(resolution: &crate::needs_you::Resolution) {
    let Some(n) = resolution.key.strip_prefix("amend:").and_then(|n| n.parse().ok()) else {
        return;
    };
    let Some((hub, handle)) = ORDER_HUB.lock().ok().and_then(|slot| slot.clone()) else {
        return;
    };
    let accept = resolution.choice == "accept";
    let op = Op::Order { action: OrderAction::Decide { n, accept } };
    if let OpResult::Error { message } = operator_op_on(&hub, &handle, op) {
        eprintln!("needs-you: amendment {n} was not decided: {message}");
    }
}

/// Every chain entry for the Tasks view, and whether it can be written to.
#[derive(Clone, Serialize)]
pub struct TaskSnapshot {
    /// A fleet is running, so the operator's controls work.
    live: bool,
    /// The repo these tasks belong to.
    target: String,
    /// This run and its lineage, for "earlier run"; `None` with no fleet.
    run: Option<String>,
    lineage: Option<String>,
    events: Vec<WireEvent>,
}

/// The live fleet's task store; with no fleet, no tasks at all (D-117).
#[tauri::command(async)]
pub fn fleet_tasks(state: State<'_, FleetState>) -> Result<TaskSnapshot, String> {
    task_snapshot(&state, &layout())
}

fn task_snapshot(state: &FleetState, layout: &Layout) -> Result<TaskSnapshot, String> {
    let wire = |events: Vec<(i64, FleetEvent)>| {
        events.into_iter().map(|(seq, event)| WireEvent { seq, event }).collect()
    };
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    if let Some(fleet) = guard.as_ref() {
        let events = match &fleet.tasks {
            Some(tasks) => tasks.events_since(0).map_err(|e| e.to_string())?,
            None => Vec::new(),
        };
        return Ok(TaskSnapshot {
            live: true,
            target: fleet.target.get().to_string_lossy().into_owned(),
            run: Some(fleet.run_id.clone()),
            lineage: Some(fleet.sessions.to_string()),
            events: wire(events),
        });
    }
    drop(guard);
    let target = configured_target(layout)?.unwrap_or_else(|| layout.testbed());
    Ok(TaskSnapshot {
        live: false,
        target: target.to_string_lossy().into_owned(),
        run: None,
        lineage: None,
        events: Vec::new(),
    })
}

/// The messages quoting one task, the commits on its owner's branch in its
/// window, and the owner's tool calls per stretch, for the task page timeline
/// (WP-38, D-202). Reads the run log, git and transcripts only; empty with no fleet.
#[tauri::command(async)]
pub fn fleet_task_timeline(
    state: State<'_, FleetState>,
    task: u64,
) -> Result<Vec<crate::timeline::Extra>, String> {
    let (target, chain, shell, gauges, run_id, runs_dir) = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let Some(fleet) = guard.as_ref() else { return Ok(Vec::new()) };
        let chain = match &fleet.tasks {
            Some(tasks) => tasks.events_since(0).map_err(|e| e.to_string())?,
            None => Vec::new(),
        };
        (
            fleet.target.get(),
            chain,
            fleet.layout.shell(),
            fleet.gauges.clone(),
            fleet.run_id.clone(),
            runs::runs_dir(fleet.layout.root()),
        )
    };
    let events: Vec<FleetEvent> = chain.into_iter().map(|(_, e)| e).collect();
    let mut extras = match fleetor_db::archive::timed(&shell.join("state.db")) {
        Ok(log) => crate::timeline::messages(&log, task),
        Err(_) => Vec::new(),
    };
    let record = fleetor_core::task::board(&events).into_iter().find(|r| r.number == task);
    if let Some(record) = record {
        if let Some(window) = owner_window(&record) {
            extras.extend(task_commits(&target, &record, &window));
            let seat = SeatLocator { gauges: &gauges, run_id: &run_id, runs_dir: &runs_dir };
            extras.extend(task_actions(&seat, &record, &window, &extras));
        }
    }
    extras.sort_by_key(|e| e.at());
    Ok(extras)
}

struct OwnerWindow {
    slot: Slot,
    from: i64,
    to: i64,
}

/// The owner's last take-up to its done or dropped entry, or now while open (D-210).
fn owner_window(record: &fleetor_core::task::TaskRecord) -> Option<OwnerWindow> {
    use fleetor_core::task::{ChainEntry, TaskStatus};
    let owner = record.owner.as_ref()?;
    let PaneId::Worker(slot) = owner.pane else { return None };
    let from = record
        .chain
        .iter()
        .rev()
        .find(|l| l.from == owner.pane && matches!(l.entry, ChainEntry::TakenUp { .. }))
        .map(|l| l.at)?;
    let to = match record.status {
        TaskStatus::Done | TaskStatus::Dropped => record
            .chain
            .iter()
            .rev()
            .find(
                |l| matches!(l.entry, ChainEntry::Status { status, .. } if status == record.status),
            )
            .map(|l| l.at),
        _ => None,
    }
    .unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(i64::MAX / 2000, |d| d.as_millis() as i64)
    });
    Some(OwnerWindow { slot, from, to })
}

fn task_commits(
    target: &Path,
    record: &fleetor_core::task::TaskRecord,
    window: &OwnerWindow,
) -> Vec<crate::timeline::Extra> {
    let Some(owner) = &record.owner else { return Vec::new() };
    let branch = placement::worker_branch(
        target,
        &placement::SessionsId::new(owner.lineage.clone()),
        window.slot,
    );
    let clone = layout().clone_root(target);
    crate::timeline::commits(&clone, &branch, &owner.pane.to_string(), window.from, window.to)
}

struct SeatLocator<'a> {
    gauges: &'a GaugeSources,
    run_id: &'a str,
    runs_dir: &'a Path,
}

impl SeatLocator<'_> {
    /// The seat's harness and its transcript directory: the live seat's own while
    /// its run is this one, the run's archive otherwise.
    fn find(&self, pane: PaneId, run: &str) -> Option<(&'static dyn placement::Harness, PathBuf)> {
        if run == self.run_id {
            let source = self.gauges.source(pane)?;
            let dir = source.config_dir.join(source.harness.spec().transcript.subdir);
            return Some((source.harness, dir));
        }
        let dir = runs::run_dir(self.runs_dir, run).ok()?;
        let manifest = runs::manifest_of(&dir)?;
        let name = manifest["panes"][pane.to_string()]["harness"].as_str()?.to_string();
        Some((placement::harness::by_name(&name)?, dir.join("transcripts").join(pane.to_string())))
    }
}

fn task_actions(
    seat: &SeatLocator,
    record: &fleetor_core::task::TaskRecord,
    window: &OwnerWindow,
    extras: &[crate::timeline::Extra],
) -> Vec<crate::timeline::Extra> {
    use crate::timeline::Extra;
    let Some(owner) = &record.owner else { return Vec::new() };
    let by = owner.pane.to_string();
    let mut bounds: Vec<i64> = record
        .chain
        .iter()
        .filter(|l| l.from == owner.pane)
        .map(|l| l.at)
        .chain(extras.iter().filter_map(|x| match x {
            Extra::Commit { at, by: b, .. } | Extra::Message { at, from: b, .. } if *b == by => {
                Some(*at)
            }
            _ => None,
        }))
        .filter(|at| (window.from..=window.to).contains(at))
        .chain([window.from, window.to])
        .collect();
    bounds.sort_unstable();
    bounds.dedup();
    let found = seat.find(owner.pane, &owner.run);
    let name = found.as_ref().map_or("this harness", |(h, _)| h.spec().name).to_string();
    let calls = found.and_then(|(h, dir)| cached_actions(h, &dir));
    crate::timeline::actions(&by, &name, &bounds, calls)
}

/// Every file under `dir`, by path, size and modification time: a transcript that
/// grew or changed reads differently.
type Fingerprint = Vec<(PathBuf, u64, Option<std::time::SystemTime>)>;

fn fingerprint(dir: &Path) -> Fingerprint {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&at) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                out.push((entry.path(), meta.len(), meta.modified().ok()));
            }
        }
    }
    out.sort();
    out
}

/// A seat's tool calls, re-read only when its transcripts change, so the task
/// page's poll does not re-parse whole transcripts every few seconds.
fn cached_actions(h: &dyn placement::Harness, dir: &Path) -> Option<Vec<harness::Action>> {
    type Cache = std::collections::HashMap<PathBuf, (Fingerprint, Option<Vec<harness::Action>>)>;
    static CACHE: std::sync::LazyLock<Mutex<Cache>> = std::sync::LazyLock::new(Default::default);
    const KEEP: usize = 32;
    let print = fingerprint(dir);
    if let Some((seen, calls)) = CACHE.lock().ok()?.get(dir) {
        if *seen == print {
            return calls.clone();
        }
    }
    let calls = h.read_actions(dir);
    if let Ok(mut cache) = CACHE.lock() {
        if cache.len() >= KEEP {
            cache.clear();
        }
        cache.insert(dir.to_path_buf(), (print, calls.clone()));
    }
    calls
}

/// How the live fleet's worker branches stand against trunk and the integration
/// branch (WP-36). `None` with no fleet. Reads git only; `predict` adds the
/// conflict prediction, which is the slow part.
#[tauri::command]
pub async fn fleet_integration(
    state: State<'_, FleetState>,
    receipts: Vec<ReceiptArg>,
    predict: bool,
) -> Result<Option<IntegrationRead>, String> {
    let (target, sessions, slots) = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let Some(fleet) = guard.as_ref() else { return Ok(None) };
        let slots: Vec<Slot> = running(&fleet.seats).live().map(|(slot, _)| slot).collect();
        (fleet.target.get(), fleet.sessions.clone(), slots)
    };
    let layout = layout();
    tauri::async_runtime::spawn_blocking(move || {
        let seats = slots
            .into_iter()
            .map(|slot| (slot, placement::worker_branch(&target, &sessions, slot)))
            .collect();
        let receipts: Vec<_> = receipts
            .into_iter()
            .map(|r| crate::integration::ReceiptRef { branch: r.branch, commit: r.commit })
            .collect();
        let scratch = layout.shell().join("integration-scratch");
        let clone = layout.clone_root(&target);
        let integration_branch = placement::integration_branch(&target, &sessions);
        let snapshot = crate::integration::snapshot(&crate::integration::Query {
            target: &clone,
            scratch: &scratch,
            integration_branch: &integration_branch,
            seats,
            receipts: &receipts,
            predict,
        });
        Some(IntegrationRead {
            session: sessions.to_string(),
            worktree: layout
                .integration_worktree(&target, &sessions)
                .to_string_lossy()
                .into_owned(),
            snapshot,
        })
    })
    .await
    .map_err(|e| e.to_string())
}

/// Where each receipt commit stands against the integration branch and trunk
/// (D-201), one read for a whole view. Empty with no fleet.
#[tauri::command]
pub async fn fleet_stage_git(
    state: State<'_, FleetState>,
    commits: Vec<String>,
) -> Result<Vec<crate::integration::StageFact>, String> {
    let (target, sessions) = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let Some(fleet) = guard.as_ref() else { return Ok(Vec::new()) };
        (fleet.target.get(), fleet.sessions.clone())
    };
    tauri::async_runtime::spawn_blocking(move || {
        let clone = layout().clone_root(&target);
        let branch = placement::integration_branch(&target, &sessions);
        crate::integration::stage_facts(&clone, &branch, &commits)
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct IntegrationRead {
    session: String,
    worktree: String,
    #[serde(flatten)]
    snapshot: crate::integration::IntegrationSnapshot,
}

/// A task's latest receipt, as the Integration view sends it.
#[derive(serde::Deserialize)]
pub struct ReceiptArg {
    branch: String,
    commit: String,
}

/// The full path of the repo the running fleet is working in.
#[tauri::command(async)]
pub fn fleet_target(state: State<'_, FleetState>) -> Result<String, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let fleet = guard.as_ref().ok_or("fleet not bootstrapped")?;
    Ok(fleet.target.get().to_string_lossy().into_owned())
}

/// Every pane and its state, with each worker's context gauge if one could be
/// sampled (WP-04). The UI's slow band poll and the `fleet` CLI's `fleet
/// roster` are two callers of the *same* op: this sends `AppCommand::Roster`
/// into the identical channel [`spawn_hub`] gave the [`Hub`], so both paths
/// converge on `deliver::spawn_delivery`'s one roster-answering arm — the one
/// place gauges are sampled and the once-per-session Notice is guarded.
///
/// A plain sync command, like [`fleet_pick_target`]'s blocking dialog call:
/// `oneshot::Receiver::blocking_recv` parks this call's own thread (Tauri
/// runs sync commands off its own pool), not the tokio runtime the hub and
/// the delivery loop run on, so there is nothing to deadlock.
#[tauri::command]
pub fn fleet_roster(state: State<'_, FleetState>) -> Result<Vec<PaneEntry>, String> {
    let app = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let fleet = guard.as_ref().ok_or("fleet not bootstrapped")?;
        fleet.app.clone()
    };
    let (ack, rx) = oneshot::channel();
    app.send(AppCommand::Roster { ack }).map_err(|_| {
        "the fleet app is not accepting commands — its window may have closed".to_string()
    })?;
    rx.blocking_recv()
        .map_err(|_| "the fleet app took the roster request but never answered".to_string())
}

/// Each pane's attention, read on demand (WP-35). UI only: not in `fleet roster`,
/// and nothing on the message path calls it.
pub fn attention_snapshot(
    state: &FleetState,
    registry: &PaneRegistry,
) -> Vec<crate::attention::PaneAttention> {
    let gauges = state
        .0
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(|fleet| fleet.gauges.clone()))
        .unwrap_or_default();
    crate::attention::snapshot(registry, &gauges)
}

#[tauri::command(async)]
pub fn fleet_attention(
    state: State<'_, FleetState>,
    registry: State<'_, Arc<PaneRegistry>>,
) -> Vec<crate::attention::PaneAttention> {
    attention_snapshot(&state, &registry)
}

// --- the operator's own messages (WP-07) --------------------------------------

/// What the composer's target select can be set to, beyond a pane's own name.
/// `all` and `reply` are spellings of a *verb*, not of a participant, which is
/// why they are resolved here into `Op::Broadcast`/`Op::Reply` rather than being
/// added to `PaneId` — a `PaneId` that meant "everyone" or "whoever spoke last"
/// would be a different participant on each side of the socket.
const TARGET_ALL: &str = "all";
const TARGET_REPLY: &str = "reply";

/// The outcome of one message the operator sent, in the fleet's own three
/// words. There is no fourth, and none of them is `delivered` (Tier 1.5).
#[derive(Serialize, Debug)]
pub struct OperatorSend {
    /// `accepted` — the bytes reached a live pty, which is not a claim the
    /// agent read them (L3). `undelivered` — they did not, and `detail` says
    /// why. `recorded` — it entered the log and no pty exists; unreachable from
    /// this composer today, since the only pty-less name is the sender.
    outcome: &'static str,
    /// The message id, or a broadcast's shared group id.
    id: String,
    /// The reason, when there is one — the pane that refused, or the legs of a
    /// fan-out that missed.
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

/// Send one message **as the operator**, through the hub the panes use.
///
/// The composer is the operator's `fleet send` / `fleet broadcast` / `fleet
/// reply`, and it is those verbs rather than a fourth thing: what crosses into
/// [`Hub::handle`] is an ordinary [`Op`] with `from: PaneId::Operator`. Nothing
/// about the delivery path knows the difference, which is the requirement —
/// "operator → pane rides the existing path unmodified" — held as a property of
/// the code rather than as a promise about it.
///
/// Sync rather than `async` for [`fleet_roster`]'s reason: Tauri runs sync
/// commands on its own pool, off the tokio runtime, so blocking this call's own
/// thread on the hub parks nothing the hub needs to finish.
#[tauri::command]
pub fn fleet_send(
    state: State<'_, FleetState>,
    target: String,
    text: String,
) -> Result<OperatorSend, String> {
    let op = operator_op(&target, &text)?;
    let (hub, handle) = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let fleet = guard.as_ref().ok_or("fleet not bootstrapped")?;
        (fleet.hub.clone(), fleet.rt.handle().clone())
    };
    operator_result(handle.block_on(hub.handle(PaneId::Operator, op)))
}

/// The composer's target and text as a wire op. Pure, so the mapping is tested
/// without a fleet — and refused here, before the hub, for the same reason the
/// CLI parses a pane name locally: a mistake should cost a sentence, not a
/// round trip.
fn operator_op(target: &str, text: &str) -> Result<Op, String> {
    let text = text.trim();
    if text.is_empty() {
        // An empty body would be typed into a live terminal as a bare newline —
        // a submitted empty turn. Clap refuses this for a pane; the composer is
        // the same boundary and owes the same refusal.
        return Err("write something first".to_string());
    }
    let text = text.to_string();
    match target.trim() {
        TARGET_ALL => Ok(Op::Broadcast { text }),
        TARGET_REPLY => Ok(Op::Reply { text }),
        name => {
            let to = name.parse::<PaneId>().map_err(|e| e.to_string())?;
            // A slash command typed in the chat runs in that seat's terminal, unframed (D-316).
            if is_slash_command(&text) {
                Ok(Op::Cmd { to, command: text, why: OPERATOR_TYPED.to_string() })
            } else {
                Ok(Op::Send { to, text })
            }
        }
    }
}

const OPERATOR_TYPED: &str = "typed by the operator";

/// A slash command the target folder defines itself, for the chat's `/` menu (D-316).
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct SlashItem {
    name: String,
    /// `skill` or `command`.
    kind: &'static str,
    about: Option<String>,
}

/// The folder's own skills (`.claude/skills/<name>/SKILL.md`) and commands
/// (`.claude/commands/<name>.md`). Every seat's checkout carries them.
#[tauri::command]
pub fn fleet_slash_items(state: State<'_, FleetState>) -> Result<Vec<SlashItem>, String> {
    let target = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let Some(fleet) = guard.as_ref() else { return Ok(Vec::new()) };
        fleet.target.get()
    };
    Ok(project_slash_items(&target))
}

fn project_slash_items(target: &std::path::Path) -> Vec<SlashItem> {
    let mut out = Vec::new();
    let dot = target.join(".claude");
    for (dir, kind) in [("skills", "skill"), ("commands", "command")] {
        let Ok(entries) = std::fs::read_dir(dot.join(dir)) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let (name, file) = if kind == "skill" {
                (entry.file_name().to_string_lossy().into_owned(), path.join("SKILL.md"))
            } else {
                let Some(stem) =
                    path.file_stem().filter(|_| path.extension().is_some_and(|e| e == "md"))
                else {
                    continue;
                };
                (stem.to_string_lossy().into_owned(), path.clone())
            };
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let about = text
                .lines()
                .find_map(|l| l.strip_prefix("description:"))
                .map(|d| d.trim().trim_matches('"').chars().take(120).collect::<String>())
                .filter(|d| !d.is_empty());
            out.push(SlashItem { name, kind, about });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// `/word` or `/word args`, where the word holds no second slash: a path like
/// `/Users/me/file` stays a message.
fn is_slash_command(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('/') else { return false };
    let word = rest.split_whitespace().next().unwrap_or("");
    word.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && word.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'))
        && !text.contains('\n')
}

/// The hub's answer in the operator's words. Pure, and separate from
/// [`fleet_send`], so the vocabulary is pinned by a test rather than by reading
/// the UI.
fn operator_result(result: OpResult) -> Result<OperatorSend, String> {
    match result {
        OpResult::Delivered { msg_id, accepted: true, .. } => {
            Ok(OperatorSend { outcome: "accepted", id: msg_id, detail: None })
        }
        // "undelivered", never "failed to send" — the send happened; it is the
        // arrival that did not. The same word the message feed uses.
        OpResult::Delivered { msg_id, accepted: false, detail } => {
            Ok(OperatorSend { outcome: "undelivered", id: msg_id, detail })
        }
        OpResult::Recorded { record_id } => {
            Ok(OperatorSend { outcome: "recorded", id: record_id, detail: None })
        }
        OpResult::Error { message } => Err(message),
        // The composer sends messages; a board or a roster coming back would be
        // a wiring mistake, and saying so beats rendering a blank success.
        other => Err(format!("the hub answered a message with something else: {other:?}")),
    }
}

/// Record `target` as the gate's: the next fresh launch runs there (D-099,
/// amending D-071). A running fleet keeps the target it launched with.
///
/// The harness reading is forgotten because it is about a machine *in a
/// directory* (C34): codex resolves trust and project identity against one.
fn adopt_target(layout: &Layout, gate: &GateHold, target: &Path) -> Result<(), String> {
    write_config_key_at(
        &layout.config_file(),
        "target",
        target.to_string_lossy().into_owned().into(),
    )?;
    gate.harnesses.invalidate();
    Ok(())
}

/// Ask the operator for a repo and record it as the gate's target. Returns
/// `Ok(None)` when the picker was dismissed.
// Off the main thread: a blocking dialog there hangs the app.
#[tauri::command(async)]
pub fn fleet_pick_target(
    app: AppHandle,
    gate: State<'_, Arc<GateHold>>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let Some(picked) = app.dialog().file().blocking_pick_folder() else { return Ok(None) };
    let path = picked.into_path().map_err(|e| format!("that folder has no usable path: {e}"))?;
    if !path.is_dir() {
        return Err(format!("{} is not a directory", path.display()));
    }

    adopt_target(&layout(), &gate, &path)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Ask the operator to name a new folder, create it and record it as the target.
/// `Ok(None)` when the dialog was dismissed. It becomes a repository at launch (D-084).
#[tauri::command(async)]
pub fn fleet_new_target(
    app: AppHandle,
    gate: State<'_, Arc<GateHold>>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let Some(picked) = app.dialog().file().set_title("New folder").blocking_save_file() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| format!("that folder has no usable path: {e}"))?;
    if path.exists() {
        return Err(format!("{} already exists; use Choose folder… instead", path.display()));
    }
    std::fs::create_dir_all(&path).map_err(|e| format!("create {}: {e}", path.display()))?;
    adopt_target(&layout(), &gate, &path)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Record a target the operator **typed** rather than picked.
///
/// Same contract as `fleet_pick_target`.
///
/// A typed path is untrusted in a way a picked one is not — the folder picker
/// can only hand back a directory that exists, whereas this accepts whatever
/// was in the box. So it is trimmed, `~` is expanded, and it has to resolve to
/// a real directory before anything is written. Returning the canonical form
/// matters: the operator should see what was actually recorded, not the
/// shorthand they typed, or they cannot tell a typo from a working path.
#[tauri::command(async)]
pub fn fleet_set_target(path: String, gate: State<'_, Arc<GateHold>>) -> Result<String, String> {
    set_target(&gate, &path).map(|canonical| canonical.to_string_lossy().into_owned())
}

/// What [`fleet_set_target`] checks and records. A launch spec's target goes
/// through it too (D-221).
/// The next fleet's limits, from a launch spec (D-221).
pub(crate) fn set_gate_limits(
    gate: &GateHold,
    limits: crate::limits::Limits,
) -> Result<(), String> {
    *gate.limits.lock().map_err(|e| e.to_string())? = limits;
    Ok(())
}

pub(crate) fn set_target(gate: &GateHold, path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("enter a folder path".into());
    }
    let expanded = expand_home(trimmed)?;
    if !expanded.exists() {
        return Err(format!("{} does not exist", expanded.display()));
    }
    if !expanded.is_dir() {
        return Err(format!("{} is not a directory", expanded.display()));
    }
    // Resolves `..`, symlinks and relative segments, so the config records one
    // canonical spelling of a directory rather than however it was reached.
    let canonical =
        expanded.canonicalize().map_err(|e| format!("resolve {}: {e}", expanded.display()))?;

    adopt_target(&layout(), gate, &canonical)?;
    Ok(canonical)
}

// --- the start gate's two commands (WP-25 #35) --------------------------------

/// **Everything the start gate renders, in one call** (M15).
///
/// One command rather than three — the readiness, the selection and the worker
/// default arrive together — because the gate is one screen and a summary assembled
/// from three round trips can render a fleet that is half of one answer and half of
/// another.
///
/// **`refresh` is the re-check button, and it is a different question** (M17, user
/// story 10). `false` answers from whatever reading is held, probing only if there
/// is none; `true` runs the probe again whatever is held, because the operator
/// pressing it has just logged in from another terminal and no cached answer can
/// contain that. It is not the default for the reason C8 gives: the probe costs a
/// subprocess per harness and about 1.4 s, and putting that on every render would
/// put it on an interaction the operator repeats.
///
/// **It answers before there is a fleet, because that is when the gate runs**
/// (#36). Everything it reads lives on [`GateHold`]; the running fleet is consulted
/// only for the feed to put a probe's sentences on. Requiring a bootstrap here made the
/// pickers unreachable in the one state they exist for.
#[tauri::command(async)]
pub fn fleet_gate(
    refresh: bool,
    state: State<'_, FleetState>,
    gate: State<'_, Arc<GateHold>>,
) -> Result<GateState, String> {
    let store = feed(&state)?;

    let (readings, notices) =
        if refresh { gate.harnesses.refresh() } else { gate.harnesses.read() };
    // What a probe found goes on the feed at the moment it finds it, which is what
    // makes the re-check button legible after the fact: the row above changed and
    // the Activity feed says what changed it. A cached read produces none — and
    // before there is a feed, the sentences wait on the gate for one.
    match &store {
        Some(store) => {
            for (level, text) in &notices {
                note(store, *level, text);
            }
        }
        None => gate.remember(notices),
    }

    Ok(answer(&gate, &readings))
}

/// Remaining plan usage per harness among the live seats (D-304); empty with no fleet.
#[tauri::command(async)]
pub fn fleet_plan_usage(
    state: State<'_, FleetState>,
) -> Result<Vec<crate::plan_usage::PlanUsage>, String> {
    let gauges = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let Some(fleet) = guard.as_ref() else { return Ok(Vec::new()) };
        fleet.gauges.clone()
    };
    Ok(crate::plan_usage::read(&gauges))
}

/// How many worker seats the start screen has a pick for; later seats copy the last one.
const PREFILLED_SEATS: Slot = 100;

/// The D-248 pre-fill: orch then one pick per worker slot, each with its reason.
#[tauri::command(async)]
pub fn fleet_seat_picks(
    state: State<'_, FleetState>,
    gate: State<'_, Arc<GateHold>>,
) -> Result<BTreeMap<String, crate::seat_pick::Pick>, String> {
    let available = gate.available();
    let all = fleetor_core::scoreboard::Filter { repo: None, since_ms: None };
    let view = with_live_run(&state, |live, runs| {
        crate::scoreboard::setups_cached(crate::scoreboard::cache(), runs, live, &all)
    })?;
    let slots: Vec<Slot> = (1..=PREFILLED_SEATS).collect();
    let mut picks = BTreeMap::new();
    if let Some((orch, workers)) =
        crate::seat_pick::auto_seats(&available, &view.setups.rows, slots.len())
    {
        picks.insert(PaneId::Orch.to_string(), orch);
        for (slot, pick) in slots.iter().zip(workers) {
            picks.insert(PaneId::Worker(*slot).to_string(), pick);
        }
    }
    *gate.picks.lock().map_err(|e| e.to_string())? = picks.clone();
    *gate.rows.lock().map_err(|e| e.to_string())? = view.setups.rows;
    Ok(picks)
}

/// Record what the operator picked, and answer with **the whole gate** read back.
///
/// **The return is the stored value read back rather than the argument echoed**:
/// the gate's summary renders from what this returns, and a summary rendered from what
/// the interface *asked for* rather than from what took effect is precisely the
/// fleet-that-is-not-what-spawns M15 refuses.
///
/// **It answers with the whole [`GateState`] rather than the seats alone** (#36).
/// The refusal, the cost lines and the model fallbacks are all functions of the
/// selection *and* the live readings, so a pick that changed the seats and left the
/// interface to re-derive the rest would be two implementations of one rule with
/// nothing pinning them together. One value, written in one direction.
///
/// **A refusal is a refusal, not a silent substitution.** A harness name this build
/// cannot place would otherwise become a `place` that fails at spawn, one pane at a
/// time, after the operator has already been told the fleet started.
#[tauri::command]
pub fn fleet_set_seats(
    seats: FleetSeats,
    gate: State<'_, Arc<GateHold>>,
) -> Result<GateState, String> {
    set_seats(&gate, seats)?;
    // Never a fresh probe: a keystroke in a model box is not a reason to spend 1.4 s
    // per harness. `read` finds what the first render already paid for.
    let (readings, _) = gate.harnesses.read();
    Ok(answer(&gate, &readings))
}

/// What [`fleet_set_seats`] checks and records. A launch spec's seats go through
/// it too (D-221).
pub(crate) fn set_seats(gate: &GateHold, seats: FleetSeats) -> Result<(), String> {
    let picked = seats.validated()?;
    gate.store_seats(picked);
    Ok(())
}

/// The feed, if there is a fleet yet.
fn feed(state: &FleetState) -> Result<Option<Arc<dyn Store>>, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    Ok(guard.as_ref().map(|fleet| fleet.store.clone()))
}

/// **The one assembly of what the gate renders** (M15, #36).
///
/// Both commands end here, so the screen after a pick and the screen after a
/// re-check are the same function of the same two inputs. The seats are settled
/// before anything is built out of them — a model the vendor no longer lists falls
/// back *and is stored back*, so what the summary describes is what would spawn.
fn answer(gate: &GateHold, readings: &[harness::HarnessReadiness]) -> GateState {
    let offer = plan_offer();
    let (settled, fallbacks) = settle_models(gate.seats(), readings);
    let seats = gate.store_seats(settled);
    let verdict = StartVerdict::for_seats(&seats, readings, fallbacks, &offer);
    GateState {
        harnesses: readings.iter().map(HarnessOffer::from).collect(),
        seats,
        verdict,
        harnesses_with_a_login: offer.readable().to_vec(),
        from_spec: gate.from_spec.load(Ordering::Relaxed),
    }
}

/// **Which harnesses this machine has a readable operator login for.**
///
/// [`Host::discover`] is the read: this takes the *names* off that value and
/// drops the credentials with it, so nothing outside the spawn path holds one.
fn plan_offer() -> PlanOffer {
    let host = Host::discover();
    PlanOffer::new(host.operator_logins.iter().map(|(name, _)| (*name).to_string()).collect())
}

// --- past runs (WP-11) --------------------------------------------------------
//
// Four commands, all read-or-relabel. There is deliberately no command that
// resumes, re-runs or replays a past run into a live one: the panes that made it
// are gone and their context died with them, so anything shaped like "continue
// this run" would be inventing a fleet that never existed (D-030's regrowth
// warning). History is readable and nothing else.
//
// None of these touch `FleetState`, so they work before the fleet is started —
// which is the case that matters, since the History view is most useful on the
// start gate, deciding what to do next.

/// History: the live run, every run still archiving, and the archived ones.
#[tauri::command(async)]
pub fn runs_list(state: State<'_, FleetState>) -> Result<Vec<runs::RunRecord>, String> {
    Ok(history(&state, &layout()))
}

fn history(state: &FleetState, layout: &Layout) -> Vec<runs::RunRecord> {
    // The Running now row counts its tasks from the live store (Coordination C).
    let live_tasks = state.0.lock().ok().and_then(|slot| {
        let fleet = slot.as_ref()?;
        let events =
            fleet.tasks.as_ref().and_then(|tasks| tasks.events_since(0).ok()).unwrap_or_default();
        Some(runs::tasks_touched(&events, &fleet.run_id))
    });
    runs::list_all(&layout.shell(), &runs::runs_dir(layout.root()), live_tasks)
}

/// The after-run review of one archived run (WP-45): counts and facts, written by no agent.
#[tauri::command(async)]
pub fn run_review(id: String) -> Result<crate::review::ReviewView, String> {
    crate::review::archived_view(&runs::runs_dir(layout().root()), &id)
}

/// The project an archived run was against, for its standing orders.
fn run_target(id: &str) -> Result<std::path::PathBuf, String> {
    runs::recorded_target(&runs::runs_dir(layout().root()), id)
        .ok_or_else(|| format!("run {id} recorded no project"))
}

#[derive(serde::Serialize)]
pub struct StandingOrdersView {
    pub project: String,
    pub orders: Vec<crate::standing_orders::Entry>,
}

/// The standing orders of the project run `id` was against (D-404), retired ones included.
#[tauri::command]
pub fn standing_orders_list(id: String) -> Result<StandingOrdersView, String> {
    let target = run_target(&id)?;
    let project = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(StandingOrdersView { project, orders: crate::standing_orders::all(&layout(), &target)? })
}

/// Accept a finding as a standing order. The operator's act; no agent calls this.
#[tauri::command]
pub fn standing_order_add(
    id: String,
    text: String,
    check: Option<String>,
) -> Result<crate::standing_orders::Entry, String> {
    crate::standing_orders::add(&layout(), &run_target(&id)?, &text, check.as_deref(), &id)
}

#[tauri::command]
pub fn standing_order_retire(id: String, order: String) -> Result<(), String> {
    crate::standing_orders::retire(&layout(), &run_target(&id)?, &order)
}

/// What Land would do for run `id` (D-401). Reads only; the prediction's objects stay in scratch.
#[tauri::command(async)]
pub fn land_preview(id: String) -> crate::land::LandState {
    let layout = layout();
    crate::land::preview(
        &runs::runs_dir(layout.root()),
        &layout.shell().join("integration-scratch"),
        &id,
    )
}

/// The Landing tab's path from worker branches to the operator's branch. Read only.
#[tauri::command(async)]
pub fn landing_trace(id: String) -> Result<crate::land::Trace, String> {
    crate::land::trace(&runs::runs_dir(layout().root()), &id)
}

/// The operator's Land press (D-266, D-400). The one write to the operator's trunk;
/// nothing else calls it.
#[tauri::command(async)]
pub fn land_run(id: String, seen: crate::land::Seen) -> crate::land::LandState {
    let layout = layout();
    crate::land::land(
        &runs::runs_dir(layout.root()),
        &layout.shell().join("integration-scratch"),
        &id,
        &seen,
    )
}

/// Replay one archived run's log, for the read-only History views.
#[tauri::command]
pub fn run_events(id: String, after: i64) -> Result<Vec<WireEvent>, String> {
    Ok(runs::events(&runs::runs_dir(layout().root()), &id, after)?
        .into_iter()
        .map(|(seq, event)| WireEvent { seq, event })
        .collect())
}

fn scoreboard_filter(repo: Option<String>, days: Option<u32>) -> fleetor_core::scoreboard::Filter {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    fleetor_core::scoreboard::Filter {
        repo,
        since_ms: days.map(|d| now - i64::from(d) * 86_400_000),
    }
}

/// Runs `read` with the live fleet's lineage and facts when a fleet is up.
fn with_live_run<R>(
    state: &State<'_, FleetState>,
    read: impl FnOnce(Option<crate::scoreboard::LiveRun<'_>>, &std::path::Path) -> R,
) -> Result<R, String> {
    let layout = layout();
    let live = scoreboard_read(state, &layout)?;
    let shell = layout.shell();
    let (started_ms, repo) = runs::live_fact(&shell);
    let seats_dir = crate::placement::pane_config_run(
        &shell,
        &crate::placement::SessionsId::new(
            live.as_ref().map(|v| v.lineage.clone()).unwrap_or_default(),
        ),
    );
    let attention = shell.join(crate::attention_record::FILE);
    let live_run = live.as_ref().map(|view| crate::scoreboard::LiveRun {
        view,
        seats_dir: &seats_dir,
        started_ms,
        repo,
        attention: &attention,
    });
    Ok(read(live_run, &runs::runs_dir(layout.root())))
}

/// The Scoreboard's rows: setups across every archived lineage and the live run
/// (WP-38, D-204), read on demand and kept by the repo and the last `days` days.
#[tauri::command(async)]
pub fn scoreboard_setups(
    state: State<'_, FleetState>,
    repo: Option<String>,
    days: Option<u32>,
) -> Result<crate::scoreboard::SetupsView, String> {
    let filter = scoreboard_filter(repo, days);
    with_live_run(&state, |live, runs| {
        crate::scoreboard::setups_cached(crate::scoreboard::cache(), runs, live, &filter)
    })
}

/// The Scoreboard's Teams rows: worker tasks by the fleet composition their run
/// launched with (WP-38, D-204), from the same cached lineages as the Setups rows.
#[tauri::command(async)]
pub fn scoreboard_teams(
    state: State<'_, FleetState>,
    repo: Option<String>,
    days: Option<u32>,
) -> Result<crate::scoreboard::TeamsView, String> {
    let filter = scoreboard_filter(repo, days);
    with_live_run(&state, |live, runs| {
        crate::scoreboard::teams_cached(crate::scoreboard::cache(), runs, live, &filter)
    })
}

/// The evidence behind one Setups row (WP-38, D-204): its tasks, context,
/// guardrail blocks and head-to-head, under the table's own filters. Reads
/// the stores and git only; nothing here starts or wakes an agent (D-110).
#[tauri::command(async)]
pub fn scoreboard_setup_detail(
    state: State<'_, FleetState>,
    role: String,
    harness: Option<String>,
    model: Option<String>,
    repo: Option<String>,
    days: Option<u32>,
) -> Result<fleetor_core::scoreboard::SetupDetail, String> {
    use fleetor_core::scoreboard::Role;
    let role = match role.as_str() {
        "orch" => Role::Orch,
        "worker" => Role::Worker,
        other => return Err(format!("no such role `{other}`")),
    };
    let target = state.0.lock().map_err(|e| e.to_string())?.as_ref().map(|f| f.target.get());
    let filter = scoreboard_filter(repo, days);
    let journal = crate::guardrail::journal_path(&layout().shell());
    let key = (role, harness, model);
    with_live_run(&state, |live, runs| {
        crate::scoreboard::setup_detail_cached(
            crate::scoreboard::cache(),
            runs,
            live.zip(target.as_deref()),
            &journal,
            &key,
            &filter,
        )
    })
}

/// The live run's tokens by seat (D-495), or `None` with no fleet up.
#[tauri::command(async)]
pub fn scoreboard_run_tokens(
    state: State<'_, FleetState>,
) -> Result<Option<Vec<crate::scoreboard::SeatTokens>>, String> {
    let (log, sessions) = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let Some(fleet) = guard.as_ref() else { return Ok(None) };
        (fleet.store.events_since(0).map_err(|e| e.to_string())?, fleet.sessions.clone())
    };
    let shell = layout().shell();
    let since_ms = runs::live_fact(&shell).0.ok_or("this run recorded no start time")?;
    let seats_dir = crate::placement::pane_config_run(&shell, &sessions);
    Ok(Some(crate::scoreboard::run_tokens(&seats_dir, &log, since_ms)))
}

fn scoreboard_read(
    state: &FleetState,
    layout: &Layout,
) -> Result<Option<crate::scoreboard::ScoreboardView>, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let Some(fleet) = guard.as_ref() else { return Ok(None) };
    let log = fleet.store.events_since(0).map_err(|e| e.to_string())?;
    let chain = match &fleet.tasks {
        Some(tasks) => tasks.events_since(0).map_err(|e| e.to_string())?,
        None => Vec::new(),
    };
    let chain: Vec<FleetEvent> = chain.into_iter().map(|(_, event)| event).collect();
    let (run_id, lineage) = (fleet.run_id.clone(), fleet.sessions.to_string());
    let target = fleet.target.get();
    drop(guard);
    Ok(Some(crate::scoreboard::live_counts(
        &runs::runs_dir(layout.root()),
        &layout.shell(),
        &run_id,
        &lineage,
        &log,
        &chain,
        &target,
    )))
}

/// Give a run a name that means something to the operator.
#[tauri::command]
pub fn run_rename(id: String, label: String) -> Result<(), String> {
    runs::rename(&runs::runs_dir(layout().root()), &id, &label)
}

#[tauri::command(async)]
pub fn run_delete(id: String, take_unlanded: Option<bool>) -> Result<(), String> {
    crate::lineage::delete(&layout(), &id, take_unlanded.unwrap_or(false))
}

/// Home's last-run card and Continue's seed for a lineage's newest sitting (D-445).
#[tauri::command(async)]
pub fn run_card(id: String) -> Result<crate::continuing::RunCard, String> {
    let mut card = crate::continuing::card(&runs::runs_dir(layout().root()), &id)?;
    card.findings =
        crate::continuing::findings(&layout(), card.target.as_deref().map(std::path::Path::new));
    Ok(card)
}

/// History rows' task counts (D-305's home).
#[tauri::command(async)]
pub fn run_counts(
    ids: Vec<String>,
) -> std::collections::HashMap<String, crate::continuing::Counts> {
    crate::continuing::row_counts(&runs::runs_dir(layout().root()), &ids)
}

/// What deleting a row would remove and keep, for its confirm (D-446).
#[tauri::command(async)]
pub fn run_delete_plan(id: String) -> Result<crate::lineage::DeletePlan, String> {
    crate::lineage::plan(&layout(), &id)
}

/// Save a run's JSON export wherever the operator points.
///
/// The dialog lives here rather than in the webview so no npm plugin has to be
/// added for it — `fleet_pick_target` set the pattern. `Ok(None)` means the
/// operator dismissed the dialog, which is not an error and must not be shown
/// as one.
// Off the main thread: a blocking dialog there hangs the app.
#[tauri::command(async)]
pub fn run_export(app: AppHandle, id: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;

    let suggested = format!("{id}-events.json");
    let Some(chosen) = app
        .dialog()
        .file()
        .set_file_name(&suggested)
        .add_filter("JSON", &["json"])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = chosen.into_path().map_err(|e| format!("that location has no usable path: {e}"))?;
    runs::export(&runs::runs_dir(layout().root()), &id, &path)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// `~` and `~/…` are what an operator types; `std::path` treats them as literal
/// directory names, so a typed home-relative path would silently miss.
fn expand_home(input: &str) -> Result<PathBuf, String> {
    if input != "~" && !input.starts_with("~/") {
        return Ok(PathBuf::from(input));
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set, so ~ cannot be expanded")?;
    let home = PathBuf::from(home);
    Ok(if input == "~" { home } else { home.join(&input[2..]) })
}

/// The config key behind "finish remaining tasks upon startup".
const STARTUP_TASKS_KEY: &str = "startup_tasks";

/// Whether the setting is on. Only a JSON `true` is; a missing or unreadable
/// config is off, which is the state where orch asks first.
fn startup_tasks_at(file: &Path) -> bool {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|config| config.get(STARTUP_TASKS_KEY).and_then(|v| v.as_bool()))
        .unwrap_or(false)
}

/// Set it and return what is now stored, which is what the switch renders.
fn set_startup_tasks_at(file: &Path, on: bool) -> Result<bool, String> {
    write_config_key_at(file, STARTUP_TASKS_KEY, on.into())?;
    Ok(startup_tasks_at(file))
}

#[tauri::command]
pub fn startup_tasks_get() -> bool {
    startup_tasks_at(&layout().config_file())
}

#[tauri::command]
pub fn startup_tasks_set(on: bool) -> Result<bool, String> {
    set_startup_tasks_at(&layout().config_file(), on)
}

/// Set one key in a config file, leaving every other key alone.
///
/// The one writer of that file, so a second setting cannot grow a second spelling
/// of "merge, don't clobber" that drops the first one.
pub(crate) fn write_config_key_at(
    file: &Path,
    key: &str,
    value: serde_json::Value,
) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let existing = std::fs::read_to_string(file).ok();
    let text = merge_config_key(existing.as_deref(), key, value)?;
    std::fs::write(file, text).map_err(|e| format!("write {}: {e}", file.display()))
}

/// The merge, kept pure so it is tested without writing to the operator's real
/// home directory. Unreadable or non-object config text is replaced rather than
/// treated as fatal — refusing to record a target the operator just picked would
/// leave the picker looking broken.
pub(crate) fn merge_config_key(
    existing: Option<&str>,
    key: &str,
    value: serde_json::Value,
) -> Result<String, String> {
    let mut root = existing
        .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::Value::Object(serde_json::Map::new()));
    root.as_object_mut().expect("just filtered to an object").insert(key.into(), value);
    serde_json::to_string_pretty(&root).map_err(|e| format!("encode config: {e}"))
}

/// **Quitting archives the session** (WP-28, D-086) — the whole of what closing
/// the app does to the fleet, in the one order that works.
///
/// Panes first, because they are the processes that cost money. Then the fleet,
/// which closes its store. Then the archive — the same `runs::rotate` launch and
/// bootstrap call, so there is still one archive path. Launch keeps archiving
/// (D-085) for the quit this never sees: a crash, a Force Quit, a `kill -9`.
///
/// Safe to call twice, and a normal window close does (`CloseRequested`, then
/// `RunEvent::Exit`): the second call finds no panes, no fleet and no live log.
pub fn quit(state: &FleetState, registry: &Arc<PaneRegistry>, gate: &GateHold) {
    let layout = layout();
    archive_after_teardown(&layout.shell(), &runs::runs_dir(layout.root()), gate, || {
        match state.0.lock() {
            Ok(mut slot) => teardown(&mut slot, registry),
            Err(_) => crate::pty::kill_all(registry),
        }
    });
}

/// What a webview that reloaded mid-run needs to show the live fleet again.
#[derive(Serialize)]
pub struct Reattach {
    #[serde(flatten)]
    boot: BootSnapshot,
    /// The run's log so far, oldest first, as `fleet://event` carried it.
    events: Vec<WireEvent>,
}

/// The live fleet, or `None` before a launch and after a stop: orch's pane is
/// up exactly while one runs. Reads only; nothing reaches a pane (D-110).
#[tauri::command(async)]
pub fn fleet_current(
    state: State<'_, FleetState>,
    registry: State<'_, Arc<crate::pty::PaneRegistry>>,
) -> Result<Option<Reattach>, String> {
    if !registry.is_up(PaneId::Orch)? {
        return Ok(None);
    }
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let Some(fleet) = guard.as_ref() else { return Ok(None) };
    let events = fleet
        .store
        .events_since(0)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(seq, event)| WireEvent { seq, event })
        .collect();
    Ok(Some(Reattach { boot: snapshot(fleet)?, events }))
}

/// **Stop fleet** on the running screen (D-381): quitting's teardown and archive,
/// with the app left open. Nothing is sent to a pane first (D-110).
#[tauri::command]
pub async fn fleet_stop(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        quit(
            &app.state::<FleetState>(),
            &app.state::<Arc<PaneRegistry>>(),
            &app.state::<Arc<GateHold>>(),
        );
        let _ = app.emit(EVENT_ARCHIVED, ());
    })
    .await
    .map_err(|e| format!("stop the fleet: {e}"))
}

/// The overview's activity lanes: attention changes and message times (D-382).
#[tauri::command(async)]
pub fn fleet_activity(state: State<'_, FleetState>) -> Result<crate::activity::Activity, String> {
    let shell = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        match guard.as_ref() {
            Some(fleet) => fleet.layout.shell(),
            None => return Ok(crate::activity::Activity::default()),
        }
    };
    Ok(crate::activity::read(&shell))
}

/// **The chat view's read** (D-255, D-383): new chat items from `pane`'s live
/// transcript since `cursor`, or why there are none.
#[tauri::command]
pub fn pane_chat(
    state: State<'_, FleetState>,
    pane: PaneId,
    cursor: Option<crate::chat::Cursor>,
) -> Result<crate::chat::Answer, String> {
    use crate::chat::Answer;
    let source = {
        let guard = state.0.lock().map_err(|e| e.to_string())?;
        let Some(fleet) = guard.as_ref() else { return Ok(Answer::NoTranscript) };
        fleet.gauges.source(pane)
    };
    let Some(source) = source else { return Ok(Answer::NoReader) };
    if !source.harness.has_chat() {
        return Ok(Answer::NoReader);
    }
    let Some(file) = source.harness.chat_file(&source) else { return Ok(Answer::NoTranscript) };
    let cwd = source.cwd.display().to_string();
    crate::chat::read_page(&file, cursor.as_ref(), |line, id| {
        source.harness.chat_items(line, id, &cwd)
    })
    .map(Answer::Page)
}

/// The handover a moved worker's session started from (D-508).
#[tauri::command]
pub fn fleet_handover(state: State<'_, FleetState>, pane: PaneId) -> Result<String, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    let fleet = guard.as_ref().ok_or("no fleet is running")?;
    crate::handover::latest(&fleet.layout.pane_config(&fleet.sessions, pane))
        .ok_or_else(|| format!("{pane} has no handover"))
}

/// Tear down, **then** archive. A function of its own so the order is something a
/// test holds rather than two lines that happen to be in sequence: `archive::freeze`
/// cannot take a database out of WAL mode while another connection has it open, and
/// rotation would then fall back to moving three files.
fn archive_after_teardown(shell: &Path, runs_dir: &Path, gate: &GateHold, teardown: impl FnOnce()) {
    teardown();
    archive_previous_run_under(shell, runs_dir, gate);
}

fn snapshot(fleet: &Fleet) -> Result<BootSnapshot, String> {
    let fleet_seats = running(&fleet.seats);
    let off = (1..)
        .take(fleet_seats.workers.len())
        .map(PaneId::Worker)
        .filter(|&pane| fleet_seats.is_off(pane))
        .map(|pane| pane.to_string())
        .collect();
    let seats = std::iter::once(PaneId::Orch)
        .chain(fleet_seats.live().map(|(slot, _)| PaneId::Worker(slot)))
        .map(|pane| pane.to_string())
        .collect();
    let mut suspended: Vec<PaneId> =
        fleet.suspended.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect();
    suspended.sort_by_key(|pane| match pane {
        PaneId::Worker(slot) => *slot,
        _ => 0,
    });
    let suspended = suspended.into_iter().map(|pane| pane.to_string()).collect();
    let latest_seq = fleet.store.latest_seq().map_err(|e| e.to_string())?;
    Ok(BootSnapshot { latest_seq, off, seats, suspended })
}

// --- display ------------------------------------------------------------------

/// The current git branch of `repo`, or a sensible default when git is silent.
fn git_branch(repo: &Path) -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(repo)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "main".to_string())
}

fn git_stdout(repo: &Path, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("git").arg("-C").arg(repo).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn fleet_config_for(target: &Path) -> FleetConfig {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| target.to_string_lossy().into_owned());
    FleetConfig {
        target: name,
        target_path: target.to_string_lossy().into_owned(),
        branch: git_branch(target),
        lead_model: "opus (operator)".to_string(),
        gate: "shell gate + peer review".to_string(),
        dirty: git_stdout(target, &["status", "--porcelain"]).map_or(0, |s| s.lines().count()),
        head: git_stdout(target, &["rev-parse", "--short", "HEAD"]),
        repo: placement::repo_state(target),
        part: None,
    }
}

/// Append a notice on the feed (best-effort; a store error is only logged).
fn note(store: &Arc<dyn Store>, level: NoticeLevel, text: &str) {
    if let Err(e) = store.append_event(&FleetEvent::Notice { level, text: text.into() }) {
        eprintln!("fleet: could not append notice: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fleetor_core::pane::PaneId;
    use fleetor_core::wire::{Hello, Op, OpResult};

    /// One limit check as the watcher runs it (D-366, D-367): a breach raises an item
    /// and halts, a raise lifts only its own reason, a keep holds, and an approved
    /// order's limits apply over the run's.
    #[test]
    fn a_limit_check_raises_halts_lifts_and_follows_the_order() {
        use crate::limits::Limits;
        let shell = std::env::temp_dir().join(format!("fl-limit-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&shell);
        let limits = Arc::new(Mutex::new(Limits {
            spend_usd: Some(0.0),
            time_min: Some(0),
            attempts: None,
        }));
        let live = Arc::new(crate::limits::Live::new(limits.clone()));
        let store: Arc<dyn Store> = Arc::new(SqliteStore::open_in_memory().unwrap());
        let w = LimitWatch {
            store: store.clone(),
            tasks: None,
            gauges: Arc::default(),
            live: live.clone(),
            shell: shell.clone(),
            run: "r".into(),
            started_ms: fleetor_core::time::now_ms(),
        };
        let raised = Mutex::new(Vec::<String>::new());
        let withdrawn = Mutex::new(Vec::<String>::new());
        let mut check = LimitCheck::default();
        let mut run = || {
            check.run(
                &w,
                &|item| {
                    raised.lock().unwrap().push(item.key);
                    Ok(())
                },
                &|key| withdrawn.lock().unwrap().push(key.to_string()),
            )
        };
        let halt = crate::guardrail::halt_dir(&shell).join("all");
        let pick = |key: &str, choice: &str| {
            live.apply(&crate::needs_you::Resolution {
                key: key.into(),
                choice: choice.into(),
                note: None,
            })
        };

        run();
        assert_eq!(*raised.lock().unwrap(), ["limit:spend", "limit:time"]);
        let reason = std::fs::read_to_string(&halt).unwrap();
        assert!(reason.contains("Spend") && reason.contains("0 min"), "{reason}");

        pick("limit:time", "raise-60");
        run();
        assert_eq!(
            std::fs::read_to_string(&halt).unwrap(),
            "Spend reached $0.00 of the $0.00 limit."
        );
        assert_eq!(*withdrawn.lock().unwrap(), ["limit:time"]);

        pick("limit:spend", "keep");
        run();
        assert!(halt.exists(), "a kept pause holds");
        assert_eq!(raised.lock().unwrap().len(), 2, "and is not asked again");

        let draft = "+++\ncheck = \"cargo test\"\n\n[limits]\nspend_usd = 5\n+++\n\n\
                     ## Situation\ns\n\n## Approach\na\n\n## Predicted result\np\n";
        let body = fleetor_core::order::parse_draft(draft).unwrap().body;
        store
            .append_event(&FleetEvent::OrderDrafted { draft: 1, from: PaneId::Orch, at: 1, body })
            .unwrap();
        store
            .append_event(&FleetEvent::OrderApproved { draft: 1, from: PaneId::Operator, at: 2 })
            .unwrap();
        run();
        let now = *limits.lock().unwrap();
        assert_eq!(
            (now.spend_usd, now.time_min),
            (Some(5.0), Some(60)),
            "the order's over the run's"
        );
        assert!(!halt.exists(), "the order's higher cap lifts the halt");
        let _ = std::fs::remove_dir_all(&shell);
    }
    use fleetor_ipc::Client;
    use std::time::Duration;

    /// A seat's tool calls are read once and served from the cache until a
    /// transcript changes: an unreadable but unchanged file still answers, and a
    /// grown one is read again.
    #[test]
    fn tool_calls_are_re_read_only_when_a_transcript_changes() {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("fleetor-cached-actions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("p")).unwrap();
        let file = dir.join("p").join("s.jsonl");
        let fixture = include_str!("../tests/fixtures/actions/claude-code.jsonl");
        std::fs::write(&file, fixture).unwrap();
        let h = placement::harness::by_name("claude-code").unwrap();

        let first = cached_actions(h, &dir).expect("a readable transcript");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        assert_eq!(
            cached_actions(h, &dir).as_ref(),
            Some(&first),
            "unchanged: served from the cache"
        );

        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        let line = fixture.lines().find(|l| l.contains("\"tool_use\"")).unwrap();
        let grown = line.replace("\"toolu_", "\"toolu_again_");
        std::fs::write(&file, format!("{fixture}{grown}\n")).unwrap();
        let again = cached_actions(h, &dir).expect("a readable transcript");
        assert!(again.len() > first.len(), "a grown transcript is read again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The target-shaped view of [`merge_config_key`], so these tests read as
    /// what they are about. `write_target` calls the generic writer directly.
    fn merge_target(existing: Option<&str>, target: &Path) -> Result<String, String> {
        merge_config_key(existing, "target", target.to_string_lossy().into_owned().into())
    }

    /// **Quitting closes the live log before archiving it** (WP-28, D-086), which is
    /// what makes the archive one self-contained file rather than the three-file
    /// fallback `archive::freeze` forces while anything still holds the database.
    #[test]
    fn quitting_closes_the_live_log_before_archiving_it_so_the_archive_is_one_file() {
        let root =
            std::env::temp_dir().join(format!("fleetor-quit-archive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let shell = root.join("_shell");
        let runs_dir = runs::runs_dir(&root);
        std::fs::create_dir_all(&shell).unwrap();
        let store: Arc<dyn Store> = Arc::new(SqliteStore::open(&shell.join("state.db")).unwrap());
        store
            .append_event(&FleetEvent::Message {
                id: fleetor_core::ids::new_id("msg"),
                from: PaneId::Orch,
                to: PaneId::Worker(1),
                body: "take the parser".into(),
                group: None,
                accepted: true,
                detail: None,
            })
            .unwrap();
        assert!(
            shell.join("state.db-wal").exists(),
            "precondition: a live WAL-mode log, as a running fleet has"
        );
        let mut live = Some(store);

        archive_after_teardown(&shell, &runs_dir, &GateHold::default(), || drop(live.take()));

        let rows = runs::list(&runs_dir);
        assert_eq!(rows.len(), 1, "the session is a run the moment the app has quit");
        let archive = runs_dir.join(&rows[0].id);
        assert!(archive.join("state.db").is_file());
        assert!(
            !archive.join("state.db-wal").exists(),
            "frozen into one file, which only works once the fleet's connection is closed",
        );
        assert!(
            !shell.join("state.db").exists(),
            "and nothing is left live for the next launch to archive"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// **Opening the app makes the last session a History row** (D-085), and says
    /// so on the feed the next fleet opens rather than into the void.
    #[test]
    fn the_session_left_in_the_live_slot_is_archived_at_launch_and_announced_later() {
        let root =
            std::env::temp_dir().join(format!("fleetor-launch-archive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let shell = root.join("_shell");
        let runs_dir = runs::runs_dir(&root);
        std::fs::create_dir_all(&shell).unwrap();
        {
            let store = SqliteStore::open(&shell.join("state.db")).unwrap();
            store
                .append_event(&FleetEvent::Message {
                    id: fleetor_core::ids::new_id("msg"),
                    from: PaneId::Orch,
                    to: PaneId::Worker(1),
                    body: "take the parser".into(),
                    group: None,
                    accepted: true,
                    detail: None,
                })
                .unwrap();
        }
        let gate = GateHold::default();

        archive_previous_run_under(&shell, &runs_dir, &gate);

        assert!(!shell.join("state.db").exists(), "the live slot is empty for the next fleet");
        assert_eq!(
            runs::list(&runs_dir).len(),
            1,
            "and the session is a History row before any fleet starts"
        );
        let held = gate.take_pending();
        assert!(
            held.iter().any(|(_, text)| text.contains("see History")),
            "held for the feed: {held:?}"
        );

        // A second launch with nothing live archives nothing and says nothing.
        archive_previous_run_under(&shell, &runs_dir, &gate);
        assert_eq!(runs::list(&runs_dir).len(), 1);
        assert!(gate.take_pending().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The wiring end to end over a **real unix socket**: bootstrap's hub and the
    /// real delivery loop over a real (empty) pane registry, dialled by a real
    /// client exactly the way the `fleet` CLI does.
    ///
    /// The pane here is genuinely not running, so the honest answer is a refusal
    /// that names it — not a park, and not a success the feed would have to walk
    /// back. `src-tauri/tests/panes.rs` runs the same path with live ptys.
    #[test]
    fn a_pane_op_crosses_the_real_socket_and_is_answered() {
        let dir = std::env::temp_dir().join(format!("fleetor-hub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("fleet.sock");

        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let store: Arc<dyn Store> = Arc::new(SqliteStore::open(&dir.join("state.db")).unwrap());

        let (app_tx, app_rx) = mpsc::unbounded_channel();
        let registry = Arc::new(PaneRegistry::new(Arc::new(|_, _| {}), dir.join("panes.pids")));
        deliver::spawn_delivery(
            &rt,
            registry.clone(),
            app_rx,
            store.clone(),
            Arc::new(GaugeSources::default()),
            |_| Err(String::new()),
        );
        let (_hub, shutdown) =
            spawn_hub(&rt, store.clone(), None, app_tx, sock.clone(), registry, None);

        let result = rt.block_on(async {
            let transport = UnixTransport::new(&sock);
            let mut client =
                connect(&transport, PaneId::Operator).await.expect("hub never came up");
            client
                .call(Op::Send { to: PaneId::Worker(1), text: "take T-4".into() })
                .await
                .expect("the hub answered")
        });

        let OpResult::Delivered { accepted, detail, .. } = result else {
            panic!("expected a delivery result, got {result:?}");
        };
        assert!(!accepted, "a pane that is not running cannot accept anything");
        assert!(
            detail.as_deref().unwrap_or_default().contains("worker-1"),
            "the refusal must name the pane: {detail:?}"
        );

        // And the attempt is on the record, body included.
        let logged = store
            .events_since(0)
            .unwrap()
            .into_iter()
            .any(|(_, e)| matches!(&e, FleetEvent::Message { body, accepted, .. } if body == "take T-4" && !accepted));
        assert!(logged, "a refused send must still reach the feed with its body");

        shutdown.notify_one();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **The gate's target is the next fleet's, never the running one's**
    /// (D-099 amending D-071): editing it under a live pane is accepted, moves
    /// neither the fleet nor its task store, and is what the next fresh launch
    /// runs on.
    #[test]
    fn a_target_edited_under_a_running_fleet_applies_to_the_next_launch() {
        let bench = Bench::new("retarget");
        let repo_a = bench.root.join("repo-a");
        bench.fresh();
        bench.bring_up_orch("sonnet");

        let repo_b = bench.root.join("repo-b");
        std::fs::create_dir_all(&repo_b).unwrap();
        adopt_target(&bench.layout, &bench.gate, &repo_b).expect("accepted with a pane up");

        assert_eq!(
            configured_target(&bench.layout).unwrap(),
            Some(repo_b.clone()),
            "the gate moved"
        );
        assert_eq!(bench.placing().unwrap().2, repo_a, "the running fleet did not");
        assert!(bench.registry.any_pane(), "and its pane is still up");
        assert!(bench.gate.harnesses.held().is_none(), "the reading was about repo-a");

        assert_eq!(bench.open_goal("one grammar"), OpResult::Recorded { record_id: "1".into() });
        assert!(
            bench.layout.task_store(&repo_a).is_file(),
            "the task store stayed with the fleet's target"
        );
        assert!(!bench.layout.task_store(&repo_b).exists());

        *bench.gate.harnesses.held() = Some(vec![logged_in("claude-code", AccountShape::ApiKey)]);
        bench.fresh();
        assert_eq!(bench.placing().unwrap().2, repo_b, "the next fleet runs where the gate points");
        assert!(bench.task_list().is_empty(), "on repo-b's own task store");
    }

    /// Every pane's config dir hangs off one root under `_shell`, `orch`
    /// included since WP-14 — which is the whole reason rotation archives its
    /// transcript without an arm of its own. A worker's path must not have moved
    /// while that was arranged, or four panes lose their trust flags at once.
    #[test]
    fn every_panes_config_dir_is_a_sibling_under_one_root() {
        let orch = layout().pane_config(&placement::SessionsId::new("run-1"), PaneId::Orch);
        let worker = layout().pane_config(&placement::SessionsId::new("run-1"), PaneId::Worker(2));
        // WP-27 R4: one level per run, and the seats are siblings *within* it.
        assert!(orch.ends_with("pane-config/run-1/orch"), "{}", orch.display());
        assert!(worker.ends_with("pane-config/run-1/worker-2"), "{}", worker.display());
        assert_eq!(orch.parent(), worker.parent(), "the transcript walk walks the parent");
        assert_eq!(worker.parent().unwrap(), layout().shell().join("pane-config").join("run-1"));
        // And a different run is a different directory — the whole of R4.
        let other = layout().pane_config(&placement::SessionsId::new("run-2"), PaneId::Orch);
        assert_ne!(orch, other, "two runs must not share a seat directory");
    }

    /// A picked target must land in the config without costing the operator
    /// whatever else they had put there by hand.
    #[test]
    fn recording_a_target_replaces_only_the_target() {
        let merged = merge_target(Some(r#"{"theme":"warm","target":"/old"}"#), Path::new("/new"));
        let config: serde_json::Value = serde_json::from_str(&merged.unwrap()).unwrap();
        assert_eq!(config["target"], serde_json::json!("/new"));
        assert_eq!(config["theme"], serde_json::json!("warm"), "an unrelated setting survived");
    }

    /// The picker must still work on a first run, and on a config someone has
    /// broken — refusing to record the folder they just chose would read as a
    /// broken picker rather than as a broken file.
    #[test]
    fn a_missing_or_unreadable_config_still_records_the_target() {
        for existing in [None, Some("not json at all"), Some("[]")] {
            let merged = merge_target(existing, Path::new("/picked")).unwrap();
            let config: serde_json::Value = serde_json::from_str(&merged).unwrap();
            assert_eq!(config["target"], serde_json::json!("/picked"), "{existing:?}");
        }
    }

    /// The round trip that matters: what the picker writes is what the next boot
    /// reads. Two functions on opposite ends of a restart, pinned together.
    #[test]
    fn what_the_picker_writes_is_what_bootstrap_reads_back() {
        let merged = merge_target(None, Path::new("/Users/me/code/thing")).unwrap();
        assert_eq!(parse_target(&merged).unwrap(), Some(PathBuf::from("/Users/me/code/thing")));
    }

    /// The hub binds a beat after it is spawned, so a client that dials once loses
    /// a race the real CLI doesn't (it is started by hand, long after boot).
    async fn connect(transport: &UnixTransport, pane: PaneId) -> Option<Client> {
        for _ in 0..100 {
            if let Ok(c) = Client::connect(transport, Hello::for_pane(pane)).await {
                return Some(c);
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        None
    }

    #[test]
    fn a_picked_folder_inside_a_repository_launches_on_the_whole_of_it() {
        let root = std::env::temp_dir().join(format!("fl-part-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join("apps/web")).unwrap();
        assert!(placement::git(&repo, &["init", "-q"]));
        let layout = Layout::under(root.join("fleet"));
        std::fs::create_dir_all(layout.root()).unwrap();
        let text = merge_target(None, &repo.join("apps/web")).unwrap();
        std::fs::write(layout.config_file(), text).unwrap();
        assert_eq!(configured_target(&layout).unwrap(), Some(repo.canonicalize().unwrap()));
        assert_eq!(picked_target(&layout).unwrap(), Some(repo.join("apps/web")), "kept as picked");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_the_configured_target_from_config_text() {
        assert_eq!(
            parse_target(r#"{"target": "/Users/me/code/thing"}"#).unwrap(),
            Some(PathBuf::from("/Users/me/code/thing")),
        );
    }

    /// A config that simply doesn't name a target is the ordinary case, not an
    /// error — it falls back to the testbed with a notice.
    #[test]
    fn a_config_without_a_target_is_not_an_error() {
        assert_eq!(parse_target("{}").unwrap(), None);
        assert_eq!(parse_target(r#"{"target": ""}"#).unwrap(), None);
        assert_eq!(parse_target(r#"{"target": "   "}"#).unwrap(), None);
    }

    /// A key this build does not read — a `dev_mode` left by an older one (D-094)
    /// — is ignored, and a target write leaves it in place.
    #[test]
    fn a_stale_key_in_the_config_is_ignored() {
        let stale = r#"{"dev_mode": true, "target": "/Users/me/code/thing"}"#;
        assert_eq!(parse_target(stale).unwrap(), Some(PathBuf::from("/Users/me/code/thing")));
        assert_eq!(parse_target(r#"{"dev_mode": true}"#).unwrap(), None);

        let merged = merge_target(Some(stale), Path::new("/picked")).unwrap();
        assert_eq!(parse_target(&merged).unwrap(), Some(PathBuf::from("/picked")));
        let config: serde_json::Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(config["dev_mode"], serde_json::json!(true));
    }

    /// A broken config must be loud. Reading it as "nothing configured" would put
    /// the fleet in the testbed while the operator believes it is in their repo.
    #[test]
    fn a_malformed_config_is_reported_rather_than_ignored() {
        assert!(parse_target("not json at all").is_err());
        assert!(
            parse_target(r#"{"target": 7}"#).is_err(),
            "a non-string target is a mistake, not an absence"
        );
    }

    // --- the operator's composer (WP-07) ---------------------------------------

    /// The composer's three targets are the fleet's three message verbs. A pane
    /// name is a `send`, `all` is the ordinary broadcast, `reply` is the
    /// ordinary reply — nothing here is a fourth kind of message.
    #[test]
    fn the_composers_target_picks_the_verb_and_never_invents_one() {
        assert_eq!(
            operator_op("worker-2", "ship it").unwrap(),
            Op::Send { to: PaneId::Worker(2), text: "ship it".into() },
        );
        assert_eq!(
            operator_op("2", "ship it").unwrap(),
            Op::Send { to: PaneId::Worker(2), text: "ship it".into() },
            "every spelling the CLI takes, the composer takes",
        );
        assert_eq!(
            operator_op("orch", "hi").unwrap(),
            Op::Send { to: PaneId::Orch, text: "hi".into() }
        );
        assert_eq!(operator_op("all", "stop").unwrap(), Op::Broadcast { text: "stop".into() });
        assert_eq!(operator_op("reply", "yes").unwrap(), Op::Reply { text: "yes".into() });
    }

    /// A slash command typed in the chat is a command op; a path is still a message (D-316).
    #[test]
    fn a_slash_command_from_the_composer_runs_in_the_terminal() {
        assert_eq!(
            operator_op("orch", "/model sonnet").unwrap(),
            Op::Cmd {
                to: PaneId::Orch,
                command: "/model sonnet".into(),
                why: OPERATOR_TYPED.into()
            }
        );
        assert_eq!(
            operator_op("orch", "/Users/me/notes.md is the file").unwrap(),
            Op::Send { to: PaneId::Orch, text: "/Users/me/notes.md is the file".into() }
        );
        assert_eq!(operator_op("all", "/clear").unwrap(), Op::Broadcast { text: "/clear".into() });
    }

    /// An empty body would be typed into a live terminal as a bare newline — a
    /// submitted empty turn in somebody's `claude`. Refused at the boundary,
    /// exactly as clap refuses it for a pane.
    #[test]
    fn the_composer_refuses_an_empty_message_and_an_unknown_target() {
        assert!(operator_op("worker-2", "   ").is_err());
        assert!(operator_op("all", "").is_err());
        let why = operator_op("sidebar", "hi").expect_err("not a participant");
        assert!(why.contains("sidebar"), "the refusal names what it was handed: {why}");
    }

    /// The vocabulary, at the seam where the UI reads it. Three words, and the
    /// one that does not exist is `delivered`.
    #[test]
    fn the_composer_reports_the_fleets_three_words_and_no_others() {
        let accepted = operator_result(OpResult::Delivered {
            msg_id: "msg-1".into(),
            accepted: true,
            detail: None,
        })
        .unwrap();
        assert_eq!(accepted.outcome, "accepted");
        assert_eq!(accepted.detail, None);

        let refused = operator_result(OpResult::Delivered {
            msg_id: "grp-1".into(),
            accepted: false,
            detail: Some("worker-3: pane worker-3 is dead".into()),
        })
        .unwrap();
        assert_eq!(refused.outcome, "undelivered", "the send happened; the arrival did not");
        assert!(refused.detail.unwrap().contains("worker-3"));

        assert_eq!(
            operator_result(OpResult::Recorded { record_id: "msg-2".into() }).unwrap().outcome,
            "recorded"
        );

        let error =
            operator_result(OpResult::Error { message: "nobody has messaged operator yet".into() })
                .expect_err("an error is an error");
        assert!(error.contains("nobody has messaged operator"), "{error}");
    }

    // --- the three properties that fail silently (WP-25 #36) ------------------
    //
    // Each is exercised against a machine a test *describes* rather than one it
    // arranges to be in: `HarnessReadiness`'s fields are all public and all owned,
    // which is what makes "codex installed but logged out" a value here instead of
    // a fixture. Zero tokens and no subprocess — nothing below probes anything.

    use harness::{AccountShape, HarnessReadiness, LoginState, ModelChoice};

    fn spec_of(name: &str) -> &'static harness::HarnessSpec {
        harness::by_name(name).expect("a registered harness").spec()
    }

    /// One harness's reading, with everything the three properties do not look at
    /// left in its "nothing to report" state.
    fn reading(name: &str, login: LoginState) -> HarnessReadiness {
        HarnessReadiness {
            harness: spec_of(name),
            invoked: name.to_string(),
            resolved: None,
            readings_agree: true,
            version: None,
            login,
            provider: None,
            models: Vec::new(),
            posture: harness::ResolvedPosture::default(),
        }
    }

    fn logged_in(name: &str, account: AccountShape) -> HarnessReadiness {
        reading(name, LoginState::LoggedIn(account))
    }

    fn seats_on(orch: &str, worker: &str) -> FleetSeats {
        FleetSeats {
            orch: SeatChoice { harness: orch.to_string(), model: None },
            workers: vec![
                Some(SeatChoice { harness: worker.to_string(), model: Some("m".into()) });
                4
            ],
        }
    }

    /// A machine with a readable login for both harnesses.
    fn logins() -> PlanOffer {
        PlanOffer::new(vec!["claude-code".into(), "codex".into()])
    }

    // --- a growing fleet (D-247) ----------------------------------------------

    fn codex_on(model: &str) -> Option<SeatChoice> {
        Some(SeatChoice { harness: "codex".into(), model: Some(model.into()) })
    }

    fn three_workers() -> FleetSeats {
        let mut seats = FleetSeats::unpicked();
        seats.workers = vec![seats.workers[0].clone(); 3];
        seats
    }

    #[test]
    fn an_added_seat_takes_the_next_slot_and_copies_the_last_live_worker_without_a_pick() {
        let mut seats = three_workers();
        seats.workers[2] = codex_on("m3");
        let (slot, choice) = seats.add_seat(|_| None);
        assert_eq!((slot, Some(choice)), (4, codex_on("m3")));

        seats.workers[1] = None;
        seats.workers[3] = None;
        assert_eq!(seats.add_seat(|_| None).0, 5, "no slot is reused");
        assert!(seats.is_off(PaneId::Worker(2)));

        seats.workers.iter_mut().for_each(|seat| *seat = None);
        let (_, choice) = seats.add_seat(|_| None);
        assert_eq!(choice, SeatChoice { harness: "claude-code".into(), model: None });
    }

    #[test]
    fn an_added_seat_takes_the_pick_spread_by_the_live_workers() {
        let mut seats = three_workers();
        let available = vec![
            crate::seat_pick::Available { name: "claude-code".into(), orchestrator: true },
            crate::seat_pick::Available { name: "codex".into(), orchestrator: false },
        ];
        let adder = seat_adder(Arc::new(Mutex::new(seats.clone())), available, Vec::new());
        let added = adder(None);
        assert_eq!((added.pane, added.harness.as_str()), (PaneId::Worker(4), "codex"));
        let (_, choice) = seats.add_seat(|spread| codex_on(&format!("m{spread}")));
        assert_eq!(Some(choice), codex_on("m3"), "the pick sees three live workers");
    }

    /// D-335: only a live worker is suspended, once; a resume needs a suspend.
    #[test]
    fn a_live_worker_is_suspended_once_and_resumed_only_after() {
        use crate::deliver::SeatOps;
        let mut picked = three_workers();
        picked.workers[2] = None;
        let path =
            std::env::temp_dir().join(format!("fleetor-suspend-{}.pids", std::process::id()));
        let ops = RunningSeats {
            add: |_| unreachable!("no seat is added"),
            offered: Vec::new(),
            gauges: Arc::default(),
            seats: Arc::new(Mutex::new(picked)),
            suspended: Arc::new(Mutex::new(HashSet::new())),
            moved: Arc::default(),
            registry: Arc::new(PaneRegistry::new(Arc::new(|_, _| {}), path)),
            place: Box::new(|slot| format!("fleet/x/worker-{slot} @ c0ffee1")),
        };
        assert_eq!(ops.suspend(PaneId::Worker(2)).unwrap(), "fleet/x/worker-2 @ c0ffee1");
        assert!(ops.suspended.lock().unwrap().contains(&PaneId::Worker(2)));
        assert!(ops.suspend(PaneId::Worker(2)).unwrap_err().contains("already suspended"));
        assert!(ops.suspend(PaneId::Worker(3)).unwrap_err().contains("not a seat"), "off");
        assert!(ops.suspend(PaneId::Worker(7)).unwrap_err().contains("not a seat"));
        assert!(ops.suspend(PaneId::Orch).unwrap_err().contains("not a worker"));
        assert!(ops.resume(PaneId::Worker(1)).unwrap_err().contains("not suspended"));
        ops.resume(PaneId::Worker(2)).unwrap();
        assert!(ops.suspended.lock().unwrap().is_empty());
    }

    /// D-508: the handover is kept first, then the seat runs the new pick in the same
    /// place, off its old session; the old one still counts as spent and limited.
    #[test]
    fn a_move_keeps_the_handover_and_the_old_session_behind_it() {
        use crate::deliver::SeatOps;
        let root = std::env::temp_dir().join(format!("fleetor-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let offered = |harness: &str, model: &str| fleetor_core::seats::HarnessOption {
            harness: harness.into(),
            models: vec![model.into()],
            at_limit: false,
            record: Vec::new(),
        };
        let gauges = Arc::new(GaugeSources::default());
        let ops = RunningSeats {
            add: |_| unreachable!("no seat is added"),
            offered: vec![offered("claude-code", "sonnet"), offered("codex", "gpt-5")],
            gauges: gauges.clone(),
            seats: Arc::new(Mutex::new(three_workers())),
            suspended: Arc::default(),
            moved: Arc::default(),
            registry: Arc::new(PaneRegistry::new(Arc::new(|_, _| {}), root.join("pids"))),
            place: Box::new(|_| String::new()),
        };
        let two = PaneId::Worker(2);
        let handover = || fleetor_core::Handover {
            pane: two,
            by: PaneId::Orch,
            reason: "its plan is used up".into(),
            tasks: Vec::new(),
            messages: Vec::new(),
            tree: String::new(),
            session: Vec::new(),
        };
        let to = |run: &str| run.parse::<SeatPick>().unwrap();
        let why = ops.move_to(two, to("codex/gpt-5"), handover()).unwrap_err();
        assert!(why.contains("has not started"), "{why}");

        gauges.record(
            two,
            crate::context_gauge::TranscriptSource {
                harness: harness::claude_code(),
                config_dir: root.clone(),
                cwd: root.clone(),
                window_tokens: None,
            },
        );
        let status = |used: u32| {
            let resets = fleetor_core::time::now_ms() / 1000 + 3600;
            format!(
                r#"{{"rate_limits":{{"five_hour":{{"used_percentage":{used},"resets_at":{resets}}}}}}}"#
            )
        };
        std::fs::write(root.join("fleetor-statusline.json"), status(40)).unwrap();
        let why = ops.move_to(two, to("codex/gpt-5"), handover()).unwrap_err();
        assert!(why.contains("not at its usage limit"), "{why}");
        assert!(crate::handover::latest(&root).is_none(), "a refused move writes nothing");

        std::fs::write(root.join("fleetor-statusline.json"), status(100)).unwrap();
        let why = ops.move_to(two, to("claude-code/sonnet"), handover()).unwrap_err();
        assert!(why.contains("claude-code is at its usage limit"), "{why}");
        let was = ops.move_to(two, to("codex/gpt-5"), handover()).unwrap();
        assert_eq!(was.harness, "claude-code");
        assert!(crate::handover::latest(&root).unwrap().contains("You are worker-2 now"));
        assert_eq!(ops.seats.lock().unwrap().workers[1], codex_on("gpt-5"));
        assert!(ops.moved.lock().unwrap().contains(&two), "no recorded session is resumed");
        assert!(gauges.source(two).is_none(), "the old session is not the seat's own");
        assert_eq!(gauges.with_past().len(), 1, "its spend still counts");
        assert!(ops.options().harnesses[0].at_limit, "its limit still shows");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// D-507: orch's picks are taken as named, and one that cannot run adds nobody.
    #[test]
    fn a_batch_starts_whole_on_what_orch_named_or_not_at_all() {
        use crate::deliver::SeatOps;
        let seats = Arc::new(Mutex::new(FleetSeats::unpicked()));
        let path = std::env::temp_dir().join(format!("fleetor-batch-{}.pids", std::process::id()));
        let offered = |harness: &str, model: &str| fleetor_core::seats::HarnessOption {
            harness: harness.into(),
            models: vec![model.into()],
            at_limit: false,
            record: Vec::new(),
        };
        let ops = RunningSeats {
            add: seat_adder(seats.clone(), Vec::new(), Vec::new()),
            offered: vec![offered("claude-code", "sonnet"), offered("codex", "gpt-5")],
            gauges: Arc::default(),
            seats: seats.clone(),
            suspended: Arc::default(),
            moved: Arc::default(),
            registry: Arc::new(PaneRegistry::new(Arc::new(|_, _| {}), path)),
            place: Box::new(|_| String::new()),
        };
        let picks = |names: &[&str]| names.iter().map(|n| n.parse().unwrap()).collect::<Vec<_>>();
        assert!(ops.add(picks(&["codex/gpt-5", "codex/gpt-9"])).unwrap_err().contains("gpt-9"));
        assert_eq!(seats.lock().unwrap().workers.len(), 1);

        let added = ops.add(picks(&["codex/gpt-5", "claude-code/sonnet"])).unwrap();
        assert_eq!(added[1].pane, PaneId::Worker(3));
        let runs: Vec<_> = ops.options().workers.iter().map(|w| w.run.to_string()).collect();
        assert_eq!(runs, ["claude-code", "codex/gpt-5", "claude-code/sonnet"]);
    }

    #[test]
    fn seats_are_added_without_a_cap() {
        let mut seats = FleetSeats::unpicked();
        for slot in DEFAULT_WORKERS + 1..=300 {
            assert_eq!(seats.add_seat(|_| None).0, slot, "D-498");
        }
        assert_eq!(seats.live().last().map(|(slot, _)| slot), Some(300));
        assert!(seats.validated().is_ok());
    }

    #[test]
    fn a_reopen_grows_to_every_recorded_seat_and_leaves_the_gaps_off() {
        let mut picked = FleetSeats::unpicked();
        picked.workers.truncate(2);
        let record: runs::PaneRecord = serde_json::from_value(serde_json::json!({
            "harness": "codex", "model": "m5", "transcript_format": "codex"
        }))
        .expect("a pane record");
        let recorded = [("worker-5".to_string(), record)].into_iter().collect();
        let seats = picked.with_recorded(&recorded);
        assert_eq!(seats.workers.len(), 5);
        assert_eq!(seats.workers[4], codex_on("m5"));
        assert!(seats.workers[..4].iter().all(Option::is_none), "unrecorded slots are off (D-443)");
    }

    #[test]
    fn a_fleet_has_one_or_more_worker_seats() {
        let sized = |n: usize| {
            let mut seats = FleetSeats::unpicked();
            seats.workers = vec![seats.workers[0].clone(); n];
            seats.validated()
        };
        assert!(sized(1).is_ok() && sized(9).is_ok() && sized(300).is_ok());
        assert!(sized(0).is_err());
    }

    #[test]
    fn an_added_seat_is_answered_and_listed_after_orch_and_the_live_workers() {
        let bench = Bench::new("add-seat");
        let mut seats = seats_on("claude-code", "claude-code");
        seats.workers.truncate(3);
        seats.workers[1] = None;
        seats.workers[2].as_mut().unwrap().model = Some("claude-opus-4".into());
        bench.gate.store_seats(seats);
        let snap = bench.launch(LaunchSource::Fresh { label: None }).expect("a fresh launch");
        assert_eq!(snap.seats, ["orch", "worker-1", "worker-3"]);
        assert!(snap.off.contains(&"worker-2".to_string()));

        let slot = bench.state.0.lock().unwrap();
        let fleet = slot.as_ref().expect("a live fleet");
        let (ack, rx) = oneshot::channel();
        fleet.app.send(AppCommand::AddSeats { picks: vec![], ack }).unwrap();
        let added = rx.blocking_recv().expect("answered").expect("a seat").remove(0);
        assert_eq!(added.pane, PaneId::Worker(4));
        assert_eq!(added.harness, "claude-code");
        assert_eq!(added.model, None, "D-248's pick with no evidence, not worker-3's model");
        assert_eq!(snapshot(fleet).unwrap().seats.last().unwrap(), "worker-4");
    }

    // --- one launch (D-099) ---------------------------------------------------
    //
    // Driven through `launch` over a scratch layout, a real registry and a gate
    // whose harness reading is described rather than probed.

    struct Bench {
        root: PathBuf,
        layout: Layout,
        state: FleetState,
        registry: Arc<PaneRegistry>,
        gate: GateHold,
        /// How many launches told the webview their verdict passed.
        launchings: Arc<std::sync::atomic::AtomicUsize>,
        /// How many background finishes told the webview they were done.
        archiveds: Arc<std::sync::atomic::AtomicUsize>,
        /// Every chain entry the `fleet://task` pipe carried.
        task_events: Arc<Mutex<Vec<FleetEvent>>>,
        steps: Arc<Mutex<Vec<LaunchStep>>>,
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("fl-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bench = Self {
                layout: Layout::under(&root),
                state: FleetState::default(),
                registry: Arc::new(PaneRegistry::new(Arc::new(|_, _| {}), root.join("panes.pids"))),
                gate: GateHold::default(),
                launchings: Arc::default(),
                archiveds: Arc::default(),
                task_events: Arc::default(),
                steps: Arc::default(),
                root,
            };
            *bench.gate.harnesses.held() =
                Some(vec![logged_in("claude-code", AccountShape::ApiKey)]);
            bench.pick("m");
            bench.point_at("repo-a");
            bench
        }

        /// Put every worker seat on `model`, as the gate's pickers would.
        fn pick(&self, model: &str) {
            let mut seats = seats_on("claude-code", "claude-code");
            for worker in seats.workers.iter_mut().flatten() {
                worker.model = Some(model.to_string());
            }
            self.gate.store_seats(seats);
        }

        /// Set the gate's target, as the Home input would.
        fn point_at(&self, repo: &str) -> PathBuf {
            let target = self.root.join(repo);
            std::fs::create_dir_all(&target).unwrap();
            let value = target.to_string_lossy().into_owned().into();
            write_config_key_at(&self.layout.config_file(), "target", value).unwrap();
            target
        }

        /// A launch, with the run it left behind archived by the time it returns.
        fn launch(&self, source: LaunchSource) -> Result<BootSnapshot, LaunchFailure> {
            let result = self.launch_unsettled(source);
            runs::sweep(&self.layout.shell(), &self.runs_dir());
            result
        }

        /// A launch as the app makes it: the old run's finish is still in flight.
        fn launch_unsettled(&self, source: LaunchSource) -> Result<BootSnapshot, LaunchFailure> {
            let offer = logins();
            let archiveds = self.archiveds.clone();
            let launchings = self.launchings.clone();
            let task_events = self.task_events.clone();
            let steps = self.steps.clone();
            let emit: FeedEmit = Arc::new(move |signal| {
                match signal {
                    Signal::Launching => {
                        launchings.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }
                    Signal::Task(wire) => task_events.lock().unwrap().push(wire.event),
                    Signal::Archived => {
                        archiveds.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }
                    Signal::Step(step) => steps.lock().unwrap().push(step),
                    Signal::Event(_) => {}
                }
                true
            });
            launch(
                &self.state,
                &self.registry,
                &self.gate,
                self.layout.clone(),
                &offer,
                source,
                emit,
            )
        }

        fn fresh(&self) {
            self.launch(LaunchSource::Fresh { label: None })
                .expect("a fresh launch on a logged-in machine");
        }

        fn reopen(&self, id: &str) -> Result<BootSnapshot, LaunchFailure> {
            self.launch(LaunchSource::Reopen { id: id.to_string() })
        }

        /// A pane of the live fleet: recorded as placement records one, with a
        /// real pty behind it. `sleep` stands in for the harness.
        fn bring_up_orch(&self, model: &str) {
            let spec = harness::claude_code().spec();
            runs::record_pane(&self.layout.shell(), "orch", spec, Some(model));
            let mut cmd = portable_pty::CommandBuilder::new("sleep");
            cmd.arg("30");
            self.registry.spawn(PaneId::Orch, cmd, spec, 24, 80).expect("a pty for sleep");
        }

        /// What the live fleet places against: orch's model, the workers' model, the target.
        fn placing(&self) -> Option<(Option<String>, Option<String>, PathBuf)> {
            let slot = self.state.0.lock().unwrap();
            let fleet = slot.as_ref()?;
            let seats = running(&fleet.seats).clone();
            let worker = seats.workers[0].as_ref().and_then(|w| w.model.clone());
            Some((seats.orch.model, worker, fleet.target.get()))
        }

        fn runs_dir(&self) -> PathBuf {
            runs::runs_dir(self.layout.root())
        }

        /// One task operation as the operator, through the live fleet's hub.
        fn task(&self, action: fleetor_core::wire::TaskAction) -> OpResult {
            let slot = self.state.0.lock().unwrap();
            let fleet = slot.as_ref().expect("a live fleet");
            fleet.rt.block_on(fleet.hub.handle(PaneId::Operator, Op::Task { action }))
        }

        fn open_goal(&self, outcome: &str) -> OpResult {
            self.task(fleetor_core::wire::TaskAction::Post {
                goal: true,
                outcome: outcome.into(),
                technical: vec![],
                vision: vec!["it reads as one thing".into()],
                instructions: None,
                parent: None,
                converges_on: None,
                kill: None,
            })
        }

        fn task_list(&self) -> Vec<fleetor_core::task::TaskRecord> {
            match self.task(fleetor_core::wire::TaskAction::List) {
                OpResult::Board { tasks, .. } => tasks,
                other => panic!("expected the task list, got {other:?}"),
            }
        }

        fn launchings(&self) -> usize {
            self.launchings.load(std::sync::atomic::Ordering::SeqCst)
        }

        /// The live fleet's run id and sessions id.
        fn ids(&self) -> (String, String) {
            let slot = self.state.0.lock().unwrap();
            let fleet = slot.as_ref().expect("a live fleet");
            (fleet.run_id.clone(), fleet.sessions.to_string())
        }

        /// Every archived run folder, lineage members included.
        fn archives(&self) -> Vec<PathBuf> {
            let Ok(entries) = std::fs::read_dir(self.runs_dir()) else { return Vec::new() };
            let mut dirs: Vec<_> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.join("state.db").is_file())
                .collect();
            dirs.sort();
            dirs
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            teardown(&mut self.state.0.lock().unwrap_or_else(|e| e.into_inner()), &self.registry);
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// The recorder runs with the fleet and its file goes into the run's archive when the
    /// next launch ends the fleet (D-207).
    #[test]
    fn a_fleet_records_its_panes_attention_and_the_archive_keeps_the_record() {
        let bench = Bench::new("attention-record");
        bench.fresh();
        bench.bring_up_orch("claude-recorded");
        let live = bench.layout.shell().join(crate::attention_record::FILE);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
        while !std::fs::read_to_string(&live).unwrap_or_default().contains("\"orch\"") {
            assert!(std::time::Instant::now() < deadline, "the recorder never sampled orch");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        bench.fresh();
        let kept = bench.archives();
        assert_eq!(kept.len(), 1);
        let record =
            std::fs::read_to_string(kept[0].join(crate::attention_record::FILE)).expect("archived");
        assert!(record.contains("\"pane\":\"orch\""), "{record}");
        assert!(!live.exists(), "the new fleet starts with no record of the old one");
    }

    /// The steps on screen are the launch's own, and saving a fleet is one only when
    /// a fleet was running; a refusal stops at the check (D-491).
    #[test]
    fn a_launch_says_each_step_it_takes() {
        use LaunchStep::{Checking, Closing, Opening};
        let bench = Bench::new("steps");
        let steps = || std::mem::take(&mut *bench.steps.lock().unwrap());
        let fresh = || LaunchSource::Fresh { label: None };
        bench.launch(fresh()).expect("launches");
        assert_eq!(steps(), [Checking, Opening]);
        bench.launch(fresh()).expect("launches over the first");
        assert_eq!(steps(), [Checking, Closing, Opening]);
        let gone = LaunchSource::Reopen { id: "no-such-run".into() };
        assert!(bench.launch(gone).is_err());
        assert_eq!(steps(), [Checking]);
    }

    /// **The reported bug** (D-099): New fleet while a reopened run is live starts
    /// a fleet on the gate's picks, and the reopened run goes to History.
    #[test]
    fn a_new_fleet_after_a_reopen_places_the_gates_seats_and_archives_the_reopened_run() {
        let bench = Bench::new("after-reopen");
        let repo_a = bench.root.join("repo-a");
        bench.fresh();
        bench.bring_up_orch("claude-recorded");
        bench.fresh();
        assert!(!bench.registry.any_pane(), "the first fleet's pane went with it");
        let first = runs::list(&bench.runs_dir())[0].id.clone();

        // The gate moves on; the reopen must not follow it, and must not move it.
        bench.pick("claude-gate");
        bench.reopen(&first).expect("the first run reopens");
        let (orch, workers, target) = bench.placing().expect("a reopened fleet");
        assert_eq!(
            orch.as_deref(),
            Some("claude-recorded"),
            "a reopen places what the run recorded"
        );
        assert_eq!(workers, None, "the run never placed a worker, so none comes back (D-443)");
        assert_eq!(target, repo_a);
        assert_eq!(
            bench.gate.seats().orch.model,
            None,
            "and the gate is left for the next new fleet"
        );
        bench.bring_up_orch("claude-recorded");

        bench.fresh();

        let (orch, workers, _) = bench.placing().expect("a new fleet");
        assert_eq!(
            (orch, workers.as_deref()),
            (None, Some("claude-gate")),
            "the new fleet is the gate's"
        );
        assert!(!bench.registry.any_pane(), "the reopened run's pane is gone");
        assert_eq!(
            bench.archives().len(),
            3,
            "the first run, the empty second, and the reopened sitting"
        );
    }

    /// The startup setting is one key in `config.json`, read at each launch,
    /// and a reopen follows it too (D-109).
    #[test]
    fn the_startup_setting_is_read_at_each_launch_and_a_reopen_follows_it() {
        let bench = Bench::new("startup");
        let config = bench.layout.config_file();
        let startup = || bench.state.0.lock().unwrap().as_ref().unwrap().context.startup;

        bench.fresh();
        assert_eq!(startup(), Startup::Ask, "off by default");
        bench.bring_up_orch("claude-recorded");
        let (first, _) = bench.ids();

        assert_eq!(set_startup_tasks_at(&config, true), Ok(true));
        assert!(configured_target(&bench.layout).unwrap().is_some(), "the target key survives");
        bench.fresh();
        assert_eq!(startup(), Startup::Resume);

        bench.reopen(&first).expect("the first run reopens");
        assert_eq!(startup(), Startup::ReopenedResume, "a reopen follows the setting");
        assert_eq!(set_startup_tasks_at(&config, false), Ok(false));
        bench.fresh();
        let newest = runs::list(&bench.runs_dir())
            .into_iter()
            .find(|r| r.reopened > 0)
            .expect("the reopened lineage")
            .id;
        bench.reopen(&newest).expect("the lineage reopens again from its newest sitting");
        assert_eq!(startup(), Startup::ReopenedAsk);

        std::fs::write(&config, r#"{"startup_tasks":"true"}"#).unwrap();
        assert!(!startup_tasks_at(&config), "only a JSON true is on");
    }

    /// **Continue keeps the approved order** (D-441, R1): the reopened log carries
    /// the order's events, so its fold comes back approved, with no new round.
    #[test]
    fn a_reopen_keeps_the_approved_order() {
        use fleetor_core::order::{self, OrderBody, OrderStatus};
        let bench = Bench::new("order-reopen");
        bench.fresh();
        bench.bring_up_orch("sonnet");
        let (first, _) = bench.ids();
        {
            let slot = bench.state.0.lock().unwrap();
            let store = &slot.as_ref().unwrap().store;
            for event in [
                FleetEvent::OrderDrafted {
                    draft: 1,
                    from: PaneId::Orch,
                    at: 1,
                    body: OrderBody { check: Some("cargo test".into()), ..OrderBody::default() },
                },
                FleetEvent::OrderIntent {
                    from: PaneId::Operator,
                    at: 2,
                    purpose: Some("configs load".into()),
                    end_state: Some("no errors".into()),
                },
                FleetEvent::OrderApproved { draft: 1, from: PaneId::Operator, at: 3 },
            ] {
                store.append_event(&event).unwrap();
            }
        }
        bench.fresh();
        bench.reopen(&first).expect("the first run reopens");

        let slot = bench.state.0.lock().unwrap();
        let log = slot.as_ref().unwrap().store.events_since(0).unwrap();
        let view = order::fold(log.iter().map(|(_, e)| e));
        assert_eq!(view.status, OrderStatus::Approved);
        assert_eq!(view.intent.purpose.as_deref(), Some("configs load"));
        assert_eq!(view.body.check.as_deref(), Some("cargo test"));
    }

    /// D-335: a seat the run ended with suspended reopens suspended, refused by
    /// spawn and the hub, and named in the boot snapshot; a resumed one does not.
    #[test]
    fn a_reopen_keeps_its_suspended_seats_suspended() {
        let bench = Bench::new("suspend-reopen");
        bench.fresh();
        bench.bring_up_orch("sonnet");
        let spec = harness::claude_code().spec();
        for worker in ["worker-1", "worker-2"] {
            runs::record_pane(&bench.layout.shell(), worker, spec, None);
        }
        let (first, _) = bench.ids();
        {
            let slot = bench.state.0.lock().unwrap();
            let store = &slot.as_ref().unwrap().store;
            let (orch, operator) = (PaneId::Orch, PaneId::Operator);
            for event in [
                FleetEvent::SeatSuspended { pane: PaneId::Worker(1), by: orch, reason: "x".into() },
                FleetEvent::SeatSuspended { pane: PaneId::Worker(2), by: orch, reason: "y".into() },
                FleetEvent::SeatResumed { pane: PaneId::Worker(1), by: operator },
            ] {
                store.append_event(&event).unwrap();
            }
        }
        bench.fresh();
        bench.reopen(&first).expect("the first run reopens");

        let slot = bench.state.0.lock().unwrap();
        let fleet = slot.as_ref().unwrap();
        assert_eq!(snapshot(fleet).unwrap().suspended, vec!["worker-2".to_string()]);
        let send = Op::Send { to: PaneId::Worker(2), text: "hello".into() };
        let refused = fleet.rt.block_on(fleet.hub.handle(PaneId::Orch, send));
        assert!(
            matches!(&refused, OpResult::Error { message } if message.contains("suspended")),
            "{refused:?}"
        );
    }

    /// **Goals and tasks belong to the target and outlive the run** (D-100): a
    /// relaunch reads them back, another target has its own, the entries ride
    /// their own pipe, and none of them enters the run log.
    #[test]
    fn goals_and_tasks_follow_the_fleets_target_across_launches() {
        let bench = Bench::new("tasks");
        let repo_a = bench.root.join("repo-a");
        bench.fresh();
        let (first_run, _) = bench.ids();

        assert_eq!(bench.open_goal("one grammar"), OpResult::Recorded { record_id: "1".into() });
        assert!(bench.layout.task_store(&repo_a).is_file(), "the store is the target's");
        assert!(
            !bench.layout.task_store(&repo_a).starts_with(bench.layout.shell()),
            "and outside the shell the panes may write to",
        );
        let noted =
            std::fs::read_to_string(bench.layout.target_dir(&repo_a).join("target.txt")).unwrap();
        assert_eq!(PathBuf::from(noted), repo_a.canonicalize().unwrap());

        let piped = || bench.task_events.lock().unwrap().len();
        for _ in 0..200 {
            if piped() > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(piped(), 1, "the entry reached the task pipe");
        {
            let slot = bench.state.0.lock().unwrap();
            let log = slot.as_ref().unwrap().store.events_since(0).unwrap();
            assert!(
                !log.iter()
                    .any(|(_, e)| matches!(e, FleetEvent::Chain { .. } | FleetEvent::Task { .. })),
                "no task entry is in the run log",
            );
        }

        bench.fresh();
        let (second_run, _) = bench.ids();
        assert_ne!(first_run, second_run);
        assert_eq!(bench.open_goal("one parser"), OpResult::Recorded { record_id: "2".into() });
        let list = bench.task_list();
        assert_eq!(list.len(), 2, "the first session's goal is still there");
        assert_eq!(list[0].chain[0].run, first_run);
        assert_eq!(list[1].chain[0].run, second_run);

        // The first run is archived by now, with the one goal it touched.
        let tasks_json = |run: &str| -> serde_json::Value {
            let text =
                std::fs::read_to_string(bench.runs_dir().join(run).join("tasks.json")).unwrap();
            serde_json::from_str(&text).unwrap()
        };
        let archived = tasks_json(&first_run);
        assert_eq!(archived["run"], first_run.as_str());
        assert_eq!(archived["tasks"].as_array().unwrap().len(), 1);
        assert_eq!(archived["tasks"][0]["number"], 1);
        assert_eq!(archived["tasks"][0]["chain"][0]["entry"], "opened");
        let history = runs::list(&bench.runs_dir());
        assert_eq!(
            history.iter().find(|r| r.id == first_run).unwrap().tasks,
            1,
            "History counts from tasks.json"
        );

        let live = task_snapshot(&bench.state, &bench.layout).unwrap();
        assert!(live.live);
        assert_eq!((live.events.len(), live.run.as_deref()), (2, Some(second_run.as_str())));

        // The gate moves to another repo; the next fleet's tasks are that repo's.
        let repo_b = bench.point_at("repo-b");
        bench.fresh();
        assert!(bench.task_list().is_empty(), "another target has its own store");
        let second = tasks_json(&second_run);
        let numbers: Vec<_> =
            second["tasks"].as_array().unwrap().iter().map(|t| t["number"].clone()).collect();
        assert_eq!(
            numbers,
            vec![serde_json::json!(2)],
            "only what that run touched, not the whole store"
        );

        // With no fleet no tasks are shown (D-117), and a target that never
        // had a store is not given one.
        teardown(&mut bench.state.0.lock().unwrap(), &bench.registry);
        let repo_a = bench.point_at("repo-a");
        let gate = task_snapshot(&bench.state, &bench.layout).unwrap();
        assert!(!gate.live && gate.run.is_none());
        assert!(gate.events.is_empty(), "repo-a's two goals stay hidden without a fleet");
        assert!(bench.layout.task_store(&repo_a).is_file(), "hidden, not deleted");
        let repo_c = bench.point_at("repo-c");
        assert!(task_snapshot(&bench.state, &bench.layout).unwrap().events.is_empty());
        assert!(!bench.layout.target_dir(&repo_c).exists(), "reading never creates a store");
        assert!(bench.layout.task_store(&repo_b).is_file());
    }

    /// **The live Scoreboard reads the fleet that is up and nothing else** (WP-34):
    /// no fleet is an empty view rather than an invented run, a fresh fleet has no
    /// seats yet, and a reopened fleet's own run stays apart from its parent's.
    #[test]
    fn the_live_scoreboard_is_empty_without_a_fleet_and_names_its_own_run() {
        let bench = Bench::new("scoreboard");
        let none = scoreboard_read(&bench.state, &bench.layout).unwrap().unwrap_or_default();
        assert!(!none.live && none.id.is_empty() && none.board.seats.is_empty());

        bench.fresh();
        bench.bring_up_orch("claude-recorded");
        let (first, _) = bench.ids();
        let fresh = scoreboard_read(&bench.state, &bench.layout).unwrap().unwrap_or_default();
        assert!(fresh.live && fresh.id == first);
        assert!(fresh.board.seats.is_empty(), "nothing counted yet, so no rows");

        bench.fresh();
        bench.reopen(&first).expect("a reopen of the run just left");
        let (second, _) = bench.ids();
        let reopened = scoreboard_read(&bench.state, &bench.layout).unwrap().unwrap_or_default();
        let runs: Vec<_> = reopened.runs.iter().map(|r| r.id.clone()).collect();
        assert_eq!(runs, vec![first, second], "the parent's runs, then this one");
    }

    /// **One row, three states** (stories 18, 20, 22, 25): the run a launch
    /// leaves is archiving while its finish is in flight and archived after,
    /// under the id it ran as; the new fleet is the running row and hears about it.
    #[test]
    fn the_run_left_behind_is_archiving_until_its_background_finish_lands() {
        let bench = Bench::new("rows");
        bench.fresh();
        let (first, _) = bench.ids();
        let rows = || -> Vec<(String, runs::RunState)> {
            history(&bench.state, &bench.layout).into_iter().map(|r| (r.id, r.state)).collect()
        };
        assert_eq!(
            rows(),
            vec![(first.clone(), runs::RunState::Running)],
            "the live run is a History row"
        );

        let held = runs::hold_finishes();
        bench.launch_unsettled(LaunchSource::Fresh { label: None }).expect("a second fleet");
        let (second, _) = bench.ids();
        assert_eq!(
            rows(),
            vec![
                (second.clone(), runs::RunState::Running),
                (first.clone(), runs::RunState::Archiving)
            ],
            "the launch returned with the old run still staged",
        );
        assert!(bench.archives().is_empty());
        let refused = bench
            .launch_unsettled(LaunchSource::Reopen { id: first.clone() })
            .expect_err("a run mid-archive does not reopen");
        assert!(!refused.torn_down, "and the refusal cost nothing: {}", refused.reason);
        drop(held);

        let told = || {
            let slot = bench.state.0.lock().unwrap();
            let log = slot.as_ref().unwrap().store.events_since(0).unwrap();
            log.iter().any(|(_, e)| matches!(e, FleetEvent::Notice { text, .. } if text.contains("previous run archived")))
        };
        for _ in 0..500 {
            if told() && bench.archiveds.load(std::sync::atomic::Ordering::SeqCst) == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(told(), "the new fleet's feed says the old run is in History");
        assert_eq!(bench.archiveds.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            rows(),
            vec![(second, runs::RunState::Running), (first.clone(), runs::RunState::Archived)],
            "the same row, now archived",
        );
        assert!(bench.runs_dir().join(&first).join("manifest.json").is_file());
    }

    /// **A refusal kills nothing** (stories 10, 27): the verdict runs before the
    /// teardown, so the running fleet and its panes survive it.
    #[test]
    fn a_launch_refused_at_the_verdict_leaves_the_running_fleet_untouched() {
        let bench = Bench::new("refused");
        bench.fresh();
        assert_eq!(
            bench.launchings(),
            1,
            "a first launch, with nothing to tear down, still says so"
        );
        bench.bring_up_orch("m");

        let unknown = bench.reopen("2020-01-01T00-00-00Z").expect_err("no such run");
        assert!(!unknown.torn_down && unknown.reason.contains("no such run"), "{unknown:?}");

        *bench.gate.harnesses.held() = Some(vec![reading(
            "claude-code",
            LoginState::NoCredential { summary: "records no login".into(), provider_key: None },
        )]);
        let logged_out = bench
            .launch(LaunchSource::Fresh { label: None })
            .expect_err("a logged-out fleet may not start");
        assert!(
            !logged_out.torn_down && logged_out.reason.contains("records no login"),
            "{logged_out:?}"
        );

        assert!(bench.registry.any_pane(), "the running fleet's pane is still up");
        assert!(bench.placing().is_some(), "and so is the fleet");
        assert!(
            bench.archives().is_empty(),
            "nothing was archived for a launch that never started"
        );
        assert_eq!(bench.launchings(), 1, "and the webview was told nothing, so it resets nothing");
    }

    /// **A reopen runs on the target it recorded** (stories 8, 9), whatever the
    /// gate holds, and is refused before teardown once that folder is gone.
    #[test]
    fn a_reopen_uses_its_recorded_target_and_refuses_when_that_folder_is_gone() {
        let bench = Bench::new("target");
        let repo_a = bench.root.join("repo-a");
        bench.fresh();
        bench.bring_up_orch("m");
        let repo_b = bench.point_at("repo-b");
        bench.fresh();
        assert_eq!(bench.placing().unwrap().2, repo_b, "a fresh launch takes the gate's target");
        let on_a = runs::list(&bench.runs_dir())[0].id.clone();

        bench.reopen(&on_a).expect("repo A's session reopens while the gate is on repo B");
        assert_eq!(bench.placing().unwrap().2, repo_a);
        assert_eq!(
            configured_target(&bench.layout).unwrap(),
            Some(repo_b.clone()),
            "config is not written"
        );

        bench.fresh();
        let newest = runs::list(&bench.runs_dir())
            .into_iter()
            .find(|r| r.reopened > 0)
            .expect("repo A's lineage")
            .id;
        std::fs::remove_dir_all(&repo_a).unwrap();
        let gone = bench.reopen(&newest).expect_err("its folder is gone");
        assert!(!gone.torn_down && gone.reason.contains("no longer a folder"), "{gone:?}");
        assert_eq!(
            bench.placing().unwrap().2,
            repo_b,
            "the live fleet is the one that was running"
        );
    }

    /// D-442: a reopen places against its lineage's sessions, so orch's brief
    /// names the same integration worktree and branch as the first launch did.
    #[test]
    fn a_reopen_names_the_same_integration_tree_as_its_first_launch() {
        let bench = Bench::new("integration-reopen");
        let integration = || {
            let slot = bench.state.0.lock().unwrap();
            let fleet = slot.as_ref().unwrap();
            let target = fleet.target.get();
            let sessions = &fleet.context.sessions;
            (
                fleet.layout.integration_worktree(&target, sessions),
                placement::integration_branch(&target, sessions),
            )
        };
        bench.fresh();
        bench.bring_up_orch("m");
        let first = integration();
        bench.fresh();
        assert_ne!(integration(), first, "a new fleet gets its own integration tree");
        let id = runs::list(&bench.runs_dir())
            .into_iter()
            .map(|r| r.id)
            .find(|run| runs::recorded_panes(&bench.runs_dir(), run).contains_key("orch"))
            .expect("the first run, which placed orch");

        bench.reopen(&id).expect("the first run reopens");

        assert_eq!(integration(), first);
    }

    /// A run archived before targets were recorded reopens on the gate's, and
    /// says so on the feed.
    #[test]
    fn a_reopen_with_no_recorded_target_says_it_took_the_gates() {
        let bench = Bench::new("no-target");
        bench.fresh();
        bench.bring_up_orch("m");
        let repo_b = bench.point_at("repo-b");
        bench.fresh();
        let id = runs::list(&bench.runs_dir())[0].id.clone();
        let manifest_path = bench.runs_dir().join(&id).join("manifest.json");
        let mut manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&manifest_path).unwrap()).unwrap();
        manifest["run"].as_object_mut().unwrap().remove("target");
        std::fs::write(&manifest_path, manifest.to_string()).unwrap();

        bench.reopen(&id).expect("it still reopens");

        assert_eq!(bench.placing().unwrap().2, repo_b);
        let slot = bench.state.0.lock().unwrap();
        let said = slot.as_ref().unwrap().store.events_since(0).unwrap().into_iter().any(|(_, e)| {
            matches!(&e, FleetEvent::Notice { text, .. } if text.contains("recorded no target"))
        });
        assert!(said, "the fallback is on the feed");
    }

    /// A fresh run's manifest names its clone and its integration branch, which Land
    /// merges from (D-362).
    #[test]
    fn a_fresh_runs_manifest_names_its_clone_and_integration_branch() {
        let bench = Bench::new("manifest-branch");
        bench.fresh();
        let (run, sessions) = bench.ids();
        bench.fresh();
        let manifest: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(bench.runs_dir().join(&run).join("manifest.json")).unwrap(),
        )
        .unwrap();
        let target = bench.placing().unwrap().2;
        let want = placement::integration_branch(&target, &placement::SessionsId::new(&sessions));
        assert_eq!(manifest["run"]["integration_branch"], want.as_str(), "{manifest}");
        let clone = manifest["run"]["clone"].as_str().expect("the clone");
        let ok = std::process::Command::new("git")
            .args(["-C", clone, "rev-parse", "--verify", "-q", &format!("refs/heads/{want}")])
            .status()
            .unwrap()
            .success();
        assert!(ok, "{want} exists in {clone}");
    }

    #[test]
    fn a_name_given_at_new_fleet_labels_the_run_live_and_archived() {
        let bench = Bench::new("named-run");
        bench
            .launch(LaunchSource::Fresh { label: Some("  checkout flow ".into()) })
            .expect("a fresh launch");
        let (run, _) = bench.ids();
        let shell = bench.layout.shell();
        let live = runs::list_all(&shell, &bench.runs_dir(), Some(0));
        assert_eq!(
            live.iter().find(|r| r.id == run).map(|r| r.label.as_str()),
            Some("checkout flow")
        );
        bench.fresh();
        let archived = runs::list(&bench.runs_dir());
        assert_eq!(
            archived.iter().find(|r| r.id == run).map(|r| r.label.as_str()),
            Some("checkout flow")
        );
    }

    /// **Rapid relaunches each archive cleanly** (story 36): one self-contained
    /// folder per run left, frozen to a single file.
    #[test]
    fn rapid_relaunches_each_leave_one_single_file_archive() {
        let bench = Bench::new("rapid");
        let mut ids = Vec::new();
        for _ in 0..3 {
            bench.fresh();
            let (run, sessions) = bench.ids();
            assert_eq!(run, sessions, "a fresh run's seat directory is its own");
            ids.push(run);
        }
        // Launched within one second, which is one timestamp.
        assert_eq!(ids.iter().collect::<std::collections::BTreeSet<_>>().len(), 3, "{ids:?}");
        let archives = bench.archives();
        assert_eq!(archives.len(), 2, "two runs were left; the third is live");
        for (archive, id) in archives.iter().zip(&ids) {
            assert_eq!(
                archive.file_name().unwrap().to_string_lossy(),
                *id,
                "archived under the id it ran as"
            );
            let manifest = std::fs::read_to_string(archive.join("manifest.json")).unwrap();
            assert!(manifest.contains(&format!("\"sessions\": \"{id}\"")), "{manifest}");
            assert!(!archive.join("state.db-wal").exists(), "{} was not frozen", archive.display());
            assert!(
                archive.join("manifest.json").is_file(),
                "{} has no manifest",
                archive.display()
            );
        }
        assert!(
            bench.layout.shell().join("state.db").is_file(),
            "and the live slot holds the third"
        );
    }

    /// **A reopen places the seats the run ended with** (D-095, D-443): harness
    /// and model come from the record, an unrecorded worker comes back off, and a
    /// seat on a harness this build lacks keeps the gate's pick.
    #[test]
    fn recorded_seats_replace_the_gates_pick() {
        let claude = harness::claude_code().spec().name;
        let codex = crate::placement::codex::codex().spec().name;
        let recorded = std::collections::BTreeMap::from([
            ("orch".to_string(), pane_record(codex, Some("gpt-x"))),
            ("worker-1".to_string(), pane_record(codex, None)),
            ("worker-2".to_string(), pane_record("gamma-cli", Some("g"))),
        ]);

        let seats = seats_on(claude, claude).with_recorded(&recorded);

        assert_eq!(
            (seats.orch.harness.as_str(), seats.orch.model.as_deref()),
            (codex, Some("gpt-x"))
        );
        let w1 = seats.workers[0].as_ref().unwrap();
        assert_eq!((w1.harness.as_str(), w1.model.as_deref()), (codex, None));
        let w2 = seats.workers[1].as_ref().expect("an unplaceable record keeps the gate's pick");
        assert_eq!((w2.harness.as_str(), w2.model.as_deref()), (claude, Some("m")));
        assert_eq!(seats.workers.len(), 2, "the run never placed worker-3 or worker-4");
    }

    /// A seat switched off in the gate after the run still comes back (D-443).
    #[test]
    fn a_recorded_seat_the_gate_has_since_switched_off_comes_back() {
        let claude = harness::claude_code().spec().name;
        let mut gate = seats_on(claude, claude);
        gate.workers[2] = None;
        let recorded = std::collections::BTreeMap::from([
            ("orch".to_string(), pane_record(claude, None)),
            ("worker-3".to_string(), pane_record(claude, Some("sonnet"))),
        ]);

        let seats = gate.with_recorded(&recorded);

        let w3 = seats.workers[2].as_ref().expect("worker-3 was in the run");
        assert_eq!(w3.model.as_deref(), Some("sonnet"));
    }

    /// A seat orch added mid-run comes back too (D-247, D-443).
    #[test]
    fn a_seat_orch_added_comes_back() {
        let claude = harness::claude_code().spec().name;
        let recorded = std::collections::BTreeMap::from([
            ("orch".to_string(), pane_record(claude, None)),
            ("worker-5".to_string(), pane_record(claude, None)),
        ]);

        let seats = seats_on(claude, claude).with_recorded(&recorded);

        assert!(seats.workers.get(4).is_some_and(Option::is_some), "worker-5 was in the run");
        assert_eq!(seats.workers.len(), 5);
        assert!(seats.workers[..4].iter().all(Option::is_none), "1 to 4 never ran: {seats:?}");
    }

    fn pane_record(harness: &str, model: Option<&str>) -> runs::PaneRecord {
        runs::PaneRecord {
            harness: harness.to_string(),
            model: model.map(str::to_string),
            transcript_format: String::new(),
            session_id: None,
        }
    }

    /// A selection stored while seats chose a credential still parses; the field
    /// is ignored (D-118).
    #[test]
    fn a_seat_that_names_a_credential_still_parses() {
        let seat: SeatChoice =
            serde_json::from_str(r#"{"harness":"codex","model":null,"credential":"fleet_key"}"#)
                .expect("an old payload must not be rejected");
        assert_eq!(seat, SeatChoice { harness: "codex".into(), model: None });
    }

    /// **Story 11.** A seat on a harness this machine cannot log into stops the
    /// fleet at the gate, rather than spawning a pane onto a login prompt.
    #[test]
    fn a_seat_that_cannot_log_in_refuses_the_start() {
        let seats = seats_on("claude-code", "claude-code");
        let out = vec![reading(
            "claude-code",
            LoginState::NoCredential {
                summary: "records no login in ~/.claude.json".into(),
                provider_key: None,
            },
        )];

        let refused = StartVerdict::for_seats(&seats, &out, Vec::new(), &logins());
        assert_eq!(
            refused.refusals.len(),
            1 + seats.workers.len(),
            "every seat on the logged-out harness is named, not just the first",
        );
        let why = refused.why_it_will_not_start().expect("a logged-out fleet may not start");
        assert!(why.contains("orchestrator") && why.contains("worker 4"), "{why}");
        assert!(why.contains("records no login"), "the vendor's own sentence survives: {why}");
        assert!(why.contains("Re-check logins"), "and it says what to do next: {why}");

        let in_ = vec![logged_in("claude-code", AccountShape::ApiKey)];
        assert!(
            StartVerdict::for_seats(&seats, &in_, Vec::new(), &logins())
                .why_it_will_not_start()
                .is_none(),
            "a logged-in fleet starts",
        );

        // **`Unreadable` is not a refusal** (C14). A vendor that changed its report
        // format is a working installation, and stopping a fleet on a parse error is
        // the failure the narrow refusal exists to avoid.
        let unreadable =
            vec![reading("claude-code", LoginState::Unreadable { why: "unknown format".into() })];
        assert!(
            StartVerdict::for_seats(&seats, &unreadable, Vec::new(), &logins())
                .why_it_will_not_start()
                .is_none(),
            "a report this build could not parse must not stop a fleet",
        );
    }

    /// D-222: an `off` seat is never checked, costed or placed, whatever harness the
    /// rest of the machine could not log into.
    #[test]
    fn an_off_seat_is_neither_refused_nor_costed_nor_placed() {
        let mut seats = seats_on("claude-code", "claude-code");
        seats.workers[3] = None;
        let readings = vec![
            logged_in("claude-code", AccountShape::ApiKey),
            reading(
                "codex",
                LoginState::NoCredential {
                    summary: "no Codex credentials".into(),
                    provider_key: None,
                },
            ),
        ];
        let claude_only = PlanOffer::new(vec!["claude-code".into()]);
        let verdict = StartVerdict::for_seats(&seats, &readings, Vec::new(), &claude_only);
        assert!(verdict.refusals.is_empty(), "{:?}", verdict.refusals);
        let seats_named: Vec<&str> = verdict.cost.iter().map(|l| l.seats.as_str()).collect();
        assert_eq!(seats_named, ["orchestrator", "worker seats 1, 2 and 3"]);

        assert!(seats.spec_for(PaneId::Worker(4)).is_none());
        assert!(seats.is_off(PaneId::Worker(4)) && !seats.is_off(PaneId::Worker(3)));
        assert_eq!(seats.live().map(|(slot, _)| slot).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(seats.clone().validated(), Ok(seats.clone()));

        let (settled, fallbacks) = settle_models(seats.clone(), &readings);
        assert_eq!(settled.workers[3], None);
        assert!(fallbacks.iter().all(|f| f.seat != "worker 4"), "{fallbacks:?}");

        seats.workers = vec![None; 4];
        let alone = StartVerdict::for_seats(&seats, &readings, Vec::new(), &claude_only);
        assert!(alone.refusals.is_empty());
        assert_eq!(alone.cost.len(), 1);
        assert_eq!(alone.plan_seats, None);
    }

    /// A seat the operator cannot start is named, with the vendor's sentence or,
    /// where the vendor reports a login this machine cannot read, the login command.
    #[test]
    fn a_seat_that_cannot_start_is_named_and_told_how_to_log_in() {
        let seats = seats_on("claude-code", "codex");
        let logged_out = reading(
            "codex",
            LoginState::NoCredential { summary: "no Codex credentials".into(), provider_key: None },
        );
        let readings = vec![logged_in("claude-code", AccountShape::ApiKey), logged_out];

        let verdict = StartVerdict::for_seats(&seats, &readings, Vec::new(), &logins());
        let why = verdict.why_it_will_not_start().expect("a logged-out worker harness refuses");
        assert!(why.contains("worker 1"), "the refusal does not name the seat: {why}");
        assert!(why.contains("no Codex credentials"), "the vendor's sentence survives: {why}");
        assert!(!why.contains("was readable"), "the vendor's sentence was said twice: {why}");

        let readings = vec![
            logged_in("claude-code", AccountShape::ApiKey),
            logged_in("codex", AccountShape::ApiKey),
        ];
        let claude_only = PlanOffer::new(vec!["claude-code".into()]);
        let refused = StartVerdict::for_seats(&seats, &readings, Vec::new(), &claude_only);
        let unread = refused.refusals.iter().filter(|r| r.reason.contains("was readable")).count();
        assert_eq!(unread, 4, "one per worker seat: {:?}", refused.refusals);
        let why = refused.why_it_will_not_start().expect("a seat with no readable login refuses");
        assert!(why.contains("no codex login was readable"), "{why}");
        assert!(why.contains("`codex login`"), "the login command is named: {why}");
        for gone in ["API_KEY", ".env", " key"] {
            assert!(!why.contains(gone), "the refusal still offers a key: {why}");
        }
    }

    /// **Story 12.** Every seat spends the operator's own login, one sentence per
    /// role, and none mentions a key fleetor holds.
    #[test]
    fn the_cost_line_says_what_each_seat_spends() {
        let seats = seats_on("codex", "claude-code");
        let readings = vec![
            HarnessReadiness {
                provider: Some("openai".into()),
                ..logged_in("codex", AccountShape::SubscriptionPlan { plan: None })
            },
            logged_in("claude-code", AccountShape::ApiKey),
        ];
        let verdict = StartVerdict::for_seats(&seats, &readings, Vec::new(), &logins());

        let orch = verdict.cost.iter().find(|line| line.seats == "orchestrator").expect("a line");
        assert_eq!(orch.harness, "codex");
        assert!(orch.sentence.contains("your own login"), "{}", orch.sentence);
        assert!(
            orch.sentence.contains("subscription plan"),
            "the shape is named: {}",
            orch.sentence
        );
        assert!(
            orch.sentence.contains("on openai"),
            "and the provider it resolved: {}",
            orch.sentence
        );
        assert!(
            orch.sentence.contains("your own subscription quota"),
            "\"it will spend tokens\" is not the warning when it spends a plan: {}",
            orch.sentence,
        );

        let workers =
            verdict.cost.iter().find(|line| line.seats.contains("worker")).expect("a line");
        assert_eq!(workers.harness, "claude-code");
        assert!(workers.sentence.contains("your own claude-code login"), "{}", workers.sentence);
        for line in &verdict.cost {
            for gone in ["fleetor's own provider", "metered"] {
                assert!(!line.sentence.contains(gone), "{}", line.sentence);
            }
        }

        // **No plan tier, anywhere** (C14 as narrowed by C58). The shape comes from
        // `AccountShape::display`, so a tier could only appear if a vendor reported
        // one — and this cost statement invents none.
        for line in &verdict.cost {
            for tier in ["Pro", "Max", "Plus", "Team", "Enterprise"] {
                assert!(!line.sentence.contains(tier), "no tier is promised: {}", line.sentence);
            }
        }
    }

    /// Each credential shape bills differently, so each gets its own words — a
    /// single "it will spend your account" would be the flattening story 12 refuses.
    #[test]
    fn each_account_shape_names_what_it_bills() {
        let plan = orchestrator_cost(
            "codex",
            Some(&logged_in("codex", AccountShape::SubscriptionPlan { plan: None })),
        );
        assert!(plan.contains("your own subscription quota"), "{plan}");

        let key = orchestrator_cost("codex", Some(&logged_in("codex", AccountShape::ApiKey)));
        assert!(key.contains("the key that login stores"), "{key}");

        let mine = orchestrator_cost(
            "codex",
            Some(&logged_in(
                "codex",
                AccountShape::CustomProvider { name: "mine".into(), env_var: None },
            )),
        );
        assert!(mine.contains("whatever mine bills"), "{mine}");

        // A harness this build does not have claims to read a shape it never read.
        let unknown = orchestrator_cost("nobody", None);
        assert!(unknown.contains("credential unread"), "{unknown}");
        assert!(
            unknown.contains("runs your own login"),
            "the seat is still the operator's: {unknown}"
        );
    }

    /// The four workers on one harness are one sentence; a mixed fleet is as many as
    /// it really has, and neither speaks for a seat it is not about.
    #[test]
    fn the_worker_cost_lines_group_by_harness_and_never_overreach() {
        let readings = vec![
            logged_in("claude-code", AccountShape::ApiKey),
            logged_in("codex", AccountShape::ApiKey),
        ];
        let same = StartVerdict::for_seats(
            &seats_on("claude-code", "claude-code"),
            &readings,
            Vec::new(),
            &logins(),
        );
        assert_eq!(
            same.cost.len(),
            2,
            "one orchestrator line and one worker line: {:?}",
            same.cost
        );
        assert!(same.cost[1].seats.contains("all 4 worker seats"), "{:?}", same.cost[1]);

        let mut mixed = seats_on("claude-code", "claude-code");
        mixed.workers[1].as_mut().unwrap().harness = "codex".to_string();
        let split = StartVerdict::for_seats(&mixed, &readings, Vec::new(), &logins());
        assert_eq!(split.cost.len(), 3, "a mixed fleet says so: {:?}", split.cost);
        assert_eq!(split.cost[1].seats, "worker seats 1, 3 and 4");
        assert_eq!(split.cost[2].seats, "worker seat 2");
    }

    /// **Story 14.** A model the vendor's own catalog no longer lists never reaches
    /// a `--model` flag: the seat falls back to its own default and the substitution
    /// is reported rather than done quietly.
    #[test]
    fn a_model_the_catalog_no_longer_lists_falls_back_instead_of_spawning() {
        let listed =
            |slug: &str| ModelChoice { slug: slug.to_string(), display_name: slug.to_uppercase() };
        let catalog = vec![HarnessReadiness {
            models: vec![listed("gpt-6-astra"), listed("gpt-6-sol")],
            ..logged_in("codex", AccountShape::ApiKey)
        }];

        let mut retired = seats_on("codex", "claude-code");
        retired.orch.model = Some("gpt-5.1-gone".to_string());
        let (settled, fallbacks) = settle_models(retired, &catalog);
        assert_eq!(settled.orch.model, None, "the retired id must not reach a --model flag");
        assert_eq!(fallbacks.len(), 1);
        assert_eq!(fallbacks[0].asked, "gpt-5.1-gone");
        assert_eq!(fallbacks[0].fell_back_to, DEFAULT_YOUR_LOGIN);
        assert_eq!(fallbacks[0].seat, "orchestrator");
        // And the seat that places carries the fallback, not the retired name — this
        // is the "does not spawn" half, read where `spawn_pane` reads it.
        assert!(
            matches!(settled.spec_for(PaneId::Orch), Some(PaneSpec::Orch { model: None, .. })),
            "the spec placed for this seat names no model at all",
        );

        let mut current = seats_on("codex", "claude-code");
        current.orch.model = Some("gpt-6-sol".to_string());
        let (kept, none) = settle_models(current, &catalog);
        assert_eq!(kept.orch.model.as_deref(), Some("gpt-6-sol"), "a listed model stands");
        assert!(none.is_empty());
    }

    fn worker_on(harness: &str, model: &str) -> FleetSeats {
        let mut seats = seats_on("claude-code", harness);
        for worker in seats.workers.iter_mut().flatten() {
            worker.model = None;
        }
        seats.workers[1].as_mut().unwrap().model = Some(model.to_string());
        seats
    }

    /// **D-126.** A pre-D-118 run recorded a worker on `deepseek-v4-flash`, which the
    /// Anthropic API does not serve.
    #[test]
    fn a_claude_code_worker_on_a_slug_it_does_not_recognise_falls_back() {
        let readings = [logged_in("claude-code", AccountShape::ApiKey)];
        let (settled, fallbacks) =
            settle_models(worker_on("claude-code", "deepseek-v4-flash"), &readings);
        assert_eq!(settled.workers[1].as_ref().unwrap().model, None);
        assert_eq!(fallbacks.len(), 1, "{fallbacks:?}");
        assert_eq!(fallbacks[0].seat, "worker 2");
        assert_eq!(fallbacks[0].asked, "deepseek-v4-flash");
    }

    #[test]
    fn a_claude_code_worker_on_a_recognised_slug_stands() {
        let readings = [logged_in("claude-code", AccountShape::ApiKey)];
        for slug in ["claude-opus-5-5", "opus", "sonnet[1m]"] {
            let (settled, fallbacks) = settle_models(worker_on("claude-code", slug), &readings);
            assert_eq!(settled.workers[1].as_ref().unwrap().model.as_deref(), Some(slug));
            assert!(fallbacks.is_empty(), "{slug}: {fallbacks:?}");
        }
    }

    #[test]
    fn a_codex_worker_off_a_non_empty_list_falls_back() {
        let readings = [HarnessReadiness {
            models: vec![ModelChoice { slug: "gpt-6-sol".into(), display_name: "Sol".into() }],
            ..logged_in("codex", AccountShape::ApiKey)
        }];
        let (settled, fallbacks) = settle_models(worker_on("codex", "gpt-5.1-gone"), &readings);
        assert_eq!(settled.workers[1].as_ref().unwrap().model, None);
        assert_eq!(fallbacks.len(), 1, "{fallbacks:?}");
        assert_eq!(fallbacks[0].seat, "worker 2");

        let (kept, none) = settle_models(worker_on("codex", "gpt-6-sol"), &readings);
        assert_eq!(kept.workers[1].as_ref().unwrap().model.as_deref(), Some("gpt-6-sol"));
        assert!(none.is_empty());
    }

    #[test]
    fn a_codex_worker_keeps_a_hand_typed_name_when_codex_lists_nothing() {
        let readings = [logged_in("codex", AccountShape::ApiKey)];
        let (kept, none) = settle_models(worker_on("codex", "typed-by-hand"), &readings);
        assert_eq!(kept.workers[1].as_ref().unwrap().model.as_deref(), Some("typed-by-hand"));
        assert!(none.is_empty());
    }

    // --- the posture tripwire (WP-25 #37; C8) ---------------------------------

    /// The posture a harness's own spec says the vendor must be seen to resolve.
    ///
    /// **Built from the spec rather than typed**, so this helper cannot drift from
    /// the thing it is describing: if `verified_as` gains a row, the `_` arm panics
    /// here rather than the test quietly asserting about two rows out of four.
    fn as_the_spec_expects(name: &str) -> harness::ResolvedPosture {
        let spec = spec_of(name);
        let mut posture = harness::ResolvedPosture {
            schema: spec.posture.verified_against_schema.map(str::to_string),
            ..Default::default()
        };
        for expectation in spec.posture.verified_as {
            let word = Some(expectation.resolved.to_string());
            match expectation.row {
                "filesystem" => posture.filesystem = word,
                "network" => posture.network = word,
                "approval" => posture.approval = word,
                other => panic!("#37's tripwire grew a `{other}` row this helper cannot set"),
            }
        }
        posture
    }

    /// A codex reading whose vendor resolved exactly what fleetor writes.
    fn resolving_what_fleetor_writes() -> HarnessReadiness {
        HarnessReadiness {
            posture: as_the_spec_expects("codex"),
            ..logged_in("codex", AccountShape::SubscriptionPlan { plan: None })
        }
    }

    /// **#37, and the property #35 could not see.** A vendor that resolved a
    /// containment other than the one fleetor wrote stops the fleet *at the gate*,
    /// naming the key — rather than spawning five panes that come up looking healthy
    /// and cannot reach the socket.
    ///
    /// **This is the test the ticket exists for.** A source tripwire proves the code
    /// says the right thing, not that it runs: #35's fifteen checks all passed on a
    /// screen that could never load. So every assertion below runs the real
    /// `StartVerdict::for_seats` against a machine a value *describes*, and the first
    /// thing it establishes is the negative control — that a machine whose vendor
    /// agrees starts. A tripwire that fires on everything is worse than none, because
    /// it reads as coverage right up until somebody deletes the rule it was guarding.
    #[test]
    fn a_containment_the_vendor_did_not_resolve_refuses_the_start() {
        let seats = seats_on("codex", "codex");

        // The negative control, first and deliberately: agreement starts a fleet.
        let agrees = vec![resolving_what_fleetor_writes()];
        assert_eq!(
            StartVerdict::for_seats(&seats, &agrees, Vec::new(), &logins()).why_it_will_not_start(),
            None,
            "a vendor that resolved what fleetor wrote must not be refused",
        );

        // **One flip per key, and each must name its own.** The words below are the
        // spec's own, negated — never respelled — so this stays a test of the
        // comparison rather than of a string typed twice.
        for expectation in spec_of("codex").posture.verified_as {
            let mut broken = resolving_what_fleetor_writes();
            let elsewhere = Some(format!("not-{}", expectation.resolved));
            match expectation.row {
                "filesystem" => broken.posture.filesystem = elsewhere,
                "network" => broken.posture.network = elsewhere,
                "approval" => broken.posture.approval = elsewhere,
                other => panic!("#37's tripwire grew a `{other}` row this test cannot flip"),
            }

            let refused = StartVerdict::for_seats(&seats, &[broken], Vec::new(), &logins());
            let why = refused
                .why_it_will_not_start()
                .unwrap_or_else(|| panic!("`{}` disagreeing must stop the fleet", expectation.row));
            assert!(
                why.contains(expectation.written_key),
                "the refusal has to name which key disagreed (criterion 4), not merely \
                 that one did: {why}",
            );
            assert!(
                why.contains(expectation.resolved)
                    && why.contains(&format!("not-{}", expectation.resolved)),
                "and it has to say both what was expected and what the vendor said: {why}",
            );
            assert_eq!(
                refused.refusals.len(),
                1 + seats.workers.len(),
                "every seat on the harness is named, exactly once — three broken keys \
                 must not become fifteen sentences nobody reads to the end of",
            );
        }

        // **A row the vendor stopped reporting is the loudest case**, because that is
        // what a retired key looks like: measured on `0.153.4`, an unknown `-c` key
        // leaves `doctor` emitting an ordinary report with the override silently
        // dropped. Nothing else in the reading changes.
        let mut retired = resolving_what_fleetor_writes();
        retired.posture.network = None;
        let why = StartVerdict::for_seats(&seats, &[retired], Vec::new(), &logins())
            .why_it_will_not_start()
            .expect("a row the vendor no longer reports must stop the fleet");
        assert!(
            why.contains("sandbox_workspace_write.network_access") && why.contains("no such row"),
            "a retired key is named and said to be missing rather than wrong: {why}",
        );

        // **Criterion 3.** A report shape this arc has not measured stops the fleet
        // too — and produces *one* sentence naming `schemaVersion`, not three about
        // keys whose readings came out of a document this build cannot read.
        let mut moved = resolving_what_fleetor_writes();
        moved.posture.schema = Some("2".to_string());
        let refused = StartVerdict::for_seats(&seats, &[moved], Vec::new(), &logins());
        let why = refused.why_it_will_not_start().expect("a schema this arc does not understand");
        assert!(why.contains("schemaVersion"), "the schema refusal names the stamp: {why}");
        for expectation in spec_of("codex").posture.verified_as {
            assert!(
                !why.contains(expectation.written_key),
                "a schema change must not also report three key disagreements — the one \
                 fact that explains all of them would be buried: {why}",
            );
        }

        // **The three states that must *not* be refused** (C14). `Unreadable` is a
        // working installation this build could not parse and `NotInstalled` has no
        // posture at all; refusing either here would stop a fleet on the strength of
        // something that is not evidence, which is the failure C14's narrowness
        // exists to avoid. `NoCredential` is already refused by `refusal_for`, and a
        // second sentence about a fleet that is stopped tells nobody anything.
        for quiet in [
            LoginState::Unreadable { why: "an unknown report format".into() },
            LoginState::NotInstalled,
        ] {
            let reading = reading("codex", quiet);
            assert!(
                posture_refusal(Some(&reading)).is_none(),
                "the tripwire may only speak about a machine that answered: {:?}",
                reading.login,
            );
        }

        // And a harness with nothing to read back says nothing, which is not a pass.
        assert!(
            posture_refusal(Some(&logged_in("claude-code", AccountShape::ApiKey))).is_none(),
            "a harness that publishes no resolved posture has nothing to disagree about",
        );
    }
}
