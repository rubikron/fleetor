//! Which harness and model a worker runs, as orch names it (D-507): `codex/gpt-5`.

use crate::pane::PaneId;
use serde::{Deserialize, Serialize};

/// `harness/model`, or `harness` alone for its default model. A model may hold `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SeatPick {
    pub harness: String,
    pub model: Option<String>,
}

impl std::str::FromStr for SeatPick {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let (harness, model) = s.split_once('/').map_or((s, None), |(h, m)| (h, Some(m)));
        if harness.is_empty() || model == Some("") || s.contains(char::is_whitespace) {
            return Err(format!("`{s}` is not a harness and model, like `codex/gpt-5`"));
        }
        Ok(Self { harness: harness.into(), model: model.map(Into::into) })
    }
}

impl TryFrom<String> for SeatPick {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl From<SeatPick> for String {
    fn from(pick: SeatPick) -> Self {
        pick.to_string()
    }
}

impl std::fmt::Display for SeatPick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.harness)?;
        self.model.iter().try_for_each(|m| write!(f, "/{m}"))
    }
}

/// One worker in the order: what it runs, and why orch picked it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlannedSeat {
    pub run: SeatPick,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// A model's worker tasks on the Scoreboard: `accepted` of `tasks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub accepted: u32,
    pub tasks: u32,
}

/// A harness this machine is logged in to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessOption {
    pub harness: String,
    /// What it accepts; empty when it lists none, and then any name is taken.
    pub models: Vec<String>,
    #[serde(default)]
    pub at_limit: bool,
    #[serde(default)]
    pub record: Vec<ModelRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningSeat {
    pub pane: PaneId,
    pub run: SeatPick,
    /// `None` when its harness reports no limit either way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_limit: Option<bool>,
}

/// `fleet seat options`: what a worker can run, and what the workers here run now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatOptions {
    pub harnesses: Vec<HarnessOption>,
    pub workers: Vec<RunningSeat>,
}

const LIST: &str = "`fleet seat options` lists what this machine can run";

impl SeatOptions {
    fn find(&self, pick: &SeatPick) -> Result<&HarnessOption, String> {
        let option =
            self.harnesses.iter().find(|h| h.harness == pick.harness).ok_or_else(|| {
                format!("{} is not a harness logged in here; {LIST}", pick.harness)
            })?;
        match &pick.model {
            Some(m) if !option.models.is_empty() && !option.models.contains(m) => {
                Err(format!("{} has no model `{m}`; {LIST}", pick.harness))
            }
            _ => Ok(option),
        }
    }

    /// Can a new worker start on `pick` now?
    pub fn can_start(&self, pick: &SeatPick) -> Result<(), String> {
        if self.find(pick)?.at_limit {
            return Err(format!("{} is at its usage limit; pick another harness", pick.harness));
        }
        Ok(())
    }

    /// Can `pane` go on as `to` (D-508)? Only a worker at its limit moves. One whose
    /// harness reports no limits is taken at orch's word.
    pub fn can_move(&self, pane: PaneId, to: &SeatPick) -> Result<(), String> {
        let now = self
            .workers
            .iter()
            .find(|w| w.pane == pane)
            .ok_or_else(|| format!("{pane} is not a seat in this fleet"))?;
        if now.at_limit == Some(false) {
            return Err(format!(
                "{pane} is not at its usage limit, and only a worker at its limit moves"
            ));
        }
        if now.run == *to {
            return Err(format!("{pane} already runs {to}"));
        }
        self.can_start(to)
    }

    /// The workers an order starts: those listed past the ones already running, which
    /// must be listed as they are. `starting` also refuses a harness at its limit.
    pub fn to_start<'a>(
        &self,
        planned: &'a [PlannedSeat],
        starting: bool,
    ) -> Result<&'a [PlannedSeat], String> {
        for (seat, now) in planned.iter().zip(&self.workers) {
            if seat.run != now.run {
                return Err(format!(
                    "{} already runs {}; list it as it is, in the same place",
                    now.pane, now.run
                ));
            }
        }
        let new = planned.get(self.workers.len()..).unwrap_or_default();
        for seat in new {
            if starting {
                self.can_start(&seat.run)?;
            } else {
                self.find(&seat.run)?;
            }
        }
        Ok(new)
    }

    /// What `fleet seat options` prints.
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for h in &self.harnesses {
            let limit = if h.at_limit { "  at its usage limit" } else { "" };
            out.push(format!("{}{limit}", h.harness));
            let record = |model: Option<&String>| {
                h.record
                    .iter()
                    .find(|r| r.model.as_ref() == model)
                    .map(|r| format!("  {} of {} tasks accepted", r.accepted, r.tasks))
                    .unwrap_or_default()
            };
            out.push(format!("  {}  (its default model){}", h.harness, record(None)));
            for m in &h.models {
                out.push(format!("  {}/{m}{}", h.harness, record(Some(m))));
            }
        }
        if out.is_empty() {
            out.push("no harness is logged in here".into());
        }
        if !self.workers.is_empty() {
            out.push("running now".into());
            out.extend(self.workers.iter().map(|w| {
                let limit = if w.at_limit == Some(true) { "  at its usage limit" } else { "" };
                format!("  {}  {}{limit}", w.pane, w.run)
            }));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(s: &str) -> SeatPick {
        s.parse().unwrap()
    }

    fn planned(s: &str) -> PlannedSeat {
        PlannedSeat { run: pick(s), why: None }
    }

    fn options() -> SeatOptions {
        let harness = |name: &str, models: &[&str], at_limit| HarnessOption {
            harness: name.into(),
            models: models.iter().map(|m| m.to_string()).collect(),
            at_limit,
            record: vec![],
        };
        SeatOptions {
            harnesses: vec![
                harness("claude-code", &["opus", "sonnet"], false),
                harness("codex", &["gpt-5"], true),
                harness("opencode", &[], false),
            ],
            workers: vec![RunningSeat {
                pane: PaneId::Worker(1),
                run: pick("claude-code/opus"),
                at_limit: None,
            }],
        }
    }

    #[test]
    fn a_pick_is_a_harness_and_the_rest_is_its_model() {
        let seat = pick(" opencode/zen/kimi:free ");
        assert_eq!((&*seat.harness, seat.model.as_deref()), ("opencode", Some("zen/kimi:free")));
        assert_eq!(seat.to_string(), "opencode/zen/kimi:free");
        assert_eq!(pick("codex").model, None);
        for bad in ["", "/gpt-5", "codex/", "codex, gpt-5"] {
            assert!(bad.parse::<SeatPick>().is_err(), "{bad}");
        }
    }

    #[test]
    fn a_worker_starts_only_on_what_the_machine_offers() {
        let options = options();
        assert!(options.can_start(&pick("claude-code/sonnet")).is_ok());
        assert!(options.can_start(&pick("claude-code")).is_ok(), "its default model");
        assert!(options.can_start(&pick("opencode/anything")).is_ok(), "it lists no models");
        for (seat, why) in [
            ("cursor/x", "not a harness logged in"),
            ("claude-code/gpt-5", "no model `gpt-5`"),
            ("codex/gpt-5", "usage limit"),
        ] {
            assert!(options.can_start(&pick(seat)).unwrap_err().contains(why), "{seat}");
        }
    }

    #[test]
    fn only_a_worker_at_its_limit_moves_and_only_to_something_that_can_run() {
        let mut options = options();
        let one = PaneId::Worker(1);
        let to = pick("opencode/kimi");
        assert!(options.can_move(one, &to).is_ok(), "no reading: orch's word stands");
        options.workers[0].at_limit = Some(false);
        assert!(options.can_move(one, &to).unwrap_err().contains("not at its usage limit"));
        options.workers[0].at_limit = Some(true);
        assert!(options.can_move(one, &to).is_ok());
        assert!(options.lines().join("\n").contains("claude-code/opus  at its usage limit"));
        for (pane, to, why) in [
            (one, "claude-code/opus", "already runs"),
            (one, "codex/gpt-5", "usage limit"),
            (one, "claude-code/gpt-5", "no model"),
            (PaneId::Worker(9), "opencode/kimi", "not a seat"),
        ] {
            assert!(options.can_move(pane, &pick(to)).unwrap_err().contains(why), "{to}");
        }
    }

    #[test]
    fn an_order_starts_only_the_workers_past_the_running_ones() {
        let options = options();
        let order = [planned("claude-code/opus"), planned("opencode/kimi")];
        assert_eq!(options.to_start(&order, true).unwrap(), &order[1..]);
        assert!(options.to_start(&order[..1], true).unwrap().is_empty());
        assert!(options.to_start(&[], true).unwrap().is_empty());
        let changed = options.to_start(&[planned("claude-code/sonnet")], true).unwrap_err();
        assert!(changed.contains("worker-1 already runs claude-code/opus"), "{changed}");
        let limited = [planned("claude-code/opus"), planned("codex/gpt-5")];
        assert!(options.to_start(&limited, false).is_ok(), "typing is not starting");
        assert!(options.to_start(&limited, true).is_err());
    }
}
