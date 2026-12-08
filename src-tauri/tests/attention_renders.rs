//! **Each attention word renders on the card, the pane head and the rail**
//! (WP-35, D-170..D-175; C63).
//!
//! Same shape as `pane_head_renders.rs`: `tests/attention_probe/render.tsx`
//! renders the real components with data only, this file bundles it with the
//! repo's esbuild, runs it under `node` and asserts on the markup. It skips
//! loudly without `esbuild` or `node`.

const COMPONENT: &str = "ui/src/components/AttentionWord.tsx";
const PROBE: &str = "src-tauri/tests/attention_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(PROBE, &[PROBE, COMPONENT], "attention render")
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn the_head_states_each_attention_word_in_the_status_slot() {
    let Some(all) = rendered() else { return };
    for (key, word, tone) in [
        ("head_working", ">working<", "pane__status--green"),
        ("head_quiet", ">quiet<", "pane__status--muted"),
        ("head_rate_limited", ">rate-limited<", "pane__status--coral"),
        ("head_errored", ">errored<", "pane__status--red"),
        ("head_exited", ">exited<", "pane__status--red"),
    ] {
        let head = markup(&all, key);
        assert!(head.contains(word), "{key} lost its word:\n{head}");
        assert!(head.contains(tone), "{key} lost its tone {tone}:\n{head}");
        assert_eq!(count(&head, "pane__status "), 1, "{key} renders two status words:\n{head}");
    }
    let quiet = markup(&all, "head_quiet");
    assert!(quiet.contains("4 m"), "the quiet head no longer says for how long:\n{quiet}");
    let working = markup(&all, "head_working");
    assert!(!working.contains("attention__for"), "working carries a duration:\n{working}");
}

#[test]
fn an_idle_pane_reads_idle_and_never_as_a_fault() {
    let Some(all) = rendered() else { return };
    let head = markup(&all, "head_idle");
    assert!(head.contains(">idle<") && head.contains("pane__status--muted"), "{head}");
    assert!(!head.contains("attention__for"), "idle carries a duration:\n{head}");
    for key in ["cards_idle", "card_orch_idle"] {
        let card = markup(&all, key);
        assert!(card.contains(">idle<"), "{key} lost its word:\n{card}");
        assert!(card.contains("last turn ended · from the transcript"), "{key}:\n{card}");
        for bad in ["cause not known", "no paint", "paint and exit only", "mc-card--attention"] {
            assert!(!card.contains(bad), "{key} reads as a fault ({bad}):\n{card}");
        }
    }
}

#[test]
fn a_pane_with_no_signal_keeps_todays_status_word() {
    let Some(all) = rendered() else { return };
    let live = markup(&all, "head_none_live");
    assert!(live.contains(">live<"), "no signal no longer reads `live`:\n{live}");
    let idle = markup(&all, "head_none_idle");
    assert!(idle.contains(">standby<"), "no signal no longer reads `standby`:\n{idle}");
    for head in [&live, &idle] {
        for word in ["working", "quiet", "rate-limited", "errored", "exited", "idle"] {
            assert!(!head.contains(word), "a pane with no signal renders `{word}`:\n{head}");
        }
    }
}

#[test]
fn the_cards_carry_each_word_and_its_detail() {
    let Some(all) = rendered() else { return };
    let cards = markup(&all, "cards_all");
    for word in [">working<", ">rate-limited<", ">errored<"] {
        assert!(cards.contains(word), "the cards lost {word}:\n{cards}");
    }
    assert_eq!(count(&cards, ">quiet<"), 2, "orch and worker-2 are quiet:\n{cards}");
    assert!(cards.contains("2 m") && cards.contains("4 m"), "quiet lost its duration:\n{cards}");
    assert!(
        cards.contains("<code>authentication_failed</code>")
            && cards.contains("OAuth token revoked · Please run /login"),
        "the errored card lost the transcript's own words:\n{cards}"
    );
    assert!(cards.contains("paint and exit only"), "orch's card no longer says what it reads");
    assert!(cards.contains("cause not known"), "a quiet worker claims a cause");
    assert_eq!(
        count(&cards, "mc-card--attention"),
        2,
        "only rate-limited and errored take the coral border:\n{cards}"
    );
}

#[test]
fn an_exited_card_says_so_and_orch_stays_paint_and_exit_only() {
    let Some(all) = rendered() else { return };
    let exited = markup(&all, "cards_exited");
    assert!(exited.contains(">exited<"), "the exited card lost its word:\n{exited}");
    assert!(
        exited.contains("the process ended on its own · exit code not captured"),
        "the exited card lost its detail:\n{exited}"
    );
    for key in ["card_orch_working", "card_orch_exited", "card_orch_errored"] {
        let card = markup(&all, key);
        assert!(card.contains("paint and exit only"), "{key} lost its detail:\n{card}");
        assert!(!card.contains("transcript ·"), "{key} shows a transcript detail:\n{card}");
    }
}

#[test]
fn cards_with_no_signal_read_as_before_and_a_failed_read_says_so() {
    let Some(all) = rendered() else { return };
    let none = markup(&all, "cards_none");
    assert_eq!(count(&none, ">live<"), 5, "no signal no longer reads `live`:\n{none}");
    assert!(!none.contains("attention-banner") && !none.contains("mc-card__detail"));
    let failed = markup(&all, "cards_failed");
    assert!(failed.contains("attention read failed"), "a failed read is silent:\n{failed}");
    assert_eq!(count(&failed, ">live<"), 5, "a failed read replaces today's words:\n{failed}");
}

#[test]
fn the_rail_counts_only_what_needs_you() {
    let Some(all) = rendered() else { return };
    let rail = markup(&all, "rail_all");
    assert!(
        rail.contains("nav__count nav__count--attention\">2<"),
        "Terminals lost its count of rate-limited and errored:\n{rail}"
    );
    assert!(
        rail.contains("2 panes need you: worker-3 rate-limited, worker-4 errored"),
        "the count has no hover naming the panes:\n{rail}"
    );
    let with_exit = markup(&all, "rail_exited");
    assert!(
        with_exit.contains("nav__count--attention\">3<"),
        "exited is not counted:\n{with_exit}"
    );
    let quiet = markup(&all, "rail_quiet_only");
    assert!(
        !quiet.contains("nav__count") && !quiet.contains("nav__dot"),
        "working and quiet raised a count:\n{quiet}"
    );
    let collapsed = markup(&all, "rail_collapsed");
    assert!(collapsed.contains("nav__dot nav__dot--attention"), "no dot fallback:\n{collapsed}");
}

#[test]
fn the_probe_supplies_data_and_never_the_markup() {
    let probe = std::fs::read_to_string(render::root().join(PROBE)).expect("probe reads");
    for phrase in ["pane__status", "mc-card__", "nav__count", "attention__for", "<span", "<small"] {
        assert!(
            !probe.contains(phrase),
            "{PROBE} spells `{phrase}`, which a component must produce"
        );
    }
}
