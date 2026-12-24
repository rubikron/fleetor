//! `fleetor-shell --launch <spec.json>` (D-221): a fresh fleet from a file, through
//! the Start button's own path. The spec is applied before the window opens; the UI
//! takes the pending flag once its listeners are attached and calls the same
//! `launch({kind: "fresh"})` the button does.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Map, Value};

use crate::fleet::{self, FleetSeats, GateHold, SeatChoice};

/// A parsed spec, not yet applied.
#[derive(Debug, PartialEq)]
pub struct LaunchSpec {
    pub target: String,
    pub seats: FleetSeats,
    /// The run's limits (D-363); the first screen's defaults when absent.
    pub limits: Option<crate::limits::Limits>,
}

/// What the UI launches at boot: a fresh fleet, or a reopen of an archived run
/// (`{"reopen": "<run id>"}`, WP-46). Set once by a spec, taken once by the UI.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Pending {
    Fresh,
    Reopen { id: String },
}

#[derive(Default)]
pub struct PendingLaunch(Mutex<Option<Pending>>);

/// `Ok(None)` when no `--launch` was given.
pub fn path_from_args(args: impl IntoIterator<Item = String>) -> Result<Option<PathBuf>, String> {
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if let Some(path) = arg.strip_prefix("--launch=") {
            return Ok(Some(PathBuf::from(path)));
        }
        if arg == "--launch" {
            return args
                .next()
                .map(|p| Some(PathBuf::from(p)))
                .ok_or_else(|| "--launch needs a path to a spec file".to_string());
        }
    }
    Ok(None)
}

/// Read, parse, validate and apply the spec at `path`. `Err` is the reason the app
/// must not start; nothing has been launched.
pub fn apply_file(path: &Path, gate: &GateHold) -> Result<Pending, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    if let Some(id) = reopen_id(&text)? {
        return Ok(Pending::Reopen { id });
    }
    let spec = parse(&text)?;
    fleet::set_seats(gate, spec.seats)?;
    if let Some(limits) = spec.limits {
        fleet::set_gate_limits(gate, limits)?;
    }
    gate.mark_from_spec();
    fleet::set_target(gate, &spec.target).map_err(|e| format!("`target`: {e}"))?;
    Ok(Pending::Fresh)
}

/// `{"reopen": "<run id>"}`: the run reopens on what it recorded, so the spec
/// names nothing else. `None` for a fresh-fleet spec.
fn reopen_id(text: &str) -> Result<Option<String>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let Some(top) = value.as_object().filter(|o| o.contains_key("reopen")) else {
        return Ok(None);
    };
    only_keys(top, &["reopen"], "a reopen spec")?;
    match &top["reopen"] {
        Value::String(id) if !id.trim().is_empty() => Ok(Some(id.clone())),
        _ => Err("`reopen` must be a run id".into()),
    }
}

pub fn parse(text: &str) -> Result<LaunchSpec, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let top = value.as_object().ok_or("the spec must be a JSON object")?;
    only_keys(top, &["target", "orch", "workers", "limits"], "the spec")?;

    let target = match field(top, "target", "the spec")? {
        Value::String(s) if !s.trim().is_empty() => s.clone(),
        _ => return Err("`target` must be a non-empty path".into()),
    };
    let orch = match field(top, "orch", "the spec")? {
        Value::String(s) if s == "off" => return Err("`orch` cannot be off".into()),
        other => seat(other, "`orch`")?,
    };
    let workers = field(top, "workers", "the spec")?
        .as_array()
        .ok_or("`workers` must be an array")?
        .iter()
        .enumerate()
        .map(|(at, entry)| match entry {
            Value::String(s) if s == "off" => Ok(None),
            other => seat(other, &format!("`workers[{at}]`")).map(Some),
        })
        .collect::<Result<Vec<_>, String>>()?;
    let limits = match top.get("limits") {
        None => None,
        Some(value) => Some(
            serde_json::from_value::<crate::limits::Limits>(value.clone())
                .map_err(|e| format!("`limits`: {e}"))?,
        ),
    };
    Ok(LaunchSpec { target, seats: FleetSeats { orch, workers }, limits })
}

fn seat(value: &Value, what: &str) -> Result<SeatChoice, String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("{what} must be {{\"harness\", \"model\"}} or \"off\""))?;
    only_keys(object, &["harness", "model"], what)?;
    let harness = field(object, "harness", what)?
        .as_str()
        .ok_or_else(|| format!("{what}.harness must be a string"))?
        .to_string();
    let model = match field(object, "model", what)? {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        _ => return Err(format!("{what}.model must be a string or null")),
    };
    Ok(SeatChoice { harness, model })
}

fn field<'a>(object: &'a Map<String, Value>, key: &str, what: &str) -> Result<&'a Value, String> {
    object.get(key).ok_or_else(|| format!("{what} is missing `{key}`"))
}

fn only_keys(object: &Map<String, Value>, allowed: &[&str], what: &str) -> Result<(), String> {
    match object.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(extra) => Err(format!("{what} has an unknown field `{extra}`")),
        None => Ok(()),
    }
}

impl PendingLaunch {
    pub fn set(&self, pending: Pending) {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = Some(pending);
    }

    fn take(&self) -> Option<Pending> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).take()
    }
}

/// The spec's launch, once: the UI then calls the launch a click would.
#[tauri::command]
pub fn fleet_take_pending_launch(pending: tauri::State<'_, PendingLaunch>) -> Option<Pending> {
    pending.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{
        "target": "/tmp",
        "orch": { "harness": "claude-code", "model": null },
        "workers": [
            { "harness": "claude-code", "model": "claude-sonnet-5-5" },
            { "harness": "codex", "model": null },
            { "harness": "claude-code", "model": null },
            "off"
        ]
    }"#;

    fn validated(text: &str) -> Result<LaunchSpec, String> {
        let spec = parse(text)?;
        fleet::set_seats(&GateHold::default(), spec.seats.clone())?;
        Ok(spec)
    }

    #[test]
    fn a_spec_parses_with_an_off_seat() {
        let spec = validated(GOOD).unwrap();
        assert_eq!(spec.target, "/tmp");
        assert_eq!(spec.seats.orch, SeatChoice { harness: "claude-code".into(), model: None });
        assert_eq!(
            spec.seats.workers[0].as_ref().unwrap().model.as_deref(),
            Some("claude-sonnet-5-5")
        );
        assert_eq!(spec.seats.workers[3], None);
    }

    #[test]
    fn a_spec_may_set_the_runs_limits() {
        assert_eq!(validated(GOOD).unwrap().limits, None);
        let text = GOOD.replace(
            "\"target\":",
            "\"limits\": { \"spend_usd\": null, \"time_min\": 0, \"attempts\": 3 },\n        \"target\":",
        );
        let limits = validated(&text).unwrap().limits.expect("limits");
        assert_eq!((limits.spend_usd, limits.time_min, limits.attempts), (None, Some(0), Some(3)));
    }

    #[test]
    fn a_malformed_spec_names_what_is_wrong() {
        let cases = [
            (GOOD.replace("\"codex\"", "\"vim\""), "`vim` is not a harness"),
            (GOOD.replace("\"off\"", &["\"off\""; 6].join(",")), "1 to 8 worker seats, not 9"),
            (GOOD.replace("\"target\": \"/tmp\",", ""), "missing `target`"),
            (
                GOOD.replace(
                    "{ \"harness\": \"claude-code\", \"model\": null },\n        \"workers\"",
                    "\"off\",\n        \"workers\"",
                ),
                "`orch` cannot be off",
            ),
            (
                GOOD.replace("\"model\": \"claude-sonnet-5-5\"", "\"modl\": 1"),
                "unknown field `modl`",
            ),
            (
                GOOD.replace(", \"model\": \"claude-sonnet-5-5\"", ""),
                "`workers[0]` is missing `model`",
            ),
            (GOOD.replace("\"codex\"", "\"cursor\""), "cursor is no longer supported (D-238)"),
            ("[]".into(), "JSON object"),
            (
                GOOD.replace(
                    "\"target\":",
                    "\"limits\": { \"spend_usd\": \"a lot\" },\n        \"target\":",
                ),
                "`limits`",
            ),
            ("{".into(), "not valid JSON"),
        ];
        for (text, expected) in cases {
            let why = validated(&text).expect_err(expected);
            assert!(why.contains(expected), "{expected:?} not in {why:?}");
        }
    }

    #[test]
    fn the_flag_is_taken_once() {
        let pending = PendingLaunch::default();
        assert_eq!(pending.take(), None);
        pending.set(Pending::Fresh);
        assert_eq!(pending.take(), Some(Pending::Fresh));
        assert_eq!(pending.take(), None);
    }

    /// WP-46: a spec can reopen an archived run, and names nothing else.
    #[test]
    fn a_reopen_spec_names_only_the_run() {
        assert_eq!(
            reopen_id(r#"{"reopen": "2026-12-24T04-36-51Z"}"#),
            Ok(Some("2026-12-24T04-36-51Z".into()))
        );
        assert_eq!(reopen_id(GOOD), Ok(None));
        assert!(reopen_id(r#"{"reopen": "x", "target": "/tmp"}"#).is_err());
        assert!(reopen_id(r#"{"reopen": ""}"#).is_err());
        let json = serde_json::to_string(&Pending::Reopen { id: "r".into() }).unwrap();
        assert_eq!(json, r#"{"kind":"reopen","id":"r"}"#, "the UI's LaunchSource shape");
    }

    #[test]
    fn the_launch_flag_is_read_from_argv() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(path_from_args(args(&["bin"])), Ok(None));
        assert_eq!(path_from_args(args(&["bin", "--launch", "s.json"])), Ok(Some("s.json".into())));
        assert_eq!(path_from_args(args(&["bin", "--launch=s.json"])), Ok(Some("s.json".into())));
        assert!(path_from_args(args(&["bin", "--launch"])).is_err());
    }
}
