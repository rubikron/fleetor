//! The order (WP-42): a one-page plan per run, folded from the event log.
//! Syntax: a TOML header between `+++` lines, then prose under fixed headings.
//! Contract: `docs/notes/order-schema.md`.

use crate::event::FleetEvent;
use crate::pane::PaneId;
use crate::seats::PlannedSeat;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OrderBody {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub situation: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<Assumption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approach: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ApproachOption>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<Block>,
    /// The first workers, in slot order (D-507). Approve starts those not yet running.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub workers: Vec<PlannedSeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub predicted: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Limits>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub triggers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_end_state: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assumption {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproachOption {
    pub text: String,
    #[serde(default)]
    pub chosen: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kill: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spend_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_min: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempts: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntentFields {
    pub purpose: Option<String>,
    pub end_state: Option<String>,
}

/// `intent` is what the file claims, for the hub to refuse a change.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedDraft {
    pub body: OrderBody,
    pub intent: Option<IntentFields>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    #[default]
    None,
    Drafting,
    Approved,
    Shelved,
}

impl OrderStatus {
    fn as_str(self) -> &'static str {
        match self {
            OrderStatus::None => "none",
            OrderStatus::Drafting => "drafting",
            OrderStatus::Approved => "approved",
            OrderStatus::Shelved => "shelved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub draft: u64,
    pub at: i64,
}

pub use crate::standing_orders::StandingOrder;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AmendmentStatus {
    Pending,
    Accepted,
    Rejected,
    Withdrawn,
}

impl AmendmentStatus {
    fn as_str(self) -> &'static str {
        match self {
            AmendmentStatus::Pending => "pending",
            AmendmentStatus::Accepted => "accepted",
            AmendmentStatus::Rejected => "rejected",
            AmendmentStatus::Withdrawn => "withdrawn",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Amendment {
    pub n: u64,
    pub from: String,
    pub seats: Vec<String>,
    pub note: String,
    pub status: AmendmentStatus,
    pub at: i64,
    /// The whole proposed body; `None` leaves the body as it is.
    pub body: Option<OrderBody>,
    pub intent: Option<IntentFields>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OrderView {
    pub status: OrderStatus,
    pub draft: Option<u64>,
    pub drafted_at: Option<i64>,
    pub approved: Option<Approval>,
    pub intent: IntentFields,
    pub body: OrderBody,
    /// Not filled by [`fold`]; the caller sets it.
    pub standing_orders: Vec<StandingOrder>,
    pub amendments: Vec<Amendment>,
    /// The log's number for the newest order event. The hub sets it.
    #[serde(default)]
    pub revision: i64,
    /// The order as the operator's page (D-503). The hub sets it, for the operator only.
    #[serde(default)]
    pub page: String,
}

/// Is this one of the events [`fold`] reads?
pub fn is_order_event(event: &FleetEvent) -> bool {
    matches!(
        event,
        FleetEvent::OrderDrafted { .. }
            | FleetEvent::OrderIntent { .. }
            | FleetEvent::OrderApproved { .. }
            | FleetEvent::OrderShelved { .. }
            | FleetEvent::OrderAmended { .. }
            | FleetEvent::OrderAmendmentDecided { .. }
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    check: Option<String>,
    #[serde(default)]
    triggers: Vec<String>,
    intent: Option<IntentFields>,
    suggest: Option<Suggest>,
    #[serde(default)]
    assumptions: Vec<Assumption>,
    #[serde(default)]
    options: Vec<ApproachOption>,
    #[serde(default)]
    blocks: Vec<Block>,
    #[serde(default)]
    workers: Vec<PlannedSeat>,
    limits: Option<Limits>,
    // `fleet order show` prints these, so a round-tripped draft may carry them.
    #[serde(default, rename = "standing_orders")]
    _standing_orders: IgnoredAny,
    #[serde(default, rename = "amendments")]
    _amendments: IgnoredAny,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suggest {
    end_state: Option<String>,
}

const NO_HEADER: &str = "the draft must start with a `+++` TOML header, for example:\n\
+++\ncheck = \"cargo test\"\n+++";

const NO_CHECK: &str =
    "check is required: add check = \"<command or how to verify>\" to the header";

const HEADINGS: [&str; 3] = ["Situation", "Approach", "Predicted result"];

fn clean(s: Option<String>) -> Option<String> {
    let s = s?;
    let trimmed = s.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// The page keeps a worker's reason on one line.
pub(crate) fn one_line(s: &str) -> Option<String> {
    clean(Some(s.split_whitespace().collect::<Vec<_>>().join(" ")))
}

fn required(s: String) -> Option<String> {
    clean(Some(s))
}

pub fn parse_draft(text: &str) -> Result<ParsedDraft, String> {
    let lines: Vec<&str> = text.lines().collect();
    let open = lines.iter().position(|l| !l.trim().is_empty()).ok_or(NO_HEADER)?;
    if lines[open].trim_end() != "+++" {
        return Err(NO_HEADER.to_string());
    }
    let close =
        lines[open + 1..].iter().position(|l| l.trim_end() == "+++").map(|i| open + 1 + i).ok_or(
            "the `+++` header is never closed: add a `+++` line after the last header key",
        )?;

    // Padded so that TOML's line numbers are the file's.
    let toml = "\n".repeat(open + 1) + &lines[open + 1..close].join("\n");
    let header: Header = toml::from_str(&toml).map_err(header_error)?;

    let check = clean(header.check).ok_or(NO_CHECK)?;
    let [situation, approach, predicted] = sections(&lines[close + 1..])?;

    let limits = header.limits.filter(|l| *l != Limits::default());
    if limits.as_ref().and_then(|l| l.spend_usd).is_some_and(|v| !v.is_finite()) {
        return Err("limits.spend_usd must be a finite number".to_string());
    }

    let body = OrderBody {
        check: Some(check),
        situation,
        assumptions: header
            .assumptions
            .into_iter()
            .filter_map(|a| Some(Assumption { text: required(a.text)?, check: clean(a.check) }))
            .collect(),
        approach,
        options: header
            .options
            .into_iter()
            .filter_map(|o| Some(ApproachOption { text: required(o.text)?, chosen: o.chosen }))
            .collect(),
        blocks: header
            .blocks
            .into_iter()
            .filter_map(|b| {
                Some(Block {
                    outcome: required(b.outcome)?,
                    check: clean(b.check),
                    kill: clean(b.kill),
                })
            })
            .collect(),
        workers: header
            .workers
            .into_iter()
            .map(|w| PlannedSeat { why: w.why.and_then(|w| one_line(&w)), ..w })
            .collect(),
        predicted,
        limits,
        triggers: header.triggers.into_iter().filter_map(required).collect(),
        suggested_end_state: header.suggest.and_then(|s| clean(s.end_state)),
    };
    let intent = header
        .intent
        .map(|i| IntentFields { purpose: clean(i.purpose), end_state: clean(i.end_state) });
    Ok(ParsedDraft { body, intent })
}

fn header_error(e: toml::de::Error) -> String {
    let mut out = format!("bad `+++` header: {e}");
    if e.message().starts_with("unknown field `check`")
        || e.message().starts_with("unknown field `triggers`")
    {
        out.push_str("hint: `check` and `triggers` go above the first [table]");
    }
    out
}

/// The prose under each of [`HEADINGS`], in that order.
fn sections(lines: &[&str]) -> Result<[Option<String>; 3], String> {
    let mut found: [Option<Vec<&str>>; 3] = Default::default();
    let mut current = None;
    for line in lines {
        if let Some(name) = line.strip_prefix("## ") {
            let name = name.trim();
            let i =
                HEADINGS.iter().position(|h| h.eq_ignore_ascii_case(name)).ok_or_else(|| {
                    format!(
                        "unknown heading `## {name}`: allowed are ## {}",
                        HEADINGS.join(", ## ")
                    )
                })?;
            if found[i].is_some() {
                return Err(format!("heading `## {}` appears twice", HEADINGS[i]));
            }
            found[i] = Some(Vec::new());
            current = Some(i);
        } else if let Some(section) = current.and_then(|i: usize| found[i].as_mut()) {
            section.push(line);
        } else if !line.trim().is_empty() {
            return Err(format!(
                "text before the first heading: put it under ## {}",
                HEADINGS.join(", ## ")
            ));
        }
    }
    Ok(found.map(|s| clean(s.map(|lines| lines.join("\n")))))
}

pub fn fold<'a>(events: impl IntoIterator<Item = &'a FleetEvent>) -> OrderView {
    let mut view = OrderView::default();
    for event in events {
        match event {
            FleetEvent::OrderDrafted { draft, at, body, .. } => {
                view.draft = Some(*draft);
                view.drafted_at = Some(*at);
                view.body = body.clone();
                if !matches!(view.status, OrderStatus::Approved | OrderStatus::Shelved) {
                    view.status = OrderStatus::Drafting;
                }
            }
            FleetEvent::OrderIntent { purpose, end_state, .. } => {
                // A blank value clears the field.
                if purpose.is_some() {
                    view.intent.purpose = clean(purpose.clone());
                }
                if end_state.is_some() {
                    view.intent.end_state = clean(end_state.clone());
                }
            }
            FleetEvent::OrderApproved { draft, at, .. } => {
                view.status = OrderStatus::Approved;
                view.approved = Some(Approval { draft: *draft, at: *at });
            }
            FleetEvent::OrderShelved { .. } => view.status = OrderStatus::Shelved,
            FleetEvent::OrderAmended { n, from, at, seats, note, body, intent } => {
                for a in view.amendments.iter_mut() {
                    if a.status == AmendmentStatus::Pending {
                        a.status = AmendmentStatus::Withdrawn;
                    }
                }
                let amendment = Amendment {
                    n: *n,
                    from: from.to_string(),
                    seats: seats.iter().map(ToString::to_string).collect(),
                    note: note.clone(),
                    status: AmendmentStatus::Pending,
                    at: *at,
                    body: body.clone(),
                    intent: intent.clone(),
                };
                view.amendments.push(amendment);
                if *from == PaneId::Operator {
                    accept(&mut view, *n);
                }
            }
            FleetEvent::OrderAmendmentDecided { n, accepted, .. } => {
                if *accepted {
                    accept(&mut view, *n);
                } else if let Some(a) = view.amendments.iter_mut().find(|a| a.n == *n) {
                    a.status = AmendmentStatus::Rejected;
                }
            }
            _ => {}
        }
    }
    view
}

/// A one-line TOML basic string: a multi-line one could hold a `+++` line.
fn quote(s: &str) -> String {
    serde_json::Value::from(s).to_string().replace('\u{7f}', "\\u007F")
}

fn field(out: &mut String, key: &str, value: Option<&str>) {
    if let Some(v) = value {
        out.push_str(&format!("{key} = {}\n", quote(v)));
    }
}

fn list(items: &[String]) -> String {
    items.iter().map(|s| format!("  {},\n", quote(s))).collect()
}

/// `order.md`, in the syntax [`parse_draft`] reads.
fn accept(view: &mut OrderView, n: u64) {
    let Some(a) = view.amendments.iter_mut().find(|a| a.n == n) else { return };
    a.status = AmendmentStatus::Accepted;
    if let Some(body) = &a.body {
        view.body = body.clone();
    }
    if let Some(intent) = &a.intent {
        if intent.purpose.is_some() {
            view.intent.purpose = clean(intent.purpose.clone());
        }
        if intent.end_state.is_some() {
            view.intent.end_state = clean(intent.end_state.clone());
        }
    }
}

pub fn render(view: &OrderView) -> String {
    let body = &view.body;
    let draft = view.draft.map_or("no draft".to_string(), |n| format!("draft {n}"));
    let mut out = format!(
        "+++\n# Order — {draft}, {}. Generated; edit a copy and run `fleet order draft <path>`.\n",
        view.status.as_str()
    );
    field(&mut out, "check", body.check.as_deref());
    if !body.triggers.is_empty() {
        out.push_str(&format!("triggers = [\n{}]\n", list(&body.triggers)));
    }
    out.push_str("\n[intent]\n");
    field(&mut out, "purpose", view.intent.purpose.as_deref());
    field(&mut out, "end_state", view.intent.end_state.as_deref());
    if let Some(end_state) = &body.suggested_end_state {
        out.push_str("\n[suggest]\n");
        field(&mut out, "end_state", Some(end_state));
    }
    for a in &body.assumptions {
        out.push_str("\n[[assumptions]]\n");
        field(&mut out, "text", Some(&a.text));
        field(&mut out, "check", a.check.as_deref());
    }
    for o in &body.options {
        out.push_str("\n[[options]]\n");
        field(&mut out, "text", Some(&o.text));
        out.push_str(&format!("chosen = {}\n", o.chosen));
    }
    for b in &body.blocks {
        out.push_str("\n[[blocks]]\n");
        field(&mut out, "outcome", Some(&b.outcome));
        field(&mut out, "check", b.check.as_deref());
        field(&mut out, "kill", b.kill.as_deref());
    }
    for w in &body.workers {
        out.push_str("\n[[workers]]\n");
        field(&mut out, "run", Some(&w.run.to_string()));
        field(&mut out, "why", w.why.as_deref());
    }
    if let Some(limits) = &body.limits {
        out.push_str("\n[limits]\n");
        if let Some(v) = limits.spend_usd {
            out.push_str(&format!("spend_usd = {v:?}\n"));
        }
        if let Some(v) = limits.time_min {
            out.push_str(&format!("time_min = {v}\n"));
        }
        if let Some(v) = limits.attempts {
            out.push_str(&format!("attempts = {v}\n"));
        }
    }
    for s in &view.standing_orders {
        out.push_str("\n[[standing_orders]]\n");
        field(&mut out, "text", Some(&s.text));
        field(&mut out, "check", s.check.as_deref());
        field(&mut out, "from_run", s.from_run.as_deref());
    }
    for a in &view.amendments {
        out.push_str(&format!("\n[[amendments]]\nn = {}\n", a.n));
        out.push_str(&format!("seats = [\n{}]\n", list(&a.seats)));
        field(&mut out, "note", Some(&a.note));
        field(&mut out, "status", Some(a.status.as_str()));
        field(&mut out, "from", Some(&a.from));
        out.push_str(&format!("at = {}\n", a.at));
    }
    out.push_str("+++\n");
    let prose = [&body.situation, &body.approach, &body.predicted];
    for (heading, text) in HEADINGS.iter().zip(prose) {
        if let Some(text) = text {
            out.push_str(&format!("\n## {heading}\n{text}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::NoticeLevel;
    use crate::pane::PaneId;

    const SMALL: &str = r#"+++
check     = "cargo test -p core paths_with_spaces"

[intent]
purpose   = "Fix the crash when a project path has a space."
end_state = "Opening a project at a path with spaces works."
+++
"#;

    const LARGE: &str = r#"+++
check     = "npm test -- reports/export"
triggers = [
  "An assumption's check fails.",
  "Export turns out to need a server endpoint.",
]

[intent]
purpose   = "Let analysts take report data into a spreadsheet."
end_state = "Every report table has Export CSV, which downloads exactly the rows on screen."

[[assumptions]]
text  = "All seven reports render through ReportTable."
check = "rg -l '<table' src/reports | wc -l   # 1"

[[assumptions]]
text = "Filtered rows are already in the client."

[[blocks]]
outcome = "ReportTable exposes its visible rows as data."
check   = "npm test -- ReportTable"

[[blocks]]
outcome = "Export CSV downloads the visible rows."
check   = "npm test -- reports/export"
kill    = "Still failing after two attempts: stop and report."

[limits]
spend_usd = 15
time_min  = 90
attempts  = 3
+++

## Situation
Scouts found one table component, `ReportTable`, used by all seven
reports. Filtering is client-side in `useReportRows`. `papaparse`
is already a dependency.

## Approach
Build the CSV in the browser from rows ReportTable already holds.
- **Chosen:** client-side with papaparse's `unparse`.
- Considered: a server endpoint. Rejected; the rows are in memory.

## Predicted result
Two small commits, no backend change, export test green within
two attempts.
"#;

    fn err(text: &str) -> String {
        parse_draft(text).unwrap_err()
    }

    fn view_of(text: &str) -> OrderView {
        let parsed = parse_draft(text).unwrap();
        OrderView {
            status: OrderStatus::Drafting,
            draft: Some(1),
            intent: parsed.intent.unwrap_or_default(),
            body: parsed.body,
            ..OrderView::default()
        }
    }

    fn drafted(draft: u64, check: &str) -> FleetEvent {
        FleetEvent::OrderDrafted {
            draft,
            from: PaneId::Orch,
            at: draft as i64 * 10,
            body: OrderBody { check: Some(check.into()), ..OrderBody::default() },
        }
    }

    fn intent(purpose: Option<&str>, end_state: Option<&str>) -> FleetEvent {
        FleetEvent::OrderIntent {
            from: PaneId::Operator,
            at: 1,
            purpose: purpose.map(Into::into),
            end_state: end_state.map(Into::into),
        }
    }

    fn assert_round_trips(view: &OrderView) {
        let text = render(view);
        let parsed = parse_draft(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(parsed.body, view.body, "{text}");
        assert_eq!(parsed.intent.as_ref(), Some(&view.intent), "{text}");
    }

    #[test]
    fn parses_the_small_example() {
        let parsed = parse_draft(SMALL).unwrap();
        assert_eq!(parsed.body.check.as_deref(), Some("cargo test -p core paths_with_spaces"));
        assert_eq!(
            parsed.body,
            OrderBody { check: parsed.body.check.clone(), ..OrderBody::default() }
        );
        let intent = parsed.intent.unwrap();
        assert_eq!(
            intent.purpose.as_deref(),
            Some("Fix the crash when a project path has a space.")
        );
        assert!(intent.end_state.is_some());
    }

    #[test]
    fn parses_the_large_example() {
        let body = parse_draft(LARGE).unwrap().body;
        assert_eq!(body.triggers.len(), 2);
        assert_eq!(body.assumptions.len(), 2);
        assert!(body.assumptions[0].check.is_some());
        assert!(body.assumptions[1].check.is_none());
        assert_eq!(body.blocks.len(), 2);
        assert!(body.blocks[1].kill.is_some());
        assert_eq!(
            body.limits,
            Some(Limits { spend_usd: Some(15.0), time_min: Some(90), attempts: Some(3) })
        );
        assert!(body.situation.unwrap().starts_with("Scouts found"));
        assert!(body.approach.unwrap().contains("- Considered:"));
        assert!(body.predicted.unwrap().ends_with("two attempts."));
    }

    #[test]
    fn blank_values_are_dropped() {
        let body = parse_draft(
            "\n\n+++\ncheck = \"x\"\ntriggers = [\" \"]\n[[blocks]]\noutcome = \"\"\n\
             [limits]\n+++\n## situation\n\n",
        )
        .unwrap()
        .body;
        assert_eq!(body, OrderBody { check: Some("x".into()), ..OrderBody::default() });
    }

    #[test]
    fn refuses_a_missing_or_open_header() {
        assert!(err("## Situation\nhi").contains("must start with a `+++` TOML header"));
        assert!(err("").contains("+++\ncheck"));
        assert!(err("+++\ncheck = \"x\"").contains("never closed"));
    }

    #[test]
    fn refuses_a_missing_check() {
        assert_eq!(err("+++\n+++\n"), NO_CHECK);
        assert_eq!(err("+++\ncheck = \"  \"\n+++\n"), NO_CHECK);
    }

    #[test]
    fn refuses_unknown_keys_by_name() {
        let e = err("+++\ncheck = \"x\"\nowner = \"me\"\n+++\n");
        assert!(e.contains("unknown field `owner`") && e.contains("triggers"), "{e}");
        assert!(e.contains("line 3"), "{e}");
        let e = err("+++\n[intent]\ncheck = \"x\"\n+++\n");
        assert!(e.contains("above the first [table]"), "{e}");
        let e = err("+++\ncheck = \"x\"\n[[blocks]]\noutcome = \"a\"\nowner = \"b\"\n+++\n");
        assert!(e.contains("unknown field `owner`"), "{e}");
    }

    #[test]
    fn refuses_bad_bodies() {
        let e = err("+++\ncheck = \"x\"\n+++\n## Risks\n");
        assert!(e.contains("Risks") && e.contains("Predicted result"), "{e}");
        assert!(err("+++\ncheck = \"x\"\n+++\nhello\n").contains("before the first heading"));
        let e = err("+++\ncheck = \"x\"\n+++\n## Approach\na\n## approach\n");
        assert!(e.contains("twice"), "{e}");
    }

    #[test]
    fn accepts_and_discards_app_owned_tables() {
        let parsed = parse_draft(
            "+++\ncheck = \"x\"\n[[standing_orders]]\ntext = \"a\"\n[[amendments]]\nn = 1\n+++\n",
        )
        .unwrap();
        assert_eq!(parsed.intent, None);
        assert_eq!(parsed.body, OrderBody { check: Some("x".into()), ..OrderBody::default() });
    }

    #[test]
    fn render_round_trips() {
        assert_round_trips(&view_of(SMALL));
        assert_round_trips(&view_of(LARGE));

        let mut view = view_of(LARGE);
        view.intent.purpose = Some("a \"quoted\" \\ path\n+++\n## not a heading\u{7f}".into());
        view.intent.end_state = None;
        view.body.suggested_end_state = Some("done".into());
        view.body.options = vec![ApproachOption { text: "client".into(), chosen: true }];
        view.body.limits = Some(Limits { spend_usd: Some(2.5), ..Limits::default() });
        view.standing_orders =
            vec![StandingOrder { text: "s".into(), check: None, from_run: Some("r1".into()) }];
        view.amendments = vec![Amendment {
            n: 1,
            from: "orch".into(),
            seats: vec!["worker-1".into()],
            note: "n".into(),
            status: AmendmentStatus::Pending,
            at: 5,
            body: None,
            intent: None,
        }];
        assert_round_trips(&view);
    }

    #[test]
    fn the_latest_draft_wins() {
        let view = fold(&[drafted(1, "a"), drafted(2, "b")]);
        assert_eq!(view.status, OrderStatus::Drafting);
        assert_eq!((view.draft, view.drafted_at), (Some(2), Some(20)));
        assert_eq!(view.body.check.as_deref(), Some("b"));
    }

    #[test]
    fn intent_updates_field_by_field() {
        let view = fold(&[intent(Some("p"), Some("e")), intent(None, Some("e2"))]);
        assert_eq!(view.intent.purpose.as_deref(), Some("p"));
        assert_eq!(view.intent.end_state.as_deref(), Some("e2"));
        assert_eq!(view.status, OrderStatus::None);
    }

    #[test]
    fn approve_and_shelve() {
        let approve = FleetEvent::OrderApproved { draft: 1, from: PaneId::Operator, at: 7 };
        let view = fold(&[drafted(1, "a"), approve.clone(), drafted(2, "b")]);
        assert_eq!(view.status, OrderStatus::Approved);
        assert_eq!(view.approved, Some(Approval { draft: 1, at: 7 }));
        assert_eq!(view.draft, Some(2));

        let shelve = FleetEvent::OrderShelved { from: PaneId::Operator, at: 8 };
        let view = fold(&[drafted(1, "a"), approve, shelve, drafted(2, "b")]);
        assert_eq!(view.status, OrderStatus::Shelved);
    }

    #[test]
    fn other_events_are_ignored() {
        let notice = FleetEvent::Notice { level: NoticeLevel::Info, text: "hi".into() };
        assert_eq!(fold(&[notice]), OrderView::default());
    }

    #[test]
    fn view_json_keeps_null_keys() {
        let json = serde_json::to_value(fold(&[drafted(1, "a")])).unwrap();
        assert_eq!(json["status"], "drafting");
        let object = json.as_object().unwrap();
        assert!(object["approved"].is_null() && object.contains_key("approved"));
        let intent = object["intent"].as_object().unwrap();
        assert!(intent.contains_key("purpose") && intent.contains_key("end_state"));
        assert_eq!(json["body"], serde_json::json!({ "check": "a" }));
        assert_eq!(serde_json::to_value(OrderView::default()).unwrap()["status"], "none");
    }

    fn amended(n: u64, from: PaneId, check: Option<&str>) -> FleetEvent {
        FleetEvent::OrderAmended {
            n,
            from,
            at: n as i64,
            seats: vec![PaneId::Worker(2)],
            note: format!("change {n}"),
            body: check.map(|c| OrderBody { check: Some(c.into()), ..OrderBody::default() }),
            intent: None,
        }
    }

    #[test]
    fn fold_amendments_wait_supersede_and_apply_on_accept() {
        let drafted = FleetEvent::OrderDrafted {
            draft: 1,
            from: PaneId::Orch,
            at: 1,
            body: OrderBody { check: Some("old".into()), ..OrderBody::default() },
        };
        let decided = |n, accepted| FleetEvent::OrderAmendmentDecided {
            n,
            from: PaneId::Operator,
            at: 9,
            accepted,
        };
        let events = [
            drafted.clone(),
            amended(1, PaneId::Orch, Some("a1")),
            amended(2, PaneId::Orch, Some("a2")),
        ];
        let view = fold(&events);
        assert_eq!(view.body.check.as_deref(), Some("old"), "pending changes nothing");
        let status: Vec<_> = view.amendments.iter().map(|a| a.status).collect();
        assert_eq!(status, [AmendmentStatus::Withdrawn, AmendmentStatus::Pending]);

        let accepted = fold(events.iter().chain([&decided(2, true)]));
        assert_eq!(accepted.body.check.as_deref(), Some("a2"));
        let rejected = fold(events.iter().chain([&decided(2, false)]));
        assert_eq!(rejected.body.check.as_deref(), Some("old"));
        assert_eq!(rejected.amendments[1].status, AmendmentStatus::Rejected);
    }

    #[test]
    fn fold_an_operator_amendment_applies_at_once() {
        let event = FleetEvent::OrderAmended {
            n: 1,
            from: PaneId::Operator,
            at: 1,
            seats: vec![],
            note: "intent".into(),
            body: None,
            intent: Some(IntentFields { purpose: None, end_state: Some("New end.".into()) }),
        };
        let view = fold([&event]);
        assert_eq!(view.intent.end_state.as_deref(), Some("New end."));
        assert_eq!(view.amendments[0].status, AmendmentStatus::Accepted);
    }
}
