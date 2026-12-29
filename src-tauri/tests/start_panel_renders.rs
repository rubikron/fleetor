//! New fleet renders each of its states (WP-43, D-307, D-360, D-362, D-194): a dialog with
//! no goal box, Start saying what it does, the dirty-folder note, the no-CLI empty state,
//! and Start disabled while starting, on a folder error and with no folder. Rendered
//! through `tests/start_probe/render.tsx`.

const COMPONENT: &str = "ui/src/components/NewFleet.tsx";
const PROBE: &str = "src-tauri/tests/start_probe/render.tsx";

#[path = "common/render.rs"]
mod render;

use render::markup;

fn rendered() -> Option<serde_json::Value> {
    render::probe(PROBE, &[PROBE, COMPONENT], "new-fleet render")
}

fn start_tag(m: &str) -> &str {
    let at = m.find("class=\"nf__start\"").expect("a Start button");
    &m[m[..at].rfind('<').unwrap()..at + m[at..].find('>').unwrap()]
}

#[test]
fn new_fleet_is_a_dialog_with_no_goal_box() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "ready");
    assert!(m.contains("role=\"dialog\""), "{m}");
    assert!(m.contains("nf-scrim"), "over the dimmed frame (D-307):\n{m}");
    assert!(m.contains(">New fleet</h2>"), "{m}");
    assert!(m.contains("aria-label=\"Close\""), "{m}");
    assert!(!m.contains("<textarea"), "a goal box (D-360):\n{m}");
    assert!(m.contains("placeholder=\"Named from your first message\""), "{m}");
    assert!(!m.contains("Create more"), "{m}");
    assert!(!m.contains("seat-row"), "Advanced is closed until asked:\n{m}");
}

#[test]
fn ready_names_the_folder_and_says_what_start_does() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "ready");
    assert!(m.contains("class=\"nf__path\">~/code/my-repo </span>"), "{m}");
    let fixed = m.matches("class=\"nf__fixed\">").count();
    assert_eq!(fixed, 2, "the branch and sha never truncate:\n{m}");
    assert!(m.contains("main</span>") && m.contains("a3f9c21</span>"), "{m}");
    assert!(m.contains("Orch and three workers start in their own clone"), "{m}");
    assert!(
        m.contains(">workers on</span>")
            && m.contains("orch adds or suspends seats as the work needs."),
        "{m}"
    );
    assert!(!start_tag(&m).contains("disabled"), "{m}");
    assert!(m.contains("⌘ ↵"), "{m}");
    assert!(!m.contains("uncommitted"), "a clean folder gets no note:\n{m}");
}

#[test]
fn a_dirty_folder_gets_the_plain_note_and_still_starts() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "dirty");
    assert!(
        m.contains("This folder has 2 uncommitted changes. The fleet starts from your last commit <code>a3f9c21</code>; your edits stay here."),
        "{m}"
    );
    assert!(!start_tag(&m).contains("disabled"), "not a blocker:\n{m}");
}

#[test]
fn a_folder_inside_a_repository_says_the_fleet_works_on_all_of_it() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "part");
    let says =
        "<code>apps/web</code> is part of the my-repo repository, so the fleet works on all of it.";
    assert!(m.contains(says), "{m}");
    assert!(!start_tag(&m).contains("disabled"), "not a blocker:\n{m}");
}

#[test]
fn a_folder_without_a_commit_says_what_start_makes_and_still_starts() {
    let Some(all) = rendered() else { return };
    for (state, says) in [
        ("norepo", "Starting creates one here and commits its files"),
        ("nocommit", "This repository has no commits yet. Starting commits its files"),
    ] {
        let m = markup(&all, state);
        assert!(m.contains(says) && m.contains("<code>.env</code>, are left out"), "{m}");
        assert!(!m.contains("uncommitted"), "there is no last commit to name:\n{m}");
        assert!(!m.contains("· main"), "nor a branch:\n{m}");
        assert!(!start_tag(&m).contains("disabled"), "not a blocker:\n{m}");
    }
}

#[test]
fn with_no_cli_installed_an_empty_state_replaces_the_form() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "nocli");
    assert!(!m.contains("nf__start"), "Start still renders:\n{m}");
    assert!(m.contains("No agent CLI is installed."), "{m}");
    assert!(m.contains("Check again"), "{m}");
}

#[test]
fn start_is_disabled_while_starting_on_a_folder_error_and_with_no_folder() {
    let Some(all) = rendered() else { return };
    let starting = markup(&all, "starting");
    assert!(start_tag(&starting).contains("disabled"), "{starting}");
    assert!(starting.contains("Starting…"), "{starting}");
    let folderr = markup(&all, "folderr");
    assert!(start_tag(&folderr).contains("disabled"), "{folderr}");
    assert!(folderr.contains("That folder isn&#x27;t a git repository."), "{folderr}");
    assert!(!folderr.contains("nf__under"), "the error replaces the path line:\n{folderr}");
    let none = markup(&all, "nofolder");
    assert!(start_tag(&none).contains("disabled"), "{none}");
    assert!(none.contains("Choose a folder"), "{none}");
}

#[test]
fn advanced_holds_seats_network_limits_and_relogin() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "advanced");
    assert!(m.contains("aria-expanded=\"true\""), "{m}");
    assert!(m.contains("worker-3"), "{m}");
    assert!(m.contains("Package registries and each harness"), "{m}");
    assert!(m.contains("docs.rs"), "{m}");
    assert!(!m.contains("chip"), "network is a sentence, no chips:\n{m}");
    assert!(m.contains("failed attempts per task"), "{m}");
    assert!(
        m.contains("time h<input class=\"nf__field nf__num mono\" inputMode=\"decimal\" placeholder=\"none\" value=\"\"/>"),
        "no time limit by default (D-492):\n{m}"
    );
    assert!(m.contains("Re-check logins"), "{m}");
}

#[test]
fn over_a_running_fleet_start_says_it_stops_that_fleet_first() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "running");
    assert!(
        m.contains("Starting stops the running fleet (orch + 4). Its work stays in its branches."),
        "{m}"
    );
    assert!(m.contains("The running fleet stops, then orch and three workers start"), "{m}");
    assert!(
        !start_tag(&m).contains("disabled"),
        "a launch replaces the fleet; it isn't refused:\n{m}"
    );
    let ready = markup(&all, "ready");
    assert!(!ready.contains("running fleet"), "{ready}");
}

#[test]
fn a_seat_shows_the_prefills_reason_until_the_operator_changes_it() {
    let Some(all) = rendered() else { return };
    assert_eq!(markup(&all, "why_kept"), "spread across your plans");
    assert_eq!(markup(&all, "why_changed"), "your pick");
    assert_eq!(markup(&all, "why_none"), "(none)");
}

#[test]
fn the_worker_stepper_has_no_cap() {
    let Some(all) = rendered() else { return };
    let more = |m: &str| {
        let at = m.find(r#"aria-label="one more worker""#).expect("a + button");
        let tag = &m[m[..at].rfind('<').unwrap()..at + m[at..].find('>').unwrap()];
        tag.contains("disabled")
    };
    let four = markup(&all, "four");
    assert!(!more(&four), "four workers can grow:\n{four}");
    let eight = markup(&all, "eight");
    assert!(!more(&eight), "no cap at eight (D-498):\n{eight}");
    assert!(eight.contains("Orch and eight workers"), "{eight}");
    let twenty = markup(&all, "twenty");
    assert!(!more(&twenty) && twenty.contains("Orch and 20 workers"), "{twenty}");
    assert!(!twenty.contains("up to"), "{twenty}");
}

#[test]
fn new_fleet_names_harnesses_by_their_display_names() {
    let Some(all) = rendered() else { return };
    let m = markup(&all, "claude");
    assert!(m.contains(">worker on</span>") && m.contains(">Claude Code<"), "{m}");
    assert!(!m.contains(">claude-code<"), "a harness id leaks:\n{m}");
}
