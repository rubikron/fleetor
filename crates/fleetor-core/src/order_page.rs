//! The order as one Markdown page the operator reads and edits (D-503).
//! Agents keep the `+++` file syntax of [`crate::order`]. Contract:
//! `docs/notes/order-schema.md`, "The page".
//!
//! [`parse_page`] undoes [`to_page`] exactly. A value line that would read as
//! structure gets one backslash on the way out and loses one on the way in.

use crate::order::{one_line, ApproachOption, Assumption, Block, IntentFields, Limits, OrderBody};
use crate::seats::PlannedSeat;

const SECTIONS: [&str; 10] = [
    "Done when",
    "Check",
    "Situation",
    "Assumptions",
    "Approach",
    "Blocks",
    "Workers",
    "Predicted result",
    "Limits",
    "What needs you",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageError {
    /// Counted from 1.
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for PageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

fn err<T>(line: usize, message: impl Into<String>) -> Result<T, PageError> {
    Err(PageError { line, message: message.into() })
}

/// `body.suggested_end_state` is orch's and stays off the page; the caller keeps it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub intent: IntentFields,
    pub body: OrderBody,
}

// --- writing ------------------------------------------------------------------

pub fn to_page(intent: &IntentFields, body: &OrderBody) -> String {
    let mut out = String::from("# ");
    // The title line is already marked by its `#`.
    let purpose = intent.purpose.as_deref().unwrap_or("");
    let (title, rest) = purpose.split_once('\n').map_or((purpose, None), |(a, b)| (a, Some(b)));
    out.push_str(title);
    if let Some(rest) = rest {
        out.push('\n');
        push_lines(&mut out, rest);
    }
    let prose = |text: &Option<String>| text.clone().unwrap_or_default();
    let contents = [
        prose(&intent.end_state),
        body.check.as_deref().map(|c| code(c, 0)).unwrap_or_default(),
        prose(&body.situation),
        list(body.assumptions.iter().map(|a| ("- ".into(), &a.text, &a.check, &None)), "- "),
        approach(body),
        list(
            body.blocks
                .iter()
                .enumerate()
                .map(|(i, b)| (format!("{}. ", i + 1), &b.outcome, &b.check, &b.kill)),
            "1. ",
        ),
        workers(&body.workers),
        prose(&body.predicted),
        limits(body.limits.as_ref()),
        list(body.triggers.iter().map(|t| ("- ".into(), t, &None, &None)), "- "),
    ];
    for (name, content) in SECTIONS.iter().zip(contents) {
        out.push_str(&format!("\n\n## {name}\n\n"));
        push_lines(&mut out, &content);
    }
    out.push('\n');
    out
}

/// `text`, with a backslash before any line that reads as a section heading.
fn push_lines(out: &mut String, text: &str) {
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if heading(line.trim_start_matches('\\')).is_some() {
            out.push('\\');
        }
        out.push_str(line);
    }
}

type Row<'a> = (String, &'a String, &'a Option<String>, &'a Option<String>);

fn list<'a>(rows: impl Iterator<Item = Row<'a>>, empty: &str) -> String {
    let mut out = Vec::new();
    for (marker, text, check, kill) in rows {
        let pad = " ".repeat(marker.len());
        out.push(format!("{marker}{}", indented(text, &pad)));
        if let Some(check) = check {
            let value = code(check, marker.len() + 2);
            let gap = if value.starts_with('\n') { "" } else { " " };
            out.push(format!("{pad}- Check:{gap}{value}"));
        }
        if let Some(kill) = kill {
            out.push(format!("{pad}- Kill: {}", indented(kill, &format!("{pad}  "))));
        }
    }
    if out.is_empty() {
        return empty.to_string();
    }
    out.join("\n")
}

fn approach(body: &OrderBody) -> String {
    let mut out = String::new();
    for (i, line) in body.approach.as_deref().unwrap_or("").split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        if task(line.trim_start_matches('\\')).is_some() {
            out.push('\\');
        }
        out.push_str(line);
    }
    for (i, o) in body.options.iter().enumerate() {
        if i == 0 && !out.is_empty() {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        let mark = if o.chosen { 'x' } else { ' ' };
        out.push_str(&format!("- [{mark}] {}", indented(&o.text, "  ")));
    }
    out
}

fn workers(workers: &[PlannedSeat]) -> String {
    if workers.is_empty() {
        return "1. ".into();
    }
    let row = |(i, w): (usize, &PlannedSeat)| {
        let marker = format!("{}. ", i + 1);
        let pad = " ".repeat(marker.len());
        let why = w.why.as_ref().map(|why| format!("\n{pad}- Why: {why}")).unwrap_or_default();
        format!("{marker}{}{why}", w.run)
    };
    workers.iter().enumerate().map(row).collect::<Vec<_>>().join("\n")
}

fn limits(limits: Option<&Limits>) -> String {
    let limits = limits.cloned().unwrap_or_default();
    let line =
        |name: &str, value: Option<String>| format!("- {name}: {}", value.unwrap_or_default());
    [
        line("Spend", limits.spend_usd.map(|v| format!("${v}"))),
        line("Time", limits.time_min.map(|v| format!("{v} min"))),
        line("Attempts", limits.attempts.map(|v| format!("{v} per block"))),
    ]
    .join("\n")
}

/// A list item's text: each line escaped, the ones after the first under `pad`.
fn indented(text: &str, pad: &str) -> String {
    let mut out = String::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
            if !line.is_empty() {
                out.push_str(pad);
            }
        }
        match structure(line) {
            Some(s) => {
                out.push_str(&line[..s.at]);
                out.push('\\');
                out.push_str(&line[s.at..]);
            }
            None => out.push_str(line),
        }
    }
    out
}

/// A check reads as code: a code span, or a fenced block when it has several lines.
fn code(text: &str, indent: usize) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    if text.contains('\n') {
        let fence = "`".repeat((longest + 1).max(3));
        let pad = " ".repeat(indent);
        let mut out = String::new();
        for line in std::iter::once(fence.as_str()).chain(text.split('\n')).chain([&*fence]) {
            if indent > 0 || !out.is_empty() {
                out.push('\n');
            }
            if !line.is_empty() {
                out.push_str(&pad);
            }
            out.push_str(line);
        }
        return out;
    }
    let ticks = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') { " " } else { "" };
    format!("{ticks}{pad}{text}{pad}{ticks}")
}

// --- reading ------------------------------------------------------------------

type Lines<'a> = Vec<(usize, &'a str)>;

pub fn parse_page(text: &str) -> Result<Page, PageError> {
    let mut found: [Option<Lines>; 10] = Default::default();
    let mut title: Option<Lines> = None;
    let mut current: Option<usize> = None;
    let mut last = 1;
    for (i, line) in text.split('\n').enumerate() {
        let n = i + 1;
        if !line.trim().is_empty() {
            last = n;
        }
        if let Some(name) = heading(line) {
            if title.is_none() {
                return err(n, NO_TITLE);
            }
            let Some(at) = SECTIONS.iter().position(|s| s.eq_ignore_ascii_case(name)) else {
                return err(n, unknown_section(name, text));
            };
            if found[at].is_some() {
                return err(n, format!("`## {}` appears twice", SECTIONS[at]));
            }
            found[at] = Some(Vec::new());
            current = Some(at);
            continue;
        }
        let line = match line.strip_prefix('\\') {
            Some(rest) if heading(rest.trim_start_matches('\\')).is_some() => rest,
            _ => line,
        };
        match (current, &mut title) {
            (Some(at), _) => found[at].get_or_insert_with(Vec::new).push((n, line)),
            (None, Some(title)) => title.push((n, line)),
            (None, None) if line.trim().is_empty() => {}
            (None, None) => match line.strip_prefix('#').filter(|rest| !rest.starts_with('#')) {
                Some(rest) => title = Some(vec![(n, rest)]),
                None => return err(n, NO_TITLE),
            },
        }
    }
    let Some(title) = title else { return err(1, NO_TITLE) };
    let mut sections = Vec::new();
    for (name, lines) in SECTIONS.iter().zip(found) {
        match lines {
            Some(lines) => sections.push(lines),
            None => {
                return err(
                    last,
                    format!("the `## {name}` heading is missing. Put it back; it can be empty"),
                )
            }
        }
    }
    let [end_state, check, situation, assumptions, approach, blocks, workers, predicted, limits, triggers] =
        <[Lines; 10]>::try_from(sections).expect("one entry per section");

    let (approach, options) = read_approach(approach)?;
    let intent = IntentFields { purpose: join(&title), end_state: join(&end_state) };
    let body = OrderBody {
        check: read_check(check.iter().map(|(_, l)| l.to_string()).collect(), |l| l.to_string()),
        situation: join(&situation),
        assumptions: read_items(&assumptions, &ASSUMPTIONS)?
            .into_iter()
            .map(|i| Assumption { text: i.text, check: i.check })
            .collect(),
        approach,
        options,
        blocks: read_items(&blocks, &BLOCKS)?
            .into_iter()
            .map(|i| Block { outcome: i.text, check: i.check, kill: i.kill })
            .collect(),
        workers: read_workers(&workers)?,
        predicted: join(&predicted),
        limits: read_limits(&limits)?,
        triggers: read_items(&triggers, &TRIGGERS)?.into_iter().map(|i| i.text).collect(),
        suggested_end_state: None,
    };
    Ok(Page { intent, body })
}

/// Usually a section's heading mistyped, so the one it was is named.
fn unknown_section(name: &str, text: &str) -> String {
    let has = |s: &&str| text.split('\n').filter_map(heading).any(|h| h.eq_ignore_ascii_case(s));
    match SECTIONS.iter().find(|s| !has(s)) {
        Some(gone) => format!("`## {name}` is not a section, and `## {gone}` is missing"),
        None => format!("`## {name}` is not a section of the order. Use `###` inside one"),
    }
}

/// `order.md` splits its prose on `## ` lines, so prose holding one could not be
/// read back by orch. The page can hold it, so the hub asks before it records.
pub fn fits_order_file(text: &str, body: &OrderBody) -> Result<(), PageError> {
    let prose = [&body.situation, &body.approach, &body.predicted];
    if !prose.iter().any(|p| p.iter().any(|p| p.lines().any(|l| l.starts_with("## ")))) {
        return Ok(());
    }
    let line = text
        .split('\n')
        .position(|l| l.starts_with('\\') && l.trim_start_matches('\\').starts_with("## "))
        .map_or(1, |i| i + 1);
    err(line, "a line inside a section can't start with `## `. Use `###`")
}

const NO_TITLE: &str = "the page starts with `# ` and the purpose";

fn trimmed(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn join(lines: &Lines) -> Option<String> {
    trimmed(&lines.iter().map(|(_, l)| *l).collect::<Vec<_>>().join("\n"))
}

/// The name in a `## name` line. Only the first column counts, as in `order.md`.
fn heading(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("##")?;
    (rest.trim().is_empty() || rest.starts_with(' ')).then(|| rest.trim())
}

/// A `- [ ] text` line in the first column: whether it is ticked, and its text.
fn task(line: &str) -> Option<(bool, &str)> {
    let rest = line.strip_prefix(['-', '*', '+'])?.strip_prefix(" [")?;
    let chosen = match rest.chars().next()? {
        ' ' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    let rest = rest[1..].strip_prefix(']')?;
    (rest.is_empty() || rest.starts_with([' ', '\t'])).then_some((chosen, rest))
}

fn read_approach(lines: Lines) -> Result<(Option<String>, Vec<ApproachOption>), PageError> {
    let start = lines.iter().position(|(_, l)| task(l).is_some()).unwrap_or(lines.len());
    let prose: Lines = lines[..start]
        .iter()
        .map(|(n, l)| match l.strip_prefix('\\') {
            Some(rest) if task(rest.trim_start_matches('\\')).is_some() => (*n, rest),
            _ => (*n, *l),
        })
        .collect();
    let options = read_items(&lines[start..], &OPTIONS)?
        .into_iter()
        .map(|i| ApproachOption { text: i.text, chosen: i.chosen })
        .collect();
    Ok((join(&prose), options))
}

struct ListKind {
    /// What one line is, for the errors.
    line: &'static str,
    item: &'static str,
    check: bool,
    kill: bool,
    task: bool,
}

impl ListKind {
    fn a(&self) -> String {
        let n = if self.item.starts_with(['a', 'o']) { "n" } else { "" };
        format!("a{n} {}", self.item)
    }

    fn holds_no_blocks(&self, line: usize) -> PageError {
        let under = match (self.check, self.kill) {
            (true, true) => ". Only `- Check:` and `- Kill:` lines go under it",
            (true, false) => ". Only a `- Check:` line goes under it",
            _ => "",
        };
        let message = format!(
            "{} can't hold a list, heading, quote or code block{under}. To keep the mark as \
             text, put `\\` before it",
            self.a()
        );
        PageError { line, message }
    }
}

const ASSUMPTIONS: ListKind = ListKind {
    line: "- what is assumed",
    item: "assumption",
    check: true,
    kill: false,
    task: false,
};
const BLOCKS: ListKind =
    ListKind { line: "1. the outcome", item: "block", check: true, kill: true, task: false };
const OPTIONS: ListKind =
    ListKind { line: "- [ ] the option", item: "option", check: false, kill: false, task: true };
const TRIGGERS: ListKind =
    ListKind { line: "- what needs you", item: "line", check: false, kill: false, task: false };

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Text,
    Check,
    Kill,
}

struct Raw {
    line: usize,
    /// The column its text starts in.
    col: usize,
    chosen: bool,
    text: Vec<String>,
    check: Option<Vec<String>>,
    kill: Option<Vec<String>>,
}

struct Item {
    text: String,
    check: Option<String>,
    kill: Option<String>,
    chosen: bool,
}

fn read_items(lines: &[(usize, &str)], kind: &ListKind) -> Result<Vec<Item>, PageError> {
    let mut items: Vec<Raw> = Vec::new();
    let mut part = Part::Text;
    // The column the open value's lines are indented to.
    let mut col = 0;
    let mut blanks: Vec<String> = Vec::new();
    // An open code block in a check: its line, fence character and length.
    let mut fence: Option<(usize, char, usize)> = None;

    for &(n, raw) in lines {
        if let Some((_, c, len)) = fence {
            let line = outdent(raw, col);
            if closes(line, c, len) {
                fence = None;
            }
            push(&mut items, part, line);
            continue;
        }
        if raw.trim().is_empty() {
            blanks.push(outdent(raw, col).to_string());
            continue;
        }
        let t = raw.trim_start_matches([' ', '\t']);
        let indent = columns(&raw[..raw.len() - t.len()]);
        let marked = marker(t);
        let labelled = if kind.check { label(marked.map_or(t, |(_, rest)| rest)) } else { None };

        if let Some((name, value)) = labelled {
            let Some(item) = items.last_mut() else {
                return err(n, format!("a {name} goes under {}: `{}`", kind.a(), kind.line));
            };
            let slot = match name {
                "Kill" if !kind.kill => {
                    return err(n, format!("{} takes a Check, not a Kill", kind.a()))
                }
                "Kill" => {
                    part = Part::Kill;
                    &mut item.kill
                }
                _ => {
                    part = Part::Check;
                    &mut item.check
                }
            };
            if slot.is_some() {
                return err(n, format!("this {} already has a {name}", kind.item));
            }
            *slot = Some(vec![value.to_string()]);
            col = indent + marked.map_or(0, |(width, _)| width);
            blanks.clear();
            if part == Part::Check {
                fence = opens(value.trim_start()).map(|(c, len)| (n, c, len));
            }
            continue;
        }

        let nested = items.last().is_some_and(|i| indent >= i.col);
        if let Some((width, rest)) = marked.filter(|_| !nested) {
            let (chosen, rest) = match (kind.task, task(t)) {
                (true, Some(found)) => found,
                (true, None) => return err(n, format!("an option is `{}`", kind.line)),
                (false, _) => (false, rest),
            };
            if is_block(rest.trim_start()) {
                return Err(kind.holds_no_blocks(n));
            }
            let line = Raw {
                line: n,
                col: indent + width,
                chosen,
                text: vec![rest.to_string()],
                check: None,
                kill: None,
            };
            col = line.col;
            part = Part::Text;
            blanks.clear();
            items.push(line);
            continue;
        }

        if items.is_empty() || (!blanks.is_empty() && indent < 2) {
            return err(n, format!("write each {} as `{}`", kind.item, kind.line));
        }
        let line = if indent < col { t } else { outdent(raw, col) };
        let fresh_check = part == Part::Check
            && items.last().is_some_and(|i| i.check.iter().flatten().all(|l| l.trim().is_empty()));
        if let Some((c, len)) = opens(t).filter(|_| fresh_check) {
            fence = Some((n, c, len));
        } else if is_block(t) {
            return Err(kind.holds_no_blocks(n));
        }
        for blank in std::mem::take(&mut blanks) {
            push(&mut items, part, &blank);
        }
        push(&mut items, part, line);
    }
    if let Some((n, _, _)) = fence {
        return err(n, "this code block is never closed");
    }

    let mut out = Vec::new();
    for raw in items {
        let plain = |lines: Vec<String>| {
            trimmed(&lines.iter().map(|l| unescape(l)).collect::<Vec<_>>().join("\n"))
        };
        let check = raw.check.and_then(|lines| read_check(lines, unescape));
        let kill = raw.kill.and_then(plain);
        match plain(raw.text) {
            Some(text) => out.push(Item { text, check, kill, chosen: raw.chosen }),
            None if check.is_some() || kill.is_some() => {
                return err(raw.line, format!("this {} has no text", kind.item))
            }
            None => {}
        }
    }
    Ok(out)
}

fn push(items: &mut [Raw], part: Part, line: &str) {
    let Some(item) = items.last_mut() else { return };
    let lines = match part {
        Part::Text => &mut item.text,
        Part::Check => item.check.get_or_insert_with(Vec::new),
        Part::Kill => item.kill.get_or_insert_with(Vec::new),
    };
    lines.push(line.to_string());
}

/// A check written as one code span or one fenced block is what is inside it.
fn read_check(lines: Vec<String>, plain: impl Fn(&str) -> String) -> Option<String> {
    let text = trimmed(&lines.join("\n"))?;
    let all: Vec<&str> = text.split('\n').collect();
    if let Some((c, len)) = opens(all[0]) {
        if all.iter().skip(1).position(|l| closes(l, c, len)) == Some(all.len().wrapping_sub(2)) {
            return trimmed(&all[1..all.len() - 1].join("\n"));
        }
    }
    let ticks = text.len() - text.trim_start_matches('`').len();
    if ticks > 0 && !text.contains('\n') && text.len() > 2 * ticks {
        let inner = &text[ticks..];
        if let Some(inner) = inner.strip_suffix(&*"`".repeat(ticks)) {
            if !inner.ends_with('`') && inner.split(|c| c != '`').all(|run| run.len() != ticks) {
                return trimmed(inner);
            }
        }
    }
    // What is left when the code is deleted out of its backticks.
    if ticks == text.len() {
        return None;
    }
    trimmed(&all.into_iter().map(plain).collect::<Vec<_>>().join("\n"))
}

fn read_workers(lines: &Lines) -> Result<Vec<PlannedSeat>, PageError> {
    const LINE: &str = "write each worker as `1. codex/gpt-5`, with `- Why: …` under it";
    let mut out: Vec<PlannedSeat> = Vec::new();
    for &(n, raw) in lines {
        let t = raw.trim();
        let marked = marker(t);
        let rest = marked.map_or(t, |(_, rest)| rest).trim();
        if rest.is_empty() {
            continue;
        }
        if let Some(why) = named(rest, "Why") {
            match out.last_mut() {
                Some(worker) if worker.why.is_none() => worker.why = one_line(why),
                Some(_) => return err(n, "this worker already has a Why"),
                None => return err(n, LINE),
            }
            continue;
        }
        if marked.is_none() {
            return err(n, LINE);
        }
        let run = rest.parse().map_err(|message| PageError { line: n, message })?;
        out.push(PlannedSeat { run, why: None });
    }
    Ok(out)
}

fn read_limits(lines: &Lines) -> Result<Option<Limits>, PageError> {
    const ALLOWED: &str =
        "Limits takes three lines: `- Spend: $25`, `- Time: 90 min` and `- Attempts: 3 per block`";
    let mut limits = Limits::default();
    let mut seen = [false; 3];
    for &(n, raw) in lines {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        let rest = marker(t).map_or(t, |(_, rest)| rest).trim();
        if rest.is_empty() {
            continue;
        }
        let Some((name, value)) = rest.split_once(':') else { return err(n, ALLOWED) };
        let value = value.trim();
        let Some(at) =
            ["spend", "time", "attempts"].iter().position(|k| name.trim().eq_ignore_ascii_case(k))
        else {
            return err(n, ALLOWED);
        };
        if std::mem::replace(&mut seen[at], true) {
            return err(n, format!("{} is set twice", name.trim()));
        }
        if value.is_empty() {
            continue;
        }
        let (number, unit) = split_unit(value);
        match at {
            0 => match dollars(value) {
                Some(v) => limits.spend_usd = Some(v),
                None => return err(n, "Spend is an amount in dollars, like `$25`"),
            },
            1 => {
                let per = match unit {
                    "" | "m" | "min" | "mins" | "minute" | "minutes" => Some(1),
                    "h" | "hour" | "hours" => Some(60),
                    _ => None,
                };
                let minutes =
                    number.parse::<u64>().ok().zip(per).and_then(|(v, p)| v.checked_mul(p));
                if minutes.is_none() {
                    return err(n, "Time is whole minutes or hours, like `90 min` or `2 h`");
                }
                limits.time_min = minutes;
            }
            _ => match (number.parse::<u32>(), unit) {
                (Ok(v), "" | "per block" | "attempts" | "attempts per block") => {
                    limits.attempts = Some(v)
                }
                _ => return err(n, "Attempts is a whole number, like `3 per block`"),
            },
        }
    }
    Ok((limits != Limits::default()).then_some(limits))
}

fn split_unit(value: &str) -> (&str, &str) {
    let digits = value.len() - value.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (&value[..digits], value[digits..].trim())
}

/// `$1,500.50`: a comma only groups thousands, so `1,5` is refused, not read as 15.
fn dollars(value: &str) -> Option<f64> {
    let value = value.strip_prefix('$').unwrap_or(value).trim();
    let (sign, value) = match value.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, value),
    };
    let (whole, cents) = value.split_once('.').unwrap_or((value, "0"));
    let mut groups = whole.split(',');
    let first = groups.next()?;
    let grouped = whole.contains(',');
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(first) || !digits(cents) || (grouped && first.len() > 3) {
        return None;
    }
    if !groups.all(|g| g.len() == 3 && digits(g)) {
        return None;
    }
    format!("{}.{cents}", whole.replace(',', "")).parse::<f64>().ok().map(|v| sign * v)
}

// --- lines --------------------------------------------------------------------

fn columns(space: &str) -> usize {
    space.chars().fold(0, |at, c| if c == '\t' { at / 4 * 4 + 4 } else { at + 1 })
}

/// `line` without its first `col` columns of indentation.
fn outdent(line: &str, col: usize) -> &str {
    let mut at = 0;
    for (i, c) in line.char_indices() {
        if at >= col || !matches!(c, ' ' | '\t') {
            return &line[i..];
        }
        at = if c == '\t' { at / 4 * 4 + 4 } else { at + 1 };
    }
    ""
}

/// A list marker's width with its space, and what follows.
fn marker(t: &str) -> Option<(usize, &str)> {
    let len = if t.starts_with(['-', '*', '+']) {
        1
    } else {
        let digits = split_unit(t).0.len();
        if digits == 0 || digits > 9 || !t[digits..].starts_with(['.', ')']) {
            return None;
        }
        digits + 1
    };
    let rest = &t[len..];
    (rest.is_empty() || rest.starts_with([' ', '\t']))
        .then(|| (len + 1, rest.get(1..).unwrap_or("")))
}

/// `Check: value` or `Kill: value`.
fn label(t: &str) -> Option<(&'static str, &str)> {
    ["Check", "Kill"].into_iter().find_map(|name| Some((name, named(t, name)?)))
}

/// The value in `name: value`.
fn named<'a>(t: &'a str, name: &str) -> Option<&'a str> {
    let head = t.get(..name.len())?;
    let rest = t[name.len()..].strip_prefix(':')?;
    head.eq_ignore_ascii_case(name).then_some(rest)
}

/// A code fence's character and length.
fn opens(t: &str) -> Option<(char, usize)> {
    let c = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = t.len() - t.trim_start_matches(c).len();
    (len >= 3 && !(c == '`' && t[len..].contains('`'))).then_some((c, len))
}

fn closes(line: &str, c: char, len: usize) -> bool {
    let t = line.trim();
    t.len() >= len && t.chars().all(|x| x == c)
}

/// Where a list item's line would read as structure rather than text.
struct Structure {
    /// The byte its backslash goes before; any already there follow.
    at: usize,
    slashes: usize,
    /// A heading, quote, rule or code block, which would end the item.
    block: bool,
}

fn structure(line: &str) -> Option<Structure> {
    let start = line.len() - line.trim_start_matches([' ', '\t']).len();
    let t = &line[start..];
    let slashes_at = |at: usize| line[at..].len() - line[at..].trim_start_matches('\\').len();
    let found = |at: usize, block: bool| Some(Structure { at, slashes: slashes_at(at), block });

    // The backslash goes inside these: `1\.` and `Check\:`.
    let digits = split_unit(t).0.len();
    let word = ["Check", "Kill"]
        .into_iter()
        .find(|w| t.get(..w.len()).is_some_and(|head| head.eq_ignore_ascii_case(w)));
    if (1..=9).contains(&digits) {
        let rest = t[digits..].trim_start_matches('\\');
        let after = rest.strip_prefix(['.', ')'])?;
        return if ends_token(after) { found(start + digits, false) } else { None };
    }
    if let Some(n) = word.map(str::len) {
        return if t[n..].trim_start_matches('\\').starts_with(':') {
            found(start + n, false)
        } else {
            None
        };
    }

    let bare = t.trim_start_matches('\\');
    let hashes = bare.len() - bare.trim_start_matches('#').len();
    let rule = bare.trim_end();
    if ((1..=6).contains(&hashes) && ends_token(&bare[hashes..]))
        || bare.starts_with('>')
        || bare.starts_with("```")
        || bare.starts_with("~~~")
        || (!rule.is_empty() && rule.trim_matches('=').is_empty())
        || (rule.len() >= 2 && ['-', '_', '*'].iter().any(|&c| rule.trim_matches(c).is_empty()))
    {
        return found(start, true);
    }
    let boxed = ["[ ]", "[x]", "[X]"].iter().any(|b| bare.strip_prefix(b).is_some_and(ends_token));
    let bullet = bare.strip_prefix(['-', '*', '+']).is_some_and(ends_token);
    if boxed || bullet {
        return found(start, false);
    }
    None
}

/// A list, heading, quote, rule or code block, written as one.
fn is_block(t: &str) -> bool {
    marker(t).is_some() || structure(t).is_some_and(|s| s.slashes == 0 && s.block)
}

fn ends_token(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with(char::is_whitespace)
}

fn unescape(line: &str) -> String {
    match structure(line) {
        Some(s) if s.slashes > 0 => format!("{}{}", &line[..s.at], &line[s.at + 1..]),
        _ => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(text: &str) -> Option<String> {
        Some(text.into())
    }

    fn full() -> Page {
        Page {
            intent: IntentFields {
                purpose: s("Let analysts take report data into a spreadsheet."),
                end_state: s("Every report table has Export CSV."),
            },
            body: OrderBody {
                check: s("npm test -- reports/export"),
                situation: s("One component, `ReportTable`.\n\n- seven reports\n- one library"),
                assumptions: vec![
                    Assumption { text: "All use ReportTable.".into(), check: s("rg -l '<table'") },
                    Assumption { text: "Rows are in the client.".into(), check: None },
                ],
                approach: s("Build it in the browser."),
                options: vec![
                    ApproachOption { text: "papaparse".into(), chosen: true },
                    ApproachOption { text: "a server endpoint".into(), chosen: false },
                ],
                blocks: vec![
                    Block { outcome: "Rows as data.".into(), check: s("npm test"), kill: None },
                    Block {
                        outcome: "Export downloads.".into(),
                        check: s("cargo fmt\ncargo test"),
                        kill: s("two failed attempts"),
                    },
                ],
                workers: vec![
                    PlannedSeat { run: "codex/gpt-5".parse().unwrap(), why: s("API work.") },
                    PlannedSeat { run: "claude-code".parse().unwrap(), why: None },
                ],
                predicted: s("Two commits."),
                limits: Some(Limits {
                    spend_usd: Some(12.5),
                    time_min: Some(90),
                    attempts: Some(3),
                }),
                triggers: vec!["An assumption fails.".into()],
                suggested_end_state: None,
            },
        }
    }

    fn round_trips(page: &Page) {
        let text = to_page(&page.intent, &page.body);
        let back = parse_page(&text).unwrap_or_else(|e| panic!("{e}\n---\n{text}\n{page:?}"));
        assert_eq!(&back, page, "\n{text}");
    }

    const FULL: &str = "\
# Let analysts take report data into a spreadsheet.

## Done when

Every report table has Export CSV.

## Check

`npm test -- reports/export`

## Situation

One component, `ReportTable`.

- seven reports
- one library

## Assumptions

- All use ReportTable.
  - Check: `rg -l '<table'`
- Rows are in the client.

## Approach

Build it in the browser.

- [x] papaparse
- [ ] a server endpoint

## Blocks

1. Rows as data.
   - Check: `npm test`
2. Export downloads.
   - Check:
     ```
     cargo fmt
     cargo test
     ```
   - Kill: two failed attempts

## Workers

1. codex/gpt-5
   - Why: API work.
2. claude-code

## Predicted result

Two commits.

## Limits

- Spend: $12.5
- Time: 90 min
- Attempts: 3 per block

## What needs you

- An assumption fails.
";

    #[test]
    fn a_whole_order_reads_as_one_page() {
        let page = full();
        assert_eq!(to_page(&page.intent, &page.body), FULL);
        round_trips(&page);
    }

    #[test]
    fn an_empty_order_has_every_section_to_fill_in() {
        let text = to_page(&IntentFields::default(), &OrderBody::default());
        for name in SECTIONS {
            assert!(text.contains(&format!("\n## {name}\n")), "{text}");
        }
        assert!(text.contains("## Assumptions\n\n- \n\n"), "{text}");
        assert!(text.contains("- Spend: \n- Time: \n- Attempts: \n"), "{text}");
        assert_eq!(parse_page(&text).unwrap(), Page::default());
    }

    /// Lines that read as the page's own structure, in every field that can hold them.
    #[test]
    fn awkward_text_survives_in_every_field() {
        let awkward = [
            "# heading",
            "## Blocks",
            "\\## Blocks",
            "- [x] ticked",
            "\\- [ ] escaped",
            "- item",
            "1. first",
            "1\\. first",
            "2) second",
            "Check: npm test",
            "check: npm test",
            "- Check: npm test",
            "Kill: stop",
            "Kill\\: stop",
            "`code`",
            "``` fence",
            "```\nfn main() {}\n```",
            "~~~",
            "> quote",
            "---",
            "===",
            "=",
            "+++",
            "one\ntwo",
            "one\n\n\ntwo",
            "one\n  \n    deep\n\ttab",
            "one\n- [ ] two\n## Limits\n  - Check: x\n3. y",
            "one\n\nCheck: under\n\n# end",
            "a ``b`` c`",
            "`",
            "[ ] box",
            "\\",
            "ends \\",
            "carriage\r\nreturn",
            "**bold** and *_test*",
            "café — “quoted” 漢字",
            "Checkered",
            "Check the box",
            "12",
            "$15",
        ];
        for text in awkward {
            let mut page = full();
            page.intent = IntentFields { purpose: s(text), end_state: s(text) };
            page.body = OrderBody {
                check: s(text),
                situation: s(text),
                assumptions: vec![
                    Assumption { text: text.into(), check: s(text) },
                    Assumption { text: text.into(), check: None },
                ],
                approach: s(text),
                options: vec![
                    ApproachOption { text: text.into(), chosen: false },
                    ApproachOption { text: text.into(), chosen: true },
                ],
                blocks: vec![
                    Block { outcome: text.into(), check: s(text), kill: s(text) },
                    Block { outcome: text.into(), check: None, kill: s(text) },
                    Block { outcome: text.into(), check: None, kill: None },
                ],
                workers: vec![PlannedSeat {
                    run: "opencode/zen/kimi:free".parse().unwrap(),
                    why: one_line(text),
                }],
                predicted: s(text),
                limits: None,
                triggers: vec![text.into(), text.into()],
                suggested_end_state: None,
            };
            round_trips(&page);
        }
    }

    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 33) as usize) % n
        }

        fn text(&mut self) -> String {
            const BITS: [&str; 40] = [
                "#", "##", " ", " ", "-", "*", "+", "1", "23", ".", ")", "[", "]", "[ ]", "[x]",
                "x", "Check", "Kill", "check", ":", "`", "``", "```", "~~~", "\n", "\n", "\n",
                "\\", "\\", "\t", ">", "=", "_", "word", "Blocks", "Limits", "é", "$", "\r", "",
            ];
            let n = 1 + self.roll(12);
            (0..n).map(|_| BITS[self.roll(BITS.len())]).collect()
        }

        fn some(&mut self) -> Option<String> {
            if self.roll(4) == 0 {
                None
            } else {
                trimmed(&self.text())
            }
        }

        fn must(&mut self) -> String {
            loop {
                if let Some(text) = trimmed(&self.text()) {
                    return text;
                }
            }
        }

        fn many<T>(&mut self, mut one: impl FnMut(&mut Self) -> T) -> Vec<T> {
            (0..self.roll(4)).map(|_| one(self)).collect()
        }

        fn page(&mut self) -> Page {
            let limits = Limits {
                spend_usd: (self.roll(2) == 0).then(|| self.roll(100_000) as f64 / 64.0),
                time_min: (self.roll(2) == 0).then(|| self.roll(9999) as u64),
                attempts: (self.roll(2) == 0).then(|| self.roll(99) as u32),
            };
            Page {
                intent: IntentFields { purpose: self.some(), end_state: self.some() },
                body: OrderBody {
                    check: self.some(),
                    situation: self.some(),
                    assumptions: self.many(|d| Assumption { text: d.must(), check: d.some() }),
                    approach: self.some(),
                    options: self
                        .many(|d| ApproachOption { text: d.must(), chosen: d.roll(2) == 0 }),
                    blocks: self.many(|d| Block {
                        outcome: d.must(),
                        check: d.some(),
                        kill: d.some(),
                    }),
                    workers: self.many(|d| PlannedSeat {
                        run: "codex/gpt-5".parse().unwrap(),
                        why: one_line(&d.text()),
                    }),
                    predicted: self.some(),
                    limits: (limits != Limits::default()).then_some(limits),
                    triggers: self.many(Self::must),
                    suggested_end_state: None,
                },
            }
        }
    }

    #[test]
    fn random_orders_survive() {
        let mut dice = Dice(7);
        for _ in 0..20_000 {
            round_trips(&dice.page());
        }
    }

    /// Whatever is typed, a page that is accepted means the same when written again.
    #[test]
    fn a_typed_page_is_refused_or_stable() {
        let mut dice = Dice(11);
        let mut accepted = 0;
        for _ in 0..20_000 {
            let page = dice.page();
            let mut lines: Vec<String> =
                to_page(&page.intent, &page.body).split('\n').map(str::to_string).collect();
            for _ in 0..1 + dice.roll(3) {
                let at = dice.roll(lines.len());
                match dice.roll(3) {
                    0 => lines[at] = dice.text(),
                    1 => lines.insert(at, dice.text()),
                    _ => {
                        lines.remove(at);
                    }
                }
            }
            if let Ok(page) = parse_page(&lines.join("\n")) {
                accepted += 1;
                round_trips(&page);
            }
        }
        assert!(accepted > 1_000, "{accepted}");
    }

    fn refused(from: &str, to: &str) -> String {
        assert!(FULL.contains(from), "{from}");
        parse_page(&FULL.replacen(from, to, 1)).unwrap_err().to_string()
    }

    #[test]
    fn errors_name_the_line_and_what_is_allowed() {
        let e = refused("# Let", "Let");
        assert_eq!(e, "line 1: the page starts with `# ` and the purpose");
        let e = refused("## Situation", "## Risks");
        assert!(e == "line 11: `## Risks` is not a section, and `## Situation` is missing", "{e}");
        let e = refused("## Approach", "## Risks\n\n## Approach");
        assert!(e.contains("Use `###` inside one"), "{e}");
        let e = refused("## Blocks\n", "");
        assert!(e.contains("`## Blocks` heading is missing"), "{e}");
        let e = refused("## Limits", "## Check");
        assert!(e.contains("appears twice"), "{e}");
        let e = refused("   - Kill: two", "   - Kil: two");
        assert!(e.starts_with("line 41:") && e.contains("`- Kill:`"), "{e}");
        let e = refused("1. Rows as data.", "1. - Rows as data.");
        assert!(e.starts_with("line 33: a block can't hold a list"), "{e}");
        let e = refused("- Rows are in the client.", "  - Kill: it");
        assert!(e.contains("an assumption takes a Check"), "{e}");
        let e = refused("1. Rows as data.\n", "");
        assert!(e.contains("a Check goes under a block"), "{e}");
        let e = refused("1. Rows as data.", "1. ");
        assert!(e.contains("this block has no text"), "{e}");
        let e = refused("     ```\n   - Kill", "   - Kill");
        assert!(e.contains("never closed"), "{e}");
        let e = refused("- [ ] a server", "- a server");
        assert!(e.contains("`- [ ] the option`"), "{e}");
        let e = refused("- An assumption fails.", "An assumption fails.");
        assert!(e.contains("`- what needs you`"), "{e}");
        let e = refused("$12.5", "a lot");
        assert!(e.starts_with("line 55:") && e.contains("`$25`"), "{e}");
        assert!(refused("$12.5", "$1,5").contains("dollars"));
        assert!(refused("90 min", "soon").contains("`2 h`"));
        assert!(refused("- Time", "- Tokens").contains("three lines"));
        assert!(refused("3 per block", "3.5").contains("whole number"));
        assert!(refused("1. codex/gpt-5", "1. codex, gpt-5").contains("like `codex/gpt-5`"));
        assert!(refused("2. claude-code", "claude-code").contains("write each worker as"));
        assert!(refused("1. codex/gpt-5\n", "").contains("write each worker as"));
    }

    #[test]
    fn what_a_person_types_is_read_kindly() {
        let typed = FULL
            .replacen("`npm test -- reports/export`", "npm test -- reports/export", 1)
            .replacen("   - Check: `npm test`", "  check: npm test", 1)
            .replacen("2. Export", "- Export", 1)
            .replacen("$12.5", "1,250 ", 1)
            .replacen("90 min", "2 h", 1)
            .replacen("- Attempts: 3 per block", "Attempts: 3", 1);
        let page = parse_page(&typed).unwrap();
        assert_eq!(page.body.check, full().body.check);
        assert_eq!(page.body.blocks, full().body.blocks);
        for left in ["`", "``"] {
            let emptied = FULL.replacen("`npm test -- reports/export`", left, 1);
            assert_eq!(parse_page(&emptied).unwrap().body.check, None);
        }
        assert_eq!(
            page.body.limits,
            Some(Limits { spend_usd: Some(1250.0), time_min: Some(120), attempts: Some(3) })
        );
    }

    #[test]
    fn prose_that_order_md_would_split_is_named() {
        let typed = FULL.replacen("Two commits.", "Two commits.\n\\## Later", 1);
        let page = parse_page(&typed).unwrap();
        assert_eq!(page.body.predicted.as_deref(), Some("Two commits.\n## Later"));
        let e = fits_order_file(&typed, &page.body).unwrap_err();
        assert_eq!((e.line, e.message.contains("`###`")), (52, true));
        assert!(fits_order_file(FULL, &full().body).is_ok());
    }
}
