# Order schema (WP-42, launch contract 1)

status: **picked 2026-12-23 (D-340–D-344); the operator's page added 2026-12-29 (D-503).** Consumers (S4, S5, S6, S7) code against this page; changes after now are announced in S3's PR description. Rendered examples and the panel mockups: [wp-42-mockup.html](wp-42-mockup.html).

## Settled

- **The event log is the record.** Every write is a `FleetEvent` in the run's `_shell/state.db`; the order is a fold of those events, like the task board. `_shell/order.md` is regenerated after every write for agents to read, and is archived into `runs/<id>/` with the run. Editing `order.md` by hand changes nothing.
- **Verb:** `fleet order draft <path>` replaces the whole draft (before approval), `fleet order amend --seats <s,…> <path>` proposes a numbered amendment (after approval), `fleet order show` prints the current order. No agent can approve. Hidden `fleet order intent` and `fleet order approve` exist for a scripted operator in debug builds only (D-346).
- **Operator-only acts** (Tauri commands, recorded as `Operator`): edit the page, take orch's suggested end state, Approve, Accept / Reject an amendment, Shelve. The hub refuses these from any pane.
- **Approve** names the draft number it approves; the hub refuses if a newer draft exists. It records `OrderApproved { draft }`, and the UI then broadcasts one operator message to every seat.
- **Amendments** are numbered by the hub, name the seats they affect, and stay `pending` until the operator accepts or rejects. An accepted amendment becomes the order's body; the approved draft stays in the log.
- **Shelve** records `OrderShelved`, then stops the fleet through the existing teardown; the run archives as shelved.

## Fields

Approve needs `purpose`, `end_state` and `check` (the three-line order). A draft needs only `check`: purpose and end state are the operator's, so orch's draft may omit `[intent]`, or repeat it unchanged (as `fleet order show` prints it), and is refused if it changes it. The operator's own page needs no check until Approve (D-503). Orch proposes an end state with `[suggest] end_state = "…"`. Everything else is optional; depth follows risk.

| Field | Shape | Written by | Read by |
|---|---|---|---|
| `intent.purpose` | prose | operator (seeded from the Start goal) | all |
| `intent.end_state` | prose; orch suggests via `suggest.end_state`, the operator accepts | operator | S6 |
| `check` | command or prose that proves the end state | orch | S6, S7 |
| `situation` | prose, incl. scout findings | orch | — |
| `assumptions[]` | `{ text, check? }` | orch | S5 (an assumption that broke raises needs-you) |
| `approach` | prose, plus optional `options[]` `{ text, chosen }` | orch | — |
| `blocks[]` | `{ outcome, check?, kill? }`, mirrors `fleet task post`; owner lives on the board (D-259) | orch | S6 |
| `workers[]` | `{ run, why? }`, `run` as `codex/gpt-5`; workers already running come first (D-507) | orch | Approve starts the rest |
| `predicted` | prose: what is true if the approach is right (D-259) | orch | S6 |
| `limits` | `{ spend_usd?, time_min?, attempts? }` | orch proposes, approval accepts | S4 enforces |
| `triggers[]` | prose: what needs the operator | orch | S5 needs-you |
| `standing_orders[]` | `{ text, check? }`, from the project's store | app (S6) | all |
| `amendments[]` | `{ n, seats[], note, status }` | hub numbers, orch writes note | S5, S6 |

The operator can change every field but the standing orders and amendments, on the page below.

Blocks stay text in the order. The hub never creates board tasks from them (the board is for visibility, per S2).

## The page (D-503)

What the operator reads and edits is the same order as one Markdown page, written by `order_page::to_page` and read back by `parse_page` in `fleetor-core`. Agents never see it: they keep the syntax below.

```markdown
# Let analysts take report data into a spreadsheet.

## Done when

Every report table has Export CSV.

## Check

`npm test -- reports/export`

## Situation

## Assumptions

- All seven reports render through ReportTable.
  - Check: `rg -l '<table' src/reports`

## Approach

Build the CSV in the browser.

- [x] papaparse
- [ ] a server endpoint

## Blocks

1. ReportTable exposes its visible rows.
   - Check: `npm test -- ReportTable`
   - Kill: two failed attempts

## Workers

1. claude-code/opus
2. codex/gpt-5
   - Why: the CSV writer is well-defined work

## Predicted result

## Limits

- Spend: $25
- Time: 90 min
- Attempts: 3 per block

## What needs you

- An assumption's check fails.
```

- **Every section is always there,** empty or not. A missing or unknown `##` heading is refused by name, so no text slides into the section above it.
- **It is exact.** Reading a written page gives back every field, character for character. A line of a value that would read as structure (`- x`, `Check: x`, `## x`) carries one backslash on the page and loses it when read.
- **A check is code:** a code span, or a fenced block when it has several lines. Typed without backticks it reads the same.
- **Options** are the task lines that end the approach; ticked means chosen.
- **Limits** take `$25` or `$1,500`, `90 min` or `2 h`, and `3 per block`. A blank one is not set, and after approval keeps its value (D-367).
- **Not on the page:** orch's suggested end state, shown above it with Use this, and the standing orders, shown below it. An edit leaves both alone.
- **`OrderView.page` and `.revision`** carry the page and the log's number for the newest order event. `Edit { revision, text }` names the one it started from.
- **orch reads before it writes:** see D-503.

## Syntax options

1. **Markdown with a typed header** (picked, D-340). A TOML block between `+++` lines holds every structured field; the body holds prose under fixed headings (`## Situation`, `## Approach`, `## Predicted result`). Machines parse the header strictly; prose stays prose. Adds the `toml` crate.
2. **All Markdown, fixed headings.** Every field is a heading; list items carry structure by convention (`- text — check: \`cmd\``). Reads exactly as it renders, but validation of bullets is fuzzy and errors are harder to report. Adds a Markdown parser crate or a hand-written splitter.
3. **One TOML document.** Strictest single parser; prose becomes multi-line strings, which agents escape poorly and the operator reads less easily with `cat`. Adds the `toml` crate.

The rendered panel looks the same under all three; the choice is what orch writes, what `order.md` looks like, and what consumers parse.
