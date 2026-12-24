# Order schema (WP-42, launch contract 1)

status: **picked 2026-12-23 (D-340–D-344).** Consumers (S4, S5, S6, S7) code against this page; changes after now are announced in S3's PR description. Rendered examples and the panel mockups: [wp-42-mockup.html](wp-42-mockup.html).

## Settled

- **The event log is the record.** Every write is a `FleetEvent` in the run's `_shell/state.db`; the order is a fold of those events, like the task board. `_shell/order.md` is regenerated after every write for agents to read, and is archived into `runs/<id>/` with the run. Editing `order.md` by hand changes nothing.
- **Verb:** `fleet order draft <path>` replaces the whole draft (before approval), `fleet order amend --seats <s,…> <path>` proposes a numbered amendment (after approval), `fleet order show` prints the current order. No agent can approve. Hidden `fleet order intent` and `fleet order approve` exist for a scripted operator in debug builds only (D-346).
- **Operator-only acts** (Tauri commands, recorded as `Operator`): edit intent, Approve, Accept / Reject an amendment, Shelve. The hub refuses these from any pane.
- **Approve** names the draft number it approves; the hub refuses if a newer draft exists. It records `OrderApproved { draft }`, and the UI then broadcasts one operator message to every seat.
- **Amendments** are numbered by the hub, name the seats they affect, and stay `pending` until the operator accepts or rejects. An accepted amendment becomes the order's body; the approved draft stays in the log.
- **Shelve** records `OrderShelved`, then stops the fleet through the existing teardown; the run archives as shelved.

## Fields

Approve needs `purpose`, `end_state` and `check` (the three-line order). A draft needs only `check`: purpose and end state are the operator's, so orch's draft may omit `[intent]`, or repeat it unchanged (as `fleet order show` prints it), and is refused if it changes it. Orch proposes an end state with `[suggest] end_state = "…"`. Everything else is optional; depth follows risk.

| Field | Shape | Written by | Read by |
|---|---|---|---|
| `intent.purpose` | prose | operator (seeded from the Start goal) | all |
| `intent.end_state` | prose; orch suggests via `suggest.end_state`, the operator accepts | operator | S6 |
| `check` | command or prose that proves the end state | orch | S6, S7 |
| `situation` | prose, incl. scout findings | orch | — |
| `assumptions[]` | `{ text, check? }` | orch | S5 (an assumption that broke raises needs-you) |
| `approach` | prose, plus optional `options[]` `{ text, chosen }` | orch | — |
| `blocks[]` | `{ outcome, check?, kill? }`, mirrors `fleet task post`; owner lives on the board (D-259) | orch | S6 |
| `predicted` | prose: what is true if the approach is right (D-259) | orch | S6 |
| `limits` | `{ spend_usd?, time_min?, attempts? }` | orch proposes, approval accepts | S4 enforces |
| `triggers[]` | prose: what needs the operator | orch | S5 needs-you |
| `standing_orders[]` | `{ text, check? }`, from the project's store | app (S6) | all |
| `amendments[]` | `{ n, seats[], note, status }` | hub numbers, orch writes note | S5, S6 |

Blocks stay text in the order. The hub never creates board tasks from them (the board is for visibility, per S2).

## Syntax options

1. **Markdown with a typed header** (picked, D-340). A TOML block between `+++` lines holds every structured field; the body holds prose under fixed headings (`## Situation`, `## Approach`, `## Predicted result`). Machines parse the header strictly; prose stays prose. Adds the `toml` crate.
2. **All Markdown, fixed headings.** Every field is a heading; list items carry structure by convention (`- text — check: \`cmd\``). Reads exactly as it renders, but validation of bullets is fuzzy and errors are harder to report. Adds a Markdown parser crate or a hand-written splitter.
3. **One TOML document.** Strictest single parser; prose becomes multi-line strings, which agents escape poorly and the operator reads less easily with `cat`. Adds the `toml` crate.

The rendered panel looks the same under all three; the choice is what orch writes, what `order.md` looks like, and what consumers parse.
