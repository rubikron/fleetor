//! Each pane's system prompt at spawn (D-030, D-042, D-043).
//!
//! These are the *only* thing that tells a live `claude` it is part of a fleet.
//! They go in via `--system-prompt`, never as a `CLAUDE.md` in the pane's cwd —
//! a file there would show up in `git status` and the worker could delete it.
//!
//! **This is a replacement, not an append (D-043).** Since 2.1.223 the flag is
//! `--system-prompt`, so what is rendered here is the pane's whole prompt rather
//! than a postscript to Claude Code's own. `docs/notes/system-prompt-notes.md` measured
//! what that costs: CC's ~6.5 KB of guidance leaves, while its tools, the memory
//! files, the skills listing and the git-status section all stay. The part worth
//! restating is `scaffolding.md`, and the one thing genuinely lost is the working
//! directory — hence `{cwd}`.
//!
//! **The prose lives in `prompts/*.md`, not here.** This module is the renderer:
//! it bakes those files in with `include_str!` so the binary always has a working
//! brief, fills their placeholders, and says whether a template is usable. The
//! operator's own copies are loaded from disk by `src-tauri::prompts` and handed
//! back here as a `template` argument — `fleetor-core` does no I/O (lib.rs §1).
//!
//! Three of the files are **fragments, not templates**: `delivery-contract.md`,
//! `broadcast-rule.md` and `scaffolding.md` are composed *into* the briefs at a
//! placeholder rather than written out in them. That is deliberate. All three are
//! load-bearing — the first is the only reason a model can tell a failed send
//! from a good one, the second is the only mitigation left for broadcast
//! amplification after the rate limiter was removed (D-031), and the third is the
//! working posture a pane no longer inherits from CC now that the prompt is
//! replaced rather than appended (D-043). A template that drops its placeholder is
//! refused rather than rendered. An operator can rewrite everything around them;
//! they cannot be lost by editing prose.
//!
//! [`VERBS`] is the shared list the briefs are checked against and the `fleet` CLI
//! registers its subcommands from, so a rename shows up in both places at once.
//! The tests below assert against **hard-coded literals** on purpose: a test that
//! read `VERBS` would happily pass while the brief taught the model a verb that no
//! longer exists.

use crate::pane::PaneId;

/// Every `fleet` verb, in the order the briefs introduce them. The Phase-3 CLI
/// asserts its clap subcommands match this list exactly.
pub const VERBS: [&str; 11] = [
    "send",
    "broadcast",
    "reply",
    "cmd",
    "task",
    "done",
    "merge",
    "handoff",
    "order",
    "seat",
    "roster",
    "whoami",
];

/// The baked-in orchestrator template. Used when the operator has not put their
/// own `orch.md` in `~/.fleetor/prompts/`, and as the fallback when the one they
/// did put there fails [`validate_orch`].
pub const DEFAULT_ORCH: &str = include_str!("../../../prompts/orch.md");

/// The baked-in worker template. Every worker slot renders from this same file —
/// they differ only in `{me}` and `{peers}`.
pub const DEFAULT_WORKER: &str = include_str!("../../../prompts/worker.md");

/// What a `fleet` exit code means. Composed into both briefs verbatim.
const DELIVERY_CONTRACT: &str = include_str!("../../../prompts/delivery-contract.md");

/// The L5 anti-amplification clause. Composed into the worker brief verbatim.
const BROADCAST_RULE: &str = include_str!("../../../prompts/broadcast-rule.md");

/// The working posture a pane used to inherit from Claude Code's own system
/// prompt and no longer does (D-043). Composed into both briefs verbatim.
const SCAFFOLDING: &str = include_str!("../../../prompts/scaffolding.md");

/// `docs/roadmap/source/vision_tenets.md`, distilled to what an orchestrator can
/// act on (D-044). Composed into the orchestrator brief verbatim — a fragment
/// rather than prose in `orch.md` so an operator can tune how the fleet talks
/// about vision without touching what it does.
const VISION_TENETS: &str = include_str!("../../../prompts/vision-tenets.md");

/// The placeholders an orchestrator template must contain to be usable.
const ORCH_PLACEHOLDERS: [&str; 6] =
    ["cwd", "workers", "branch_prefix", "delivery_contract", "scaffolding", "vision_tenets"];

/// The placeholders a worker template must contain to be usable.
const WORKER_PLACEHOLDERS: [&str; 8] = [
    "me",
    "cwd",
    "peers",
    "branch",
    "branch_prefix",
    "delivery_contract",
    "broadcast_rule",
    "scaffolding",
];

/// What `validate_orch` / `validate_worker` render `{cwd}` as. A template is
/// checked for verbs and placeholders, never for a real path, and inventing one
/// here would only make the failure messages lie about where a pane runs.
const CWD_FOR_VALIDATION: &str = "the pane's working directory";

/// What validation renders `{branch_prefix}` as, for [`CWD_FOR_VALIDATION`]'s
/// reason: a template is checked for shape, and the real prefix depends on which
/// repository the fleet was pointed at (R26).
const BRANCH_PREFIX_FOR_VALIDATION: &str = "fleet/the-target";

/// What [`render_orch`] renders the optional `{integration}` as (D-223). The real
/// path comes from the fleet's layout, which only `render_orch_at`'s caller has.
const INTEGRATION_FOR_VALIDATION: &str = "the fleet's integration worktree";

// --- the briefs ---------------------------------------------------------------

/// Briefing for the orchestrator pane, from the baked-in template — the operator's
/// own `claude`, driving the fleet. It keeps the operator's model and permissions;
/// all this adds is the existence of the other four terminals and how to reach them.
pub fn orch_brief(roster: &[PaneId], cwd: &str, branch_prefix: &str) -> String {
    render_orch(DEFAULT_ORCH, roster, cwd, branch_prefix)
}

/// Briefing for a worker pane, from the baked-in template. Shorter than the
/// orchestrator's, and carrying the L5 anti-amplification clause — five peers that
/// all reply to broadcasts is a token fire that looks like a working fleet.
pub fn worker_brief(me: PaneId, roster: &[PaneId], cwd: &str, branch_prefix: &str) -> String {
    render_worker(DEFAULT_WORKER, me, roster, cwd, branch_prefix)
}

/// The orchestrator brief from an arbitrary template — the seam the operator's own
/// `orch.md` comes in through. Validate it first; this renders whatever it is given.
pub fn render_orch(template: &str, roster: &[PaneId], cwd: &str, branch_prefix: &str) -> String {
    render_orch_at(
        template,
        roster,
        &[],
        cwd,
        INTEGRATION_FOR_VALIDATION,
        branch_prefix,
        Startup::Ask,
    )
}

/// What orch is told one worker runs, so it can match tasks to workers (D-123).
/// Workers are never told it (M25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerSeat {
    pub pane: PaneId,
    pub harness: String,
    pub model: Option<String>,
}

/// What orch does about tasks left in progress when its session starts. It
/// fills the optional `{startup_tasks}` placeholder.
///
/// Every variant waits for orch's first message: nothing starts an agent at
/// launch (D-110).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    /// A fresh launch: go through them with the operator first.
    Ask,
    /// A fresh launch with "finish remaining tasks upon startup" on.
    Resume,
    /// A reopen: the owners are still here, so ask which should continue.
    ReopenedAsk,
    /// A reopen with the setting on: tell each owner to continue.
    ReopenedResume,
}

impl Startup {
    fn text(self) -> &'static str {
        match self {
            Startup::Ask => {
                "Before anything else this session, run `fleet task list --open`. For each \
                 `in-progress` task an earlier run left, ask the operator whether to resume, \
                 release or drop it, and restart none of them before they answer."
            }
            Startup::Resume => {
                "The operator turned on \"finish remaining tasks upon startup\". Before anything \
                 else this session, run `fleet task list --open`, resume every `in-progress` task \
                 an earlier run left without asking, and tell the operator which ones you are \
                 resuming. Hand out no `planned` task at startup, even under a goal you are \
                 resuming: list them and ask the operator. A task whose goal is closed is not \
                 resumed: ask the operator about it."
            }
            Startup::ReopenedAsk => {
                "This session was reopened, so you and your workers still own the tasks you had. \
                 Before anything else, run `fleet task list --open` and ask the operator which \
                 `in-progress` tasks should continue. Tell no worker to continue before they \
                 answer."
            }
            Startup::ReopenedResume => {
                "This session was reopened, so you and your workers still own the tasks you had, \
                 and the operator turned on \"finish remaining tasks upon startup\". Before \
                 anything else, run `fleet task list --open`, tell each owner to continue its \
                 `in-progress` task without asking, and tell the operator which ones are \
                 continuing. Reassign nothing an owner still holds. Hand out no `planned` task at \
                 startup: list them and ask the operator, as you do for a task whose goal is \
                 closed."
            }
        }
    }
}

/// [`render_orch`] with the startup rule chosen.
pub fn render_orch_at(
    template: &str,
    roster: &[PaneId],
    seats: &[WorkerSeat],
    cwd: &str,
    integration: &str,
    branch_prefix: &str,
    startup: Startup,
) -> String {
    let workers = orch_peer_list(roster, seats);
    render(
        template,
        &[
            ("cwd", cwd),
            ("integration", integration),
            ("workers", workers.as_str()),
            ("branch_prefix", branch_prefix),
            ("delivery_contract", DELIVERY_CONTRACT.trim_end()),
            ("scaffolding", SCAFFOLDING.trim_end()),
            ("vision_tenets", VISION_TENETS.trim_end()),
            ("startup_tasks", startup.text()),
        ],
    )
}

/// One worker's brief from an arbitrary template. `me`, `peers` and `cwd` are the
/// only things that differ between the four slots.
pub fn render_worker(
    template: &str,
    me: PaneId,
    roster: &[PaneId],
    cwd: &str,
    branch_prefix: &str,
) -> String {
    let peers = peer_list(roster, me);
    let name = me.to_string();
    let branch = format!("{branch_prefix}/{name}");
    render(
        template,
        &[
            ("me", name.as_str()),
            ("cwd", cwd),
            ("peers", peers.as_str()),
            ("branch", branch.as_str()),
            ("branch_prefix", branch_prefix),
            ("delivery_contract", DELIVERY_CONTRACT.trim_end()),
            ("broadcast_rule", BROADCAST_RULE.trim_end()),
            ("scaffolding", SCAFFOLDING.trim_end()),
        ],
    )
}

/// Substitute `{name}` for each `(name, value)`. Deliberately a plain replace and
/// not `format!`: a template read from disk is not a literal, and prose that
/// happens to contain a brace must not be an error the operator has to debug.
pub fn render(template: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(strip_sections(template), |acc, (name, value)| {
        acc.replace(&format!("{{{name}}}"), value)
    })
}

/// The sections other launch sessions own in the briefs (launch-sessions.md).
pub const SECTIONS: [&str; 3] = ["order", "limits", "diagrams"];

/// Drops `<!-- section:x -->` and `<!-- /section:x -->` lines; what sits between stays.
fn strip_sections(template: &str) -> String {
    template
        .split_inclusive('\n')
        .filter(|line| {
            let t = line.trim();
            !(t.starts_with("<!-- section:") || t.starts_with("<!-- /section:"))
                || !t.ends_with("-->")
        })
        .collect()
}

// --- validation ---------------------------------------------------------------

/// Whether an orchestrator template can be used. `Err` carries a sentence the
/// operator can act on — it reaches them as a `Warn` on the Activity feed.
pub fn validate_orch(template: &str) -> Result<(), String> {
    require_placeholders(template, &ORCH_PLACEHOLDERS)?;
    require_verbs(&render_orch(
        template,
        &default_roster(),
        CWD_FOR_VALIDATION,
        BRANCH_PREFIX_FOR_VALIDATION,
    ))
}

/// Whether a worker template can be used.
pub fn validate_worker(template: &str) -> Result<(), String> {
    require_placeholders(template, &WORKER_PLACEHOLDERS)?;
    require_verbs(&render_worker(
        template,
        PaneId::Worker(1),
        &default_roster(),
        CWD_FOR_VALIDATION,
        BRANCH_PREFIX_FOR_VALIDATION,
    ))
}

fn default_roster() -> Vec<PaneId> {
    PaneId::roster(&crate::pane::WORKER_SLOTS)
}

/// Every placeholder must survive an edit. A missing `{delivery_contract}` is not
/// a cosmetic loss — it is a pane that cannot tell a failed send from a good one.
fn require_placeholders(template: &str, needed: &[&str]) -> Result<(), String> {
    match needed.iter().find(|name| !template.contains(&format!("{{{name}}}"))) {
        None => Ok(()),
        Some(missing) => Err(format!(
            "the template is missing its {{{missing}}} placeholder — \
             a brief without it would leave the pane unable to work. \
             Put {{{missing}}} back, or delete the file to use the built-in brief"
        )),
    }
}

/// A rendered brief must teach every verb the CLI actually has. A brief naming a
/// verb that does not exist teaches the model a command that exits 2, and one
/// omitting a verb hides a capability the fleet is built around.
fn require_verbs(rendered: &str) -> Result<(), String> {
    match VERBS.iter().find(|verb| !rendered.contains(&format!("fleet {verb}"))) {
        None => Ok(()),
        Some(missing) => Err(format!(
            "the rendered brief never mentions `fleet {missing}` — \
             a pane taught an incomplete verb list cannot use the fleet properly"
        )),
    }
}

/// "worker-1, worker-2 and worker-3" — the roster minus yourself, in prose.
fn peer_list(roster: &[PaneId], me: PaneId) -> String {
    join_names(roster.iter().filter(|p| **p != me).map(|p| p.to_string()).collect())
}

/// Orch's peers, each with the harness and model it runs when that is known.
fn orch_peer_list(roster: &[PaneId], seats: &[WorkerSeat]) -> String {
    join_names(
        roster
            .iter()
            .filter(|p| **p != PaneId::Orch)
            .map(|p| match seats.iter().find(|s| s.pane == *p) {
                Some(seat) => {
                    let model = seat.model.as_deref().unwrap_or("its default model");
                    format!("{p} ({}, {model})", seat.harness)
                }
                None => p.to_string(),
            })
            .collect(),
    )
}

fn join_names(names: Vec<String>) -> String {
    match names.split_last() {
        None => "nobody else, yet".to_string(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane::WORKER_SLOTS;

    fn roster() -> Vec<PaneId> {
        PaneId::roster(&WORKER_SLOTS)
    }

    /// Every test renders against the same working directory, so a brief that
    /// differs between two slots differs for a reason other than where it runs.
    const CWD: &str = "/tmp/fleetor-test-target";

    /// What a target's branches are prefixed with, for [`CWD`]'s reason (R26).
    const BRANCH: &str = "fleet/fleetor-test-target-0000";

    /// orch's integration worktree, for [`CWD`]'s reason (D-223).
    const INTEGRATION: &str = "/tmp/state/_shell/worktrees/integration";

    /// A verb rename must not be able to leave the briefs teaching the old one.
    /// Asserted against literals, not `VERBS`, so this test is the tripwire.
    #[test]
    fn both_briefs_teach_every_cli_verb() {
        let literals = [
            "send",
            "broadcast",
            "reply",
            "cmd",
            "task",
            "done",
            "merge",
            "handoff",
            "order",
            "seat",
            "roster",
            "whoami",
        ];
        assert_eq!(
            literals.to_vec(),
            VERBS.to_vec(),
            "VERBS drifted from the verbs the briefs teach"
        );
        for brief in [
            orch_brief(&roster(), CWD, BRANCH),
            worker_brief(PaneId::Worker(1), &roster(), CWD, BRANCH),
        ] {
            for verb in literals {
                assert!(
                    brief.contains(&format!("fleet {verb}")),
                    "brief never mentions `fleet {verb}`"
                );
            }
        }
    }

    #[test]
    fn the_worker_brief_carries_the_anti_amplification_clause() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(
            brief.contains("Never reply to a broadcast unless it names you"),
            "L5 clause missing"
        );
    }

    #[test]
    fn both_briefs_state_that_a_nonzero_exit_means_not_delivered() {
        for brief in [
            orch_brief(&roster(), CWD, BRANCH),
            worker_brief(PaneId::Worker(1), &roster(), CWD, BRANCH),
        ] {
            assert!(brief.contains("exits non-zero"));
            assert!(
                brief.contains("not a promise"),
                "must not let the model read success as delivery (L3)"
            );
        }
    }

    #[test]
    fn briefs_teach_the_framing_the_receiver_actually_sees() {
        // Cross-check against the single source of truth in `message`, so a
        // framing change cannot leave the briefs describing the old one.
        let direct = crate::message::frame_for_pane(PaneId::Worker(3), "x");
        let prefix = direct.trim_end_matches(" x");
        assert!(
            worker_brief(PaneId::Worker(1), &roster(), CWD, BRANCH).contains(prefix),
            "worker brief shows {prefix}"
        );
        assert!(orch_brief(&roster(), CWD, BRANCH).contains("[fleet · worker-2]"));
        assert!(
            orch_brief(&roster(), CWD, BRANCH).contains("→ all"),
            "orch must be able to spot a broadcast too"
        );
    }

    #[test]
    fn a_pane_is_never_listed_among_its_own_peers() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        let peers = brief.lines().find(|l| l.contains("alongside your peers")).unwrap();
        assert!(!peers.contains("worker-2"), "worker-2 listed itself as a peer: {peers}");
        assert!(peers.contains("worker-1") && peers.contains("worker-4"));
    }

    #[test]
    fn peer_prose_reads_correctly_at_every_size() {
        assert_eq!(peer_list(&[PaneId::Orch], PaneId::Orch), "nobody else, yet");
        assert_eq!(peer_list(&PaneId::roster(&[1]), PaneId::Orch), "worker-1");
        assert_eq!(peer_list(&PaneId::roster(&[1, 2]), PaneId::Orch), "worker-1 and worker-2");
        assert_eq!(
            peer_list(&PaneId::roster(&[1, 2, 3]), PaneId::Orch),
            "worker-1, worker-2 and worker-3"
        );
    }

    // --- the externalized templates -------------------------------------------

    /// Nothing may be left behind after rendering. A stray `{peers}` in a live
    /// system prompt is a pane being told the literal word "{peers}" — which
    /// reads as a working brief right up until it matters.
    #[test]
    fn a_rendered_brief_has_no_placeholders_left_in_it() {
        for brief in [
            orch_brief(&roster(), CWD, BRANCH),
            worker_brief(PaneId::Worker(3), &roster(), CWD, BRANCH),
        ] {
            for name in ORCH_PLACEHOLDERS.iter().chain(WORKER_PLACEHOLDERS.iter()) {
                assert!(!brief.contains(&format!("{{{name}}}")), "unrendered {{{name}}}: {brief}");
            }
        }
    }

    /// **R26: a worker is told the branch it is on, and the prefix its peers'
    /// branches share.** The template cannot know either — it is one file shared
    /// by every target — which is exactly how it came to name `fleet/worker-N`,
    /// a branch that has not existed since D-067 put the target slug in the name
    /// (R25). The second assertion is the regression: that spelling must not
    /// survive anywhere in a rendered brief.
    #[test]
    fn a_worker_brief_names_the_branch_it_is_actually_on() {
        let brief =
            render_worker(DEFAULT_WORKER, PaneId::Worker(3), &roster(), CWD, "fleet/api-0730");
        assert!(brief.contains("fleet/api-0730/worker-3"), "its own branch is absent: {brief}");
        assert!(
            !brief.contains("fleet/worker-"),
            "the branch that has not existed since D-067 is still in the brief: {brief}",
        );
    }

    /// The four workers share one template on purpose; only their identity differs.
    #[test]
    fn every_worker_renders_the_same_template_with_its_own_name() {
        let one = worker_brief(PaneId::Worker(1), &roster(), CWD, BRANCH);
        let three = worker_brief(PaneId::Worker(3), &roster(), CWD, BRANCH);
        assert!(one.contains("You are `worker-1`"));
        assert!(three.contains("You are `worker-3`"));

        // Exactly three lines may differ — the title, the peer list and the branch
        // (R26, which added the third). Everything else is the one shared
        // template, byte for byte.
        assert_eq!(one.lines().count(), three.lines().count(), "the briefs are not the same shape");
        let differing: Vec<&str> =
            one.lines().zip(three.lines()).filter(|(a, b)| a != b).map(|(a, _)| a).collect();
        assert_eq!(differing.len(), 3, "more than identity differs: {differing:#?}");
        assert!(differing[0].contains("You are `worker-1`"), "{differing:#?}");
        assert!(differing[1].contains("alongside your peers"), "{differing:#?}");
        assert!(differing[2].contains(&format!("{BRANCH}/worker-1")), "{differing:#?}");
    }

    /// The fragments are composed in, not written out — so an operator rewriting
    /// the prose around them cannot drop them.
    #[test]
    fn the_locked_fragments_are_not_written_out_in_the_templates() {
        for template in [DEFAULT_ORCH, DEFAULT_WORKER] {
            assert!(
                !template.contains("exits non-zero"),
                "the delivery contract is spelled out in the template instead of composed in",
            );
            assert!(
                !template.contains("rendered as GitHub-flavored markdown"),
                "the scaffolding is spelled out in the template instead of composed in",
            );
            assert!(
                !template.contains("A vision is as much what it is not"),
                "the tenets are spelled out in the template instead of composed in",
            );
        }
        assert!(
            !DEFAULT_WORKER.contains("Never reply to a broadcast"),
            "the broadcast rule is spelled out in the template instead of composed in",
        );
    }

    /// D-043: the prompt is a *replacement* now, so everything CC used to supply
    /// and no longer does has to arrive from here. These are the clauses whose
    /// absence changes what a pane will actually do, pinned as literals for the
    /// same reason the verb list is — a reworded `scaffolding.md` that quietly
    /// dropped one would still render, still validate, and still look right.
    #[test]
    fn both_briefs_restate_the_posture_the_default_prompt_used_to_supply() {
        for brief in [
            orch_brief(&roster(), CWD, BRANCH),
            worker_brief(PaneId::Worker(1), &roster(), CWD, BRANCH),
        ] {
            assert!(brief.contains("Report outcomes faithfully"), "a fleet runs on honest reports");
            assert!(
                brief.contains("never wrap up early"),
                "a pane must not abandon work for context"
            );
            assert!(
                brief.contains("adapt rather than retrying it verbatim"),
                "denied means declined"
            );
            assert!(brief.contains("they/them"), "the pronoun default governs user-visible text");
            assert!(
                brief.contains("refuse destructive techniques"),
                "the security posture is not optional"
            );
        }
    }

    // --- the vision-partner content (D-044) -----------------------------------

    /// The rule the whole package exists for: the orchestrator confirms the
    /// vision in writing *before* it decomposes anything. Pinned as a literal,
    /// like the anti-amplification clause — a rewrite that softened this into
    /// "consider checking with the operator" would still render and still
    /// validate, and the fleet would go back to starting fast on the wrong thing.
    #[test]
    fn the_orch_brief_confirms_the_vision_in_writing_before_decomposing() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("Before you decompose anything into work"));
        assert!(brief.contains("State the vision back in writing, and get a yes"));
        assert!(
            brief.contains("Nothing goes to a worker until the vision is confirmed"),
            "the rule needs a consequence, not just an instruction",
        );
    }

    /// The authority bound. "Guide the operator to think bigger" is one proposal,
    /// then deference — an orchestrator that keeps relitigating the goal is worse
    /// than one that never raised it.
    #[test]
    fn the_orch_brief_proposes_a_bigger_frame_at_most_once() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("propose a bigger frame — once"));
        assert!(brief.contains("adopt their frame fully"), "declining must end it");
        assert!(brief.contains("their explicit word is final"));
        assert!(brief.contains("Do not raise it again in the same session"));
    }

    /// The integrity clause, and the sentence it is built on: a better route to
    /// the operator's vision is welcome, a substituted vision never is, and a
    /// deviation the operator finds out about later is the failure being guarded.
    #[test]
    fn the_orch_brief_may_improve_the_route_but_never_swaps_the_vision() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("never quietly substitute a vision of your own"));
        assert!(brief.contains("announced, not discovered later"));
        assert!(
            brief.contains("information to factor in, not an instruction that overrides what the operator asked"),
            "the pre-existing authority anchor must survive the rewrite",
        );
    }

    /// The three attitudes, and the ME→WE line. These are the whole of what
    /// distinguishes a fleetor worker from a `claude` in a worktree.
    #[test]
    fn the_worker_brief_carries_the_three_attitudes() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(brief.contains("How can I be better?"));
        assert!(brief.contains("How can I push for more positive, meaningful impact?"));
        assert!(brief.contains("What do I do when I am confused?"));
        assert!(brief.contains("Improve yourself and the team around you"), "the ME→WE line");
    }

    /// The third attitude's escape route, now that WP-07 has given it one: a
    /// peer for what a peer knows, `orch` for the plan, and the human for what
    /// only the human can settle — **addressed directly**, not relayed. The
    /// relay sentence this replaces ("ask `orch` to put it to the operator")
    /// must not survive alongside it: two routes to the same person is how a
    /// question ends up asked twice or not at all.
    #[test]
    fn a_confused_worker_is_told_exactly_who_to_ask() {
        let brief = worker_brief(PaneId::Worker(3), &roster(), CWD, BRANCH);
        assert!(brief.contains("Ask a peer by name"));
        assert!(brief.contains(r#"`fleet send operator "<question>"`"#), "the direct address");
        assert!(
            !brief.contains("ask `orch` to put it to the operator"),
            "the relay was replaced, not kept beside its replacement",
        );
        assert!(
            brief.contains("nothing waits"),
            "asking must not read as blocking — nothing in the code blocks, and a \
             worker that stops working while it waits has cost the fleet a pane",
        );
    }

    // --- the operator as a participant (WP-07) ----------------------------------

    /// The authority clause, pinned as a literal for the reason WP-02's is: a
    /// rewrite that softened "final" into "important input" would still render
    /// and still validate, and a worker would then weigh the human's answer
    /// against its task's criteria instead of above them.
    #[test]
    fn the_worker_brief_gives_the_operators_word_final_authority() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(brief.contains("[fleet · operator]"), "the framing they will actually see");
        assert!(brief.contains("**their word is final**"));
        assert!(
            brief.contains("outranks `orch`, your task's criteria"),
            "the rule needs what it outranks, or it is a compliment rather than an order",
        );
    }

    /// The vocabulary reaches both panes through the one fragment that already
    /// carries the delivery contract — so a model cannot read `recorded` as a
    /// failed `accepted` and resend a question the human already has.
    #[test]
    fn both_briefs_distinguish_recorded_from_accepted() {
        for brief in [
            orch_brief(&roster(), CWD, BRANCH),
            worker_brief(PaneId::Worker(1), &roster(), CWD, BRANCH),
        ] {
            assert!(brief.contains("**recorded**"), "the third word is taught");
            assert!(
                brief.contains("the human has no terminal"),
                "and why it is a different word — otherwise it reads as a failure",
            );
            assert!(brief.contains("fleet send operator"), "the pane can actually address them");
        }
    }

    /// What orch is told: the human is in-band now, and a worker asking them
    /// something is sanctioned. Without this an orchestrator reading a
    /// worker↔operator exchange in its own input has every reason to treat it
    /// as a worker going around it — and to say so to the worker.
    #[test]
    fn the_orch_brief_says_the_operator_speaks_in_band_and_workers_may_ask_them() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("[fleet · operator]"));
        assert!(brief.contains("They reach any pane directly"));
        assert!(
            brief.contains("that is sanctioned, not a worker going around you"),
            "the permission has to be explicit or the orchestrator will police it",
        );
    }

    /// The tenets are the operator's essay, carried as they wrote it (operator
    /// decision 2026-08-06, D-056 — it reversed WP-02's distillation on the
    /// grounds that the condensed version undermined it). Only the source
    /// newsletter's plugs were dropped: sentences pointing orch at a PDF,
    /// podcast or video it cannot reach.
    #[test]
    fn the_orch_brief_carries_the_tenets_essay_as_the_operator_wrote_it() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        for kept in [
            "nobody drifts to a desired destination",
            "prune toward vision",
            "Write the vision and make it plain",
            "More than one vision is division",
            "If your vision ends with you, it was never big enough",
            "Make the workers want to be better",
        ] {
            assert!(brief.contains(kept), "the essay lost `{kept}`");
        }
        for plug in ["podcast", "YouTube", "Vision Roadmap PDF"] {
            assert!(!brief.contains(plug), "a source plug survived: {plug}");
        }
    }

    /// The three attitudes bind the whole fleet — the original spec said "amongst
    /// the Orchestrator and Worker", and until D-056 orch never got them.
    #[test]
    fn the_orch_brief_carries_the_three_attitudes() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        for attitude in
            ["How can I be better?", "meaningful impact", "If I'm confused, I ask for help"]
        {
            assert!(brief.contains(attitude), "orch lost the attitude `{attitude}`");
        }
    }

    /// The one thing `--system-prompt` genuinely takes away: CC's `# Environment`
    /// section carried the working directory, and nothing else in the request
    /// names it. A pane that does not know where it is cannot be trusted to edit.
    #[test]
    fn every_brief_says_where_the_pane_is_working() {
        assert!(orch_brief(&roster(), "/tmp/target", BRANCH).contains("/tmp/target"));
        assert!(
            worker_brief(PaneId::Worker(2), &roster(), "/tmp/wt-2", BRANCH).contains("/tmp/wt-2")
        );
    }

    /// The whole point of the fragment split: prose can be rewritten freely and
    /// the load-bearing clauses still arrive.
    #[test]
    fn a_rewritten_template_keeps_the_clauses_it_cannot_afford_to_lose() {
        let rewritten = "# hi {me} in {cwd} on {branch}\n\nyour peers: {peers}, under \
             {branch_prefix}. use fleet send / fleet broadcast / \
             fleet reply / fleet cmd / fleet task / fleet done / fleet handoff / fleet order / \
             fleet seat / fleet roster / fleet whoami.\n\n{delivery_contract}\n\n{broadcast_rule}\n\n{scaffolding}\n";
        validate_worker(rewritten).expect("a template with every placeholder is usable");

        let brief = render_worker(rewritten, PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(brief.contains("exits non-zero"), "the delivery contract still arrives");
        assert!(
            brief.contains("Never reply to a broadcast unless it names you"),
            "L5 still arrives"
        );
        assert!(brief.contains("You are `worker-2`") || brief.contains("hi worker-2"));
    }

    /// A template that lost a placeholder is refused, and the refusal names the
    /// one to put back — the operator reads this on the Activity feed.
    #[test]
    fn a_template_that_drops_a_load_bearing_placeholder_is_refused() {
        let branches = "{branch} {branch_prefix}";

        let no_contract =
            format!("# {{me}} in {{cwd}} {branches}\n\npeers: {{peers}}\n\n{{broadcast_rule}}\n\n{{scaffolding}}\n");
        let why = validate_worker(&no_contract).expect_err("must not be usable");
        assert!(why.contains("{delivery_contract}"), "the refusal names the placeholder: {why}");

        let no_rule = format!(
            "# {{me}} in {{cwd}} {branches}\n\npeers: {{peers}}\n\n{{delivery_contract}}\n\n{{scaffolding}}\n"
        );
        assert!(
            validate_worker(&no_rule).is_err(),
            "a worker brief without the L5 rule is not usable"
        );

        let no_workers =
            "# orch in {cwd} {branch_prefix}\n\n{delivery_contract}\n\n{scaffolding}\n\n{vision_tenets}\n";
        assert!(validate_orch(no_workers).is_err(), "an orch brief that never names its peers");

        // D-043's additions are load-bearing the same way, and refused the same way.
        let no_scaffolding = format!(
            "# {{me}} in {{cwd}} {branches}\n\npeers: {{peers}}\n\n{{delivery_contract}}\n\n{{broadcast_rule}}\n"
        );
        let why = validate_worker(&no_scaffolding).expect_err("must not be usable");
        assert!(why.contains("{scaffolding}"), "the refusal names the placeholder: {why}");

        let no_cwd = format!(
            "# {{me}} {branches}\n\npeers: {{peers}}\n\n{{delivery_contract}}\n\n{{broadcast_rule}}\n\n{{scaffolding}}\n"
        );
        let why = validate_worker(&no_cwd).expect_err("must not be usable");
        assert!(why.contains("{cwd}"), "the refusal names the placeholder: {why}");

        // R26's own placeholder is load-bearing for the same reason: a worker that
        // is not told its branch is one that guesses, and `fleet/worker-N` is what
        // guessing looked like for a month (R25).
        let no_branch =
            "# {me} in {cwd} {branch_prefix}\n\npeers: {peers}\n\n{delivery_contract}\n\n{broadcast_rule}\n\n{scaffolding}\n";
        let why = validate_worker(no_branch).expect_err("must not be usable");
        assert!(why.contains("{branch}"), "the refusal names the placeholder: {why}");
    }

    /// A template can keep every placeholder and still teach a verb list that has
    /// drifted from the CLI. That is a pane running commands which exit 2.
    #[test]
    fn a_template_that_forgets_a_verb_is_refused() {
        let missing_whoami =
            "# {me} in {cwd} on {branch} under {branch_prefix}\n\npeers: {peers}. \
             fleet send / fleet broadcast / \
             fleet reply / fleet cmd / fleet task / fleet done / fleet handoff / fleet order / \
             fleet seat / fleet roster.\n\n\
             {delivery_contract}\n\n{broadcast_rule}\n\n{scaffolding}\n";
        let why = validate_worker(missing_whoami).expect_err("must not be usable");
        assert!(why.contains("fleet whoami"), "the refusal names the missing verb: {why}");
    }

    // --- the command channel (D-045) ------------------------------------------

    /// The mandatory `--why` is the reason the verb exists at all, so both briefs
    /// have to teach it as a requirement rather than a nicety. Pinned as literals
    /// for the same reason the anti-amplification clause is: a rewrite that
    /// softened it to "you may add a note" would still render and still validate,
    /// and the log would fill with effects whose reasons were never written down.
    #[test]
    fn both_briefs_teach_the_command_verb_with_its_mandatory_why() {
        for brief in [
            orch_brief(&roster(), CWD, BRANCH),
            worker_brief(PaneId::Worker(1), &roster(), CWD, BRANCH),
        ] {
            assert!(brief.contains("fleet cmd"), "the verb itself");
            assert!(brief.contains("`--why` is required"), "the why must read as a requirement");
            assert!(
                brief.contains("a later self-improvement pass reads"),
                "the why is a reasoning chain, not paperwork",
            );
            // The allowlist is a constant in `command.rs`; a brief that promised
            // more would teach a command the hub refuses.
            for allowed in crate::command::ALLOWED_COMMANDS {
                assert!(brief.contains(allowed), "the brief never names {allowed}");
            }
            assert!(brief.contains("Anything else is refused"), "the boundary is stated");
        }
    }

    /// The worker's post-task self-maintenance move. Without this sentence the
    /// verb exists and nobody uses it: a worker has no other prompt to look at
    /// its own context, and "between tasks, never mid-task" is what keeps it from
    /// compacting away the thing it is in the middle of.
    #[test]
    fn the_worker_brief_teaches_the_post_task_self_maintenance_move() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(brief.contains("When you finish a task, look at your own context"));
        assert!(brief.contains("fleet cmd self"), "the worker points the verb at itself");
        assert!(brief.contains("never mid-task"), "the timing bound is not optional");
    }

    /// The after-`/clear` rule, and it is a *prompt* rule on purpose: nothing in
    /// the delivery path may gate, delay or follow up a command (Tier 1.4), so
    /// the only place a re-brief can be required is here.
    #[test]
    fn the_orch_brief_re_briefs_a_worker_it_clears() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief
            .contains("If you clear a worker, immediately `fleet send` it its task context back"));
        assert!(
            brief.contains("report confident nonsense"),
            "the rule needs its consequence, or it reads as advice",
        );
    }

    // --- the task board (WP-05) -------------------------------------------------

    /// The sentence the whole package rests on. The board is a record; the
    /// **send** is the assignment. Pinned as a literal because a rewrite that
    /// softened it — "post the task and the worker picks it up" — would still
    /// render, still validate, and would teach the fleet to wait on a board that
    /// nothing dispatches from. That is the ticket system growing back in prose
    /// instead of code.
    #[test]
    fn the_orch_brief_mentors_and_the_board_assigns_nobody() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("Posting a task assigns nobody"));
        assert!(brief.contains("Workers claim with `fleet task take"));
        assert!(brief.contains("You do not assign, collect or approve"), "D-252");
        assert!(brief.contains("decides nothing"), "the board is for visibility");
        assert!(
            brief.contains("a claim its author made rather than a verified fact"),
            "`done` is a claim; the receipt is the evidence",
        );
    }

    /// Orch reads what each worker runs so it can match tasks to them; a worker
    /// never does (D-123, M25).
    #[test]
    fn only_the_orch_brief_names_each_workers_harness_and_model() {
        let seat = |slot, harness: &str, model: Option<&str>| WorkerSeat {
            pane: PaneId::Worker(slot),
            harness: harness.to_string(),
            model: model.map(str::to_string),
        };
        let seats = [
            seat(1, "codex", Some("gpt-5.5")),
            seat(2, "claude-code", Some("claude-opus-5-5")),
            seat(3, "claude-code", None),
            seat(4, "codex", Some("gpt-5.5-mini")),
        ];
        let orch =
            render_orch_at(DEFAULT_ORCH, &roster(), &seats, CWD, INTEGRATION, BRANCH, Startup::Ask);
        assert!(orch.contains(
            "worker-1 (codex, gpt-5.5), worker-2 (claude-code, claude-opus-5-5), \
             worker-3 (claude-code, its default model) and worker-4 (codex, gpt-5.5-mini)"
        ));
        assert!(orch.contains("named with the harness and model it runs"));
        assert!(!orch.contains("Claude Code terminals"));
        let worker = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(!worker.contains("codex") && !worker.contains("gpt-5.5"), "{worker}");
    }

    /// Decomposition happens *after* the vision is confirmed (WP-02's clause),
    /// and the criteria have to be falsifiable or the task cannot be argued with.
    #[test]
    fn the_orch_brief_decomposes_only_after_the_vision_and_demands_real_criteria() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("Once the vision is confirmed, record it as a goal, then cut the work into tasks under it"));
        assert!(brief.contains("write one that could fail"));
        assert!(brief.contains("\"Works well\" cannot"), "the counter-example is the teaching");
    }

    /// The worker's half: the criteria *are* done, checking comes before claiming,
    /// and the claim is a claim. Without these three sentences the verb exists and
    /// the board fills up with unchecked `done`s.
    #[test]
    fn the_worker_brief_says_done_is_its_own_claim() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(brief.contains("When your check passes"));
        assert!(
            brief.contains("a claim you are making with your name on it"),
            "the claim must not read as a system-verified fact",
        );
        assert!(brief.contains("fleet task update"), "the worker knows how to say it");
    }

    /// Each role is taught the task subcommands it uses and no others (D-100):
    /// orch opens goals and tasks and edits them, a worker shows, takes up,
    /// finishes and comments.
    /// `{startup_tasks}` says one of three things, and a custom brief may
    /// leave it out.
    #[test]
    fn the_startup_rule_renders_each_way_and_is_optional() {
        let at = |startup| {
            render_orch_at(
                DEFAULT_ORCH,
                &roster(),
                &[],
                CWD,
                INTEGRATION_FOR_VALIDATION,
                BRANCH,
                startup,
            )
        };
        let (ask, resume) = (at(Startup::Ask), at(Startup::Resume));
        assert_eq!(ask, orch_brief(&roster(), CWD, BRANCH), "asking first is the default");
        assert!(ask.contains("ask the operator whether to resume"), "{ask}");
        assert!(
            resume.contains("without asking") && resume.contains("which ones you are resuming")
        );
        assert!(
            resume.contains("Hand out no `planned` task at startup")
                && resume.contains("goal is closed")
        );

        // A reopen follows the same setting; its owners are still there.
        let (asks, continues) = (at(Startup::ReopenedAsk), at(Startup::ReopenedResume));
        assert!(
            asks.contains("ask the operator which") && asks.contains("Tell no worker to continue")
        );
        assert!(
            continues.contains("tell each owner to continue")
                && continues.contains("without asking")
        );
        assert!(continues.contains("Reassign nothing an owner still holds"));
        assert!(continues.contains("Hand out no `planned` task at startup"));
        for brief in [&ask, &resume, &asks, &continues] {
            assert!(!brief.contains("{startup_tasks}"));
            assert!(
                brief.contains("Before anything else"),
                "it acts on its first message, not at launch"
            );
        }
        let without = DEFAULT_ORCH.replace("{startup_tasks}", "");
        validate_orch(&without).expect("a custom brief may drop {startup_tasks}");
    }

    #[test]
    fn each_brief_teaches_its_own_task_subcommands() {
        let orch = orch_brief(&roster(), CWD, BRANCH);
        for taught in [
            "fleet task post --goal",
            "fleet task post --parent 11",
            "fleet task list",
            "fleet task show 14",
            "fleet task update 14 --status",
            "fleet task edit 14",
            "fleet task comment 14",
            "`--goal` takes no value",
            "never on the operator's",
            "fleet task release 14 --why",
            "fleet task take 14",
            "--kill",
            "fleet task overlap",
            "fleet task tags",
            "fleet handoff --goal 11",
            "worker-3, earlier run",
            "starts from `fleet task show 14`",
            "fleet task flag 14",
            "fleet task remove 14",
            "fleet task restore 14",
            "fleet task edit 14 --parent 11",
        ] {
            assert!(orch.contains(taught), "orch is never taught `{taught}`");
        }
        let worker = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        for taught in [
            "fleet task show 14",
            "fleet task take 14 --files",
            "--approach",
            "fleet task overlap --files",
            "fleet task update 14 --status done",
            "fleet task comment 14",
            "--tag",
            "fleet task tags",
            "fleet task release 14 --why",
            "--kill",
            "message them first",
            "If your session was resumed, run `fleet task show`",
            "fleet task post --outcome",
            "opens it unowned",
            "fleet task post --parent 11 --outcome",
            "fleet task flag 14",
            "do not work on it",
        ] {
            assert!(worker.contains(taught), "a worker is never taught `{taught}`");
        }
        for orchs in ["--goal", "fleet task edit", "fleet task remove"] {
            assert!(!worker.contains(orchs), "a worker's brief spends context on `{orchs}`");
        }
        for brief in [&orch, &worker] {
            assert!(brief.contains("never `#14`"), "the shell-comment trap is named");
            assert!(
                !brief.contains("task-id") && !brief.contains("claimed"),
                "the old spelling survived"
            );
        }
    }

    /// Both briefs name the four statuses, because a model that types
    /// `claimed` gets a refusal instead of an update.
    #[test]
    fn both_briefs_name_every_status_the_board_accepts() {
        for brief in [
            orch_brief(&roster(), CWD, BRANCH),
            worker_brief(PaneId::Worker(1), &roster(), CWD, BRANCH),
        ] {
            for status in crate::task::TASK_STATUSES {
                assert!(brief.contains(status), "the brief never names `{status}`");
            }
        }
    }

    // --- receipts, review and the merge (WP-06) ---------------------------------

    /// The delivery contract, restated where a new verb could quietly break it.
    /// `fleet done` is the only verb that runs something, so it is the only place
    /// a model could reasonably assume the exit code describes the *check*. If it
    /// did, a failing check would read as "not delivered" and the worker would
    /// resend a receipt that already arrived. Pinned as a literal, because a
    /// rewrite that dropped the sentence would still render and still validate.
    #[test]
    fn the_worker_brief_separates_the_receipt_from_the_checks_own_result() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(brief.contains("fleet done"), "the verb itself");
        assert!(brief.contains("means only that the *receipt* did not arrive"));
        assert!(brief.contains("never in the exit code"), "the consequence, not just the rule");
        assert!(
            brief.contains("A failing check is information"),
            "a worker that hides a red check is the failure this verb exists to prevent",
        );
    }

    /// The receipt names a commit and the reviewer reads that commit. A worker who
    /// reports before committing sends its reviewer to look at code that does not
    /// contain the work — an honest review of the wrong thing.
    #[test]
    fn the_worker_brief_says_to_commit_before_reporting() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(brief.contains("Commit your work first"));
        assert!(brief.contains("not the files still sitting in your worktree"));
    }

    /// Review happens from the reviewer's **own** worktree, over the shared object
    /// database (D-048). Two things are pinned as literals here and both are
    /// load-bearing: the three-dot diff, because the two-dot form a model would
    /// reach for first renders a peer's additions as deletions; and the Tier-1.7
    /// boundary, because `cd`-ing into a peer's checkout is the security
    /// escalation this arrangement exists to make unnecessary.
    #[test]
    fn the_worker_brief_reads_a_peers_branch_from_its_own_worktree() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        // Built from `BRANCH`, so this cannot drift from the branch a worktree is on (R25).
        let peer = format!("{BRANCH}/worker-3");
        assert!(brief.contains(&format!("git diff {BRANCH}/integration...{peer}")), "three dots");
        assert!(brief.contains("**Check each other's work.**") && brief.contains("It is advice"));
        assert!(brief.contains("Never `cd` into a peer's worktree"), "Tier 1.7");
    }

    /// Read as a worker: nothing tells you to wait for orch's assignment or a verdict.
    #[test]
    fn the_worker_brief_never_waits_on_an_assignment_or_a_verdict() {
        let brief = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        for gone in ["reviewer", "verdict", "sends you yours", "did not hand you", "--met"] {
            assert!(!brief.contains(gone), "`{gone}` survived");
        }
        assert!(brief.contains("nobody hands it out"));
        assert!(
            brief.contains("`fleet merge 14`") && brief.contains("Nobody has to say yes first")
        );
        assert!(brief.contains(&format!("git merge {BRANCH}/integration")), "conflicts, D-512");
    }

    /// Tier 1.1, in the one place the fleet now has a reason to reach for trunk.
    /// Pinned as a literal for the same reason the vision clause is: "merge the
    /// reviewed branch" softened by one word becomes a fleet that merges to main.
    #[test]
    fn the_orch_brief_keeps_merges_on_integration_and_never_on_trunk() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("**Never merge into trunk.**"));
        assert!(
            brief.contains("Trunk is the operator's, and they land integration themselves"),
            "the rule needs whose it is, or it reads as a temporary restriction",
        );
        assert!(brief.contains("**Workers merge their own finished work**"), "D-512");
        assert!(!brief.contains("git worktree add"), "launch creates the integration worktree");
    }

    /// D-223: the integration worktree is the layout's, never a literal `~/.fleetor`,
    /// and an override may drop the placeholder.
    #[test]
    fn the_integration_worktree_is_rendered_from_the_layout() {
        let brief =
            render_orch_at(DEFAULT_ORCH, &roster(), &[], CWD, INTEGRATION, BRANCH, Startup::Ask);
        assert!(brief.contains(&format!("`{INTEGRATION}`")), "{brief}");
        assert!(!brief.contains("~/.fleetor"));
        assert!(!brief.contains("{integration}"));
        let without = DEFAULT_ORCH.replace("{integration}", "/somewhere");
        assert_eq!(validate_orch(&without), Ok(()));
    }

    /// A receipt is evidence, and orch must not read a zero exit as a finished
    /// task — that would put the verification back in the machine, which is
    /// exactly what "no hub-side verification" rules out.
    #[test]
    fn the_orch_brief_treats_a_receipt_as_evidence_rather_than_a_verdict() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("evidence, not a verdict"));
        assert!(brief.contains("not that the task is done"));
        assert!(brief.contains("you get one line"), "the receipt's output stays on the task");
    }

    // --- the handoff (WP-13) ----------------------------------------------------

    /// The sentence the whole package rests on: the finish line is the confirmed
    /// vision, and saying it has been reached is `orch`'s own act. Pinned as a
    /// literal for the reason the board's "the send is the assignment" is — a
    /// rewrite that softened it into "when the tasks are done, wrap up" would
    /// still render and still validate, and would teach the orchestrator to read
    /// a full board as a met goal.
    #[test]
    fn the_orch_brief_hands_the_work_back_only_against_the_confirmed_vision() {
        let brief = orch_brief(&roster(), CWD, BRANCH);
        assert!(brief.contains("fleet handoff"), "the verb itself");
        assert!(brief.contains("The finish line is the vision the operator confirmed"));
        assert!(
            brief.contains("not the last task on the board"),
            "the counter-example is the teaching",
        );
        assert!(brief.contains("Claim only what you verified"));
        assert!(
            brief.contains("no way to check by reading it"),
            "the rule needs its consequence, or `--open` reads as optional paperwork",
        );
    }

    /// The two altitudes, said out loud in both briefs. `done` and `handoff` are
    /// the two verbs a model could most plausibly confuse — they are the only
    /// two that mean *finished* — so each brief names the one that is not
    /// theirs. Without this the orchestrator reaches for `fleet done` (which
    /// refuses it) and a worker reaches for `fleet handoff` (which refuses it),
    /// and both spend a turn finding out.
    #[test]
    fn both_briefs_separate_closing_a_block_from_handing_the_work_back() {
        let orch = orch_brief(&roster(), CWD, BRANCH);
        assert!(orch.contains("**This is not `fleet done`**"));
        assert!(orch.contains("the mission is over"), "what the verb actually claims");

        let worker = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(worker.contains("`fleet handoff` is `orch`'s verb"));
        assert!(
            worker.contains("Yours is `fleet done`"),
            "naming the wrong verb without the right one leaves the worker nowhere",
        );
    }

    /// What ships must pass the check it imposes on everyone else.
    #[test]
    fn the_baked_in_templates_validate() {
        validate_orch(DEFAULT_ORCH).expect("the shipped orch template is usable");
        validate_worker(DEFAULT_WORKER).expect("the shipped worker template is usable");
    }

    /// Prose with a brace in it is not a format string and must not be treated as
    /// one — the operator writes markdown, not Rust.
    #[test]
    fn a_brace_in_prose_survives_rendering() {
        let rendered = render("use {me} for `Vec<{}>` and {unknown}", &[("me", "worker-1")]);
        assert_eq!(rendered, "use worker-1 for `Vec<{}>` and {unknown}");
    }

    /// S3 and S4 write only inside these markers; agents never see the markers.
    #[test]
    fn both_templates_carry_every_section_and_briefs_drop_the_markers() {
        for template in [DEFAULT_ORCH, DEFAULT_WORKER] {
            for name in SECTIONS {
                let open = template.find(&format!("<!-- section:{name} -->\n"));
                let close = template.find(&format!("<!-- /section:{name} -->\n"));
                assert!(open.is_some() && open < close, "section {name} is paired");
            }
        }
        let orch = orch_brief(&roster(), CWD, BRANCH);
        let worker = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        for brief in [orch, worker] {
            assert!(!brief.contains("section:"));
            assert!(!brief.contains("\n\n\n"), "an empty section leaves no gap");
        }
        assert_eq!(
            render("a\n<!-- section:order -->\nkept\n<!-- /section:order -->\nb", &[]),
            "a\nkept\nb"
        );
    }

    /// D-247: orch adds a seat for parallel work or a worker's request, never
    /// to replace a stuck worker, and messages it first; a worker only asks.
    #[test]
    fn orch_adds_seats_and_a_worker_only_asks_for_a_teammate() {
        let orch = orch_brief(&roster(), CWD, BRANCH);
        assert!(orch.contains("fleet seat add --reason"));
        assert!(orch.contains("--seat codex/gpt-5") && orch.contains("[[workers]]"), "D-507");
        assert!(orch.contains("Never add a seat to replace a stuck worker"));
        assert!(orch.contains("message it first"), "D-110: the new seat waits");
        assert!(orch.contains("fleet seat suspend 3 --reason"), "D-335");
        assert!(orch.contains("resume it before adding another"), "D-335");
        assert!(
            orch.contains("fleet seat move 2 --to") && orch.contains("Then message it"),
            "D-508"
        );
        let worker = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(worker.contains("`fleet seat add` is `orch`'s, never yours"));
        assert!(worker.contains("what you need help with and why"));
    }

    /// D-497: orch proposes a short split and holds the intent; workers reshape it.
    #[test]
    fn orch_holds_the_intent_and_workers_reshape_the_split() {
        let orch = orch_brief(&roster(), CWD, BRANCH);
        assert!(orch.contains("Propose the split in one pass and let the fleet iterate"));
        assert!(orch.contains("Which part of the end state does this serve"));
        assert!(orch.contains("run the order's check there as parts come together"));
        let worker = worker_brief(PaneId::Worker(2), &roster(), CWD, BRANCH);
        assert!(worker.contains("a first split, not a finished plan"));
        assert!(worker.contains("which part of the end state it serves"));
        for brief in [&orch, &worker] {
            assert!(brief.contains("After you compact or clear yourself"));
        }
    }
}
