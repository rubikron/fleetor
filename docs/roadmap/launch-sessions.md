# Launch: eight parallel sessions

Launch work (D-249) is split across eight Claude Code sessions that run at the same time. This page is the contract between them: who owns which files, which interfaces must land first, and how branches merge. Every session reads it before starting.

| Session | Package | Owns |
|---|---|---|
| S1 | Design system and brand (PRD kept outside the repo) | `ui/src/theme.ts`, `ui/src/styles.css` tokens, design mockups under `docs/notes/design/` |
| S2 | [WP-41](41-open-fleet-protocol.md) Open fleet protocol, then [WP-40](40-growing-fleet.md) in the same slot | `prompts/*.md`, task-board verbs (incl. overlap query), Scoreboard "accepted", stage strip, Integration states; then `fleet seat add` |
| S3 | [WP-42](42-the-order.md) The order, the ideation screen and the worktree viewer | order file and its verb, the order panel, Approve, the shared document renderer and side-by-side viewer |
| S4 | [WP-43](43-goal-first-start.md) Goal-first start, scouts, seats and limits | `Homepage.tsx`, `StartGate.tsx`, launch path, scout mode, harness limits, network access at setup |
| S5 | [WP-44](44-running-screen.md) The running screen and the chat view | app shell (`App.tsx`, layout, rail, sheets), overview, needs-you strip, Chat \| Terminal (with a side-panel slot for S3's viewer), overlap display |
| S6 | [WP-45](45-review-and-return.md) After-run review and landing | review sheet, standing orders, land to trunk |
| S7 | Proof track (PRD kept outside the repo) | dev set, runner, self-improvement loop, stress tests |
| S8 | [WP-46](46-continue-and-reopen.md) Continue: the returning user and reopen | home last-run card, Continue, reopen (WP-29, WP-31, R12, opencode) |

## Contracts that land first

Each owner publishes its contract as its **first checkpoint**, before other work. Consumers code against the published draft; changes after publication are announced in the owner's PR description.

1. **Order schema** (owner S3) → `docs/notes/order-schema.md`. Fields: intent (purpose, end state), situation, assumptions with checks, approach, blocks, predicted result, limits, triggers (what needs the operator), standing orders, amendments. Schema is an expensive-to-reverse choice: S3 presents 2–3 options to the operator and waits for a pick. Consumers: S4 (approval moves scouts to building), S5 (triggers feed needs-you), S6 (review compares order with outcome; standing orders section), S7 (dev-set runs produce orders).
2. **Needs-you item** (owner S5) → `docs/notes/needs-you.md`. One item shape: source seat, kind (trigger, limit, pane state, orch prompt), text, the decision asked, link target. Producers: S3 (assumption broke, amendment pending), S4 (limit breached), S2 (kill criterion hit, seat added).
3. **App shell** (owner S5): left rail, orch column, a right-panel slot and a sheet primitive. Until it lands, S3, S6 and S8 build their panels as standalone components shown on a dev route (`ui/src/dev/`).
4. **Prompt sections** (owner S2): S2's first commit adds marked sections to `prompts/orch.md` and `prompts/worker.md`: `<!-- section:order -->`, `<!-- section:scout -->`, `<!-- section:limits -->`, `<!-- section:diagrams -->`. S3 and S4 edit only inside their sections; S2 owns everything else in those files.
5. **Tokens** (owner S1): role names land first in `ui/src/tokens.css`, mapped to today's D-208 values (D-300); code against those names and add no new colours. Values change in place after the style tiles, so nobody migrates twice. Each session moves its own components off the retired names. Shared layout: `docs/notes/design/wireframes.html`.

## How branches merge

- One git worktree and branch per session, off `master`. Never touch or delete `~/harness/fleetor-ft`.
- Test fleets use `FLEETOR_TEST_ROOT=~/harness/.fleetor-roots/<worktree>` (D-220), never `~/.fleetor`.
- Rebase on `master` at least daily; keep PRs small. Merge order when two PRs touch the same file: the file's owner first.
- A verb change moves both prompt files, `VERBS`, the clap enum and pinned tests in one commit (TEMPLATE exit checklist).
- Every changed default gets a decision file; cite D-numbers in commit subjects.
- Each session numbers decisions from its own block, so parallel branches never collide: S1 D-300–D-319, S2 D-320–D-339, S3 D-340–D-359, S4 D-360–D-379, S5 D-380–D-399, S6 D-400–D-419, S7 D-420–D-439, S8 D-440–D-459. INDEX rows stay in numeric order; gaps are expected.

## Standing rules every session carries

- **D-110:** nothing starts an agent by itself. Scouting starts because the operator pressed Start with a goal (D-250); the app never sends a message on its own.
- **The repo is public:** no strategy, positioning or benchmark plans in it.
- **Agents stay real TUIs** (D-255): no headless or SDK mode.
- **No judge agent in the product** (D-092, D-256).

## Order of completion

All eight start on day one. Waits inside a session are only on the contracts above (first checkpoints). S2 continues with WP-40 after WP-41. S7 builds its runner and dev set now, runs the self-improvement loop once S2–S6 and S8 have landed, freezes, then runs the published measurement (D-260, D-261).
