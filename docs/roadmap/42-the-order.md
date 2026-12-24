# WP-42 — The order and the ideation screen

status: landed size: L
depends-on: 41 (prompt section `order`) blocks: 43 (approval), 44 (triggers), 45 (review)
brief-cost: + one section in each brief
session: S3 in [launch-sessions.md](launch-sessions.md)

## Outcome

Ideation ends in a one-page order the operator approves. The operator writes the intent; orch drafts the rest beside the conversation; one Approve hands the plan to the workers. The order is a structured file that the running screen, the after-run review and the next run all read.

## Performance criteria

### Technical

- [ ] **First checkpoint:** `docs/notes/order-schema.md` with 2–3 schema options presented to the operator; build only after the pick. Fields per [launch-sessions.md](launch-sessions.md) contract 1, including predicted result (D-259) and numbered amendments.
- [ ] A verb (working name `fleet order`) lets orch write and amend the order; amendments are numbered and name the seats they affect. Verb rules per TEMPLATE checklist.
- [ ] The order file lives with the run and is archived with it (D-086 path conventions; verify).
- [ ] Order panel: live document, intent editable by the operator only, the rest rendered from the file as orch writes it; typeset look (D-258). Built as a component on a dev route until S5's shell lands, then mounted in the right-panel slot.
- [ ] Approve: one action that records the approval in the log and emits the event S4 uses to move workers from scout to build. Approve is the operator's message (D-110).
- [ ] Shelve: the operator can close a goal at the order without building (Amazon's normal outcome).
- [ ] Tests for the verb, the file round-trip, amendment numbering and the approval event.

- [ ] Side-by-side worktree viewer (D-264), reusing the order panel's renderer: in a pane's Chat view (WP-44's side-panel slot), list and render that worker's HTML diagrams and markdown files beside the chat. HTML only for diagrams, no Mermaid. HTML renders in a sandboxed frame: no network, no same-origin, no access to the app. Newest first.

### Semantic

- [ ] A small fix produces a three-line order (mission, end state, check); a large goal adds assumptions and options. Depth follows risk.
- [ ] Orch proposes and the operator corrects; the operator never faces a blank form.

## Invariant guardrails

- D-110: drafting happens in orch's turns, answering the operator; Approve is the operator's own act.
- The order is not a gate on messages; workers can still message each other before approval (as scouts).
- No judge: nothing scores the order.

## Current state (verify first)

- No order concept exists. Task board fold: `crates/fleetor-core/src/task.rs`; event log and verbs: `crates/fleetor-cli/src/main.rs`, `crates/fleetor-server/src/hub.rs`.
- Existing operator input: `ui/src/components/OperatorComposer.tsx`, `OperatorInbox.tsx`.

## Scope

**In:** schema, verb, file, order panel, Approve, Shelve, the `order` brief section, the worktree viewer.

**Out:** the app shell (WP-44), scout enforcement (WP-43), the review (WP-45).

## Design sketch & open questions

- File format: options for the operator (e.g. TOML, JSON, Markdown with front matter). Recommended default to propose: Markdown with a typed front-matter block, because the operator reads it and machines parse the header.
- Intent edits: written by the app on the operator's behalf, never by orch.

## Session prompt

```
You are S3 of eight parallel launch sessions. Read in full: CLAUDE.md, building.md §1 and §9, docs/roadmap/launch-sessions.md, this doc (docs/roadmap/42-the-order.md), and decisions D-251, D-259, D-110, D-264. Work in your own git worktree and branch; FLEETOR_TEST_ROOT=~/harness/.fleetor-roots/<worktree>.
First checkpoint: publish docs/notes/order-schema.md with 2-3 options and STOP for the operator's pick; other sessions code against it. Edit prompts only inside <!-- section:order -->. Work in checkpoints; finish with the exit checklist.
```

## Session exit checklist

- [ ] Decision file for the schema pick and every default that moved.
- [ ] Verb: both prompts + `VERBS` + clap enum + pinned tests in one commit.
- [ ] This doc: status → landed, "How it landed"; `00-index.md` row updated last.

## How it landed

Landed in #132 (the order, verb, panel, viewer), #135 (gate-2 restyle) and #144 (needs-you items), schema contract first (D-340–D-348). What changed from the plan:

- **No scout switch.** D-361 removed scout mode, so Approve records the approval and broadcasts once to every seat (D-343); it changes no permissions.
- **Draft vs approve.** A draft needs only `check`; Approve needs purpose, end state and check. Orch proposes an end state with `[suggest]`, which the panel offers as "Use this".
- **Amendments carry the whole proposed body**, one pending at a time (a newer one withdraws it); the operator's intent edit after approval is their own amendment, applied at once.
- **Hidden operator CLI** (`fleet order intent`, `fleet order approve`) for S7's scripted runs, debug builds only (D-346).
- **Viewer sandbox.** The spike showed a sandboxed `srcdoc` frame still reaches the network, and a script can navigate the frame past the CSP. The viewer prepends a no-network CSP and runs no scripts (D-347, `docs/notes/viewer-sandbox-notes.md`); S2's diagram rule says so.
- **Brief cost.** About 250 words added across both briefs, mostly orch's order section; not measured with `count.py`.

Open, by owner:

- **S5:** mount `OrderPanel` (via `useOrder`) in the right-panel slot and `WorktreeViewer` in the Chat side slot; until then both live on `?dev=order` and `?dev=viewer`. Shelve calls S5's `fleet_stop`. Pending amendments are `amend:<n>` needs-you items (D-348).
- **S8:** a reopen keeps the approved order (D-441); `order.md` is rewritten when the reopened fleet starts.
- **Unverified:** the panel and viewer against a live fleet in the app's own webview (fixtures and the hub tests only), and the CSP block inside WKWebView rather than Safari.

