# WP-35 — Attention: which pane needs me?

status: in-progress size: M
depends-on: — blocks: —
brief-cost: 0 — attention is UI only, no verb and no brief text (D-170).

Decisions D-170–D-176. The screens are in [`wp-35-mockup.html`](../notes/wp-35-mockup.html).

## Outcome

An operator running four workers can see which pane needs them without opening each one. Every pane gets at most one word (working, quiet, rate-limited, errored, exited) on its card, its head and the rail, and the dock bounces once when a pane changes into a state that needs them. This closes the README's own gap: an exhausted plan looked like an idle pane.

## Performance criteria

### Technical

- [x] `cargo test --manifest-path src-tauri/Cargo.toml --test attention --test attention_observes_only --test attention_renders` pass, and the render test fails on a mutation of the word, the duration and the rail count.
- [x] `no_launch_typing.rs` passes with `pty.rs` counts unchanged.
- [x] `fleet roster` output and `PaneState` are byte-identical: `crates/` is untouched.
- [x] The transcript tail read is bounded (`the_tail_read_is_bounded_and_starts_on_a_line`).

### Semantic

- [x] A pane with no signal renders what it rendered before; `quiet` is never worded as `idle` or stuck.
- [ ] Watch the dock bounce on a built app, and the words on a fake-pane run (`FLEETOR_PANE_CMD=tests/fake-pane/fake-pane.sh npm run tauri dev`). Not done by the building session.

## Invariant guardrails

- **Tier 1.4**: the scanner is on the output direction. The coalescer adds one clock read and one atomic store after `emit`. `attention.rs` spells no write needle and the message path never names it (`attention_observes_only.rs`).
- **Tier 1.5**: no word reads as delivered or as a claim about what a model read.
- **D-110**: the dock bounce is presentation. Nothing starts or wakes an agent.
- **Tier 1.6**: nothing is persisted.

## Current state (verified 2026-12-01)

- `pty.rs`: `spawn_pump` is the one output observation point; the coalescer stores `LIVE`, counts `painted`, emits, stores `DEAD` at EOF. `PaneRegistry::kill` removes the entry, so a `Dead` entry is a self-exit.
- `context_gauge.rs`: `GaugeSources` holds each worker's transcript source; orch is never recorded.
- `placement/claude_code.rs`: `latest_transcript`, `project_dir`; an API error is an `assistant` line with `isApiErrorMessage: true`.
- `ui/src/lib/statusTone.ts`, `MissionControl.tsx`, `PaneHead.tsx`, `Sidebar.tsx` own the status word, the cards, the head and the rail count.

## Scope

**In:** S1 working, quiet and exited from paint recency and process exit; S4 errored and rate-limited from a Claude Code transcript; S5 a dock bounce with no new dependency; the card, head and rail; the mockup.

**Out:**
- **S2 and S3, needs-operator from the screen.** Needs measured dialog strings per harness and a zero-token mock-server spike (`examples/attention-spike/`, as `examples/codex-spike` did). Deferred, not dropped: D-176 holds the reason and the unlock, so it is not lost the way R25 lost R23.
- Exit code on `exited` (D-176).
- Attention in `fleet roster`, a verb, or any change to `PaneState` (D-170).
- Transcript signals for codex, cursor and opencode (D-174).
- A notification plugin, a Settings switch for the bounce (D-175).
- An "unavailable" state for an unreadable transcript: a missing file and no error read the same, so the mockup's Unavailable screen is not built.

## Design sketch

`attention::fold(PaneSignals) -> Option<Attention>` is the seam; precedence is exited, then a transcript verdict, then paint. `PaneRegistry::observed()` supplies paint and exit from atomics. `Harness::read_attention` (default `None`) supplies the verdict. `fleet_attention` serves the UI and a shell thread feeds `Tracker`, which decides the bounce. The UI replaces the status word through `AttentionWord`, and the rail counts `rate-limited`, `errored` and `exited`.

## How it landed

S1, S4 and S5 are in. The 30 s quiet threshold and the rate-limit strings are guesses (D-173, D-174). Departures from the mockup: no "read 3 s ago" chip, no Unavailable screen, and the rate-limited detail line shows the transcript's own error and text.
