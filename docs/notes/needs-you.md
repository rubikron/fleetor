# Needs-you items (launch contract 2, owner S5)

A needs-you item is something waiting on the operator. The overview's needs-you strip shows every open item and nothing else (D-254). Producers raise items; only the operator resolves them. Raising or resolving an item never sends anything to an agent (D-110): a message for orch becomes a pre-filled draft in the orch composer, sent only when the operator presses Send.

## The item

```ts
interface NeedsYouItem {
  key: string;                 // stable identity: raising the same key again updates the open item
  kind: "trigger" | "limit" | "pane" | "prompt";
  seat: PaneId | null;         // the seat it concerns; null when fleet-wide (a spend limit)
  text: string;                // one line: what happened
  ask: string | null;          // the decision asked, when it is not obvious from the choices
  choices: Choice[];           // empty means one implicit "Got it"
  link: Link | null;           // where the operator drills in for context
  raised_ms: number;
  source: "derived" | "logged";
}

interface Choice {
  id: string;                  // what the producer receives on resolve
  label: string;               // button text, e.g. "Raise to $60"
  draft?: string;              // pre-filled into the orch composer when picked; never sent by the app
}

type Link =
  | { to: "terminal"; seat: PaneId }
  | { to: "task"; number: number }
  | { to: "order"; section?: string }
  | { to: "review" };
```

The Rust struct mirrors this with serde (`snake_case`, `kind` and `link.to` as tags), without `source`: everything it sends is logged.

## Kinds and keys

| kind | producer | key | source |
|---|---|---|---|
| `pane` | S5, from `fleet_attention` | `pane:<seat>` | derived: open while the seat is rate-limited, waiting for permission (D-453), errored or exited |
| `prompt` | S5, from the message log | `prompt:<seq>` | derived: a seat wrote to the operator and the operator has not written to that seat since |
| `trigger` | S3 | `amend:<n>`, `assumption:<id>` | logged |
| `trigger` | S2 | `kill:<task>`, `seat:<pane>` | logged |
| `limit` | S4 | `limit:spend`, `limit:time`, `limit:attempts:<block>` | logged |
| `limit` | S5, from `fleet_plan_usage` | `plan:<harness>` | derived: open while the harness reports its plan limit reached (D-385) |

A new producer picks a key prefix not in this table and adds a row in its PR.

A TUI waiting on a permission dialog is not a `prompt` item: its detection is unbuilt (D-176), which is why orch's terminal stays on screen.

## Logged items

Logged items live in `needs-you.jsonl` beside `attention.jsonl` in the live run's directory, so they are archived with the run and S6's review can read every intervention. One JSON object per line:

```json
{"event":"raised","at":1735000000000,"item":{...NeedsYouItem}}
{"event":"resolved","at":1735000000500,"key":"limit:spend","choice":"raise-60","note":null}
{"event":"withdrawn","at":1735000000900,"key":"amend:3"}
```

`withdrawn` is the producer saying the condition went away without the operator (orch dropped the amendment). An item is open from its last `raised` until a `resolved` or `withdrawn` for its key.

### Producer API (Rust)

The item type is `fleetor_core::needs_you::Item`, shared by both sides.

App side (`src-tauri/src/needs_you.rs`), for producers in the shell such as S4's limits:

```rust
needs_you::raise(item: Item) -> Result<(), String>
needs_you::withdraw(key: &str) -> Result<(), String>
needs_you::on_resolved(prefix: &'static str, handler: fn(&Resolution))
```

Hub side (`fleetor-server`), for producers inside a verb handler such as S2's `kill:` and S3's `amend:`: send `AppCommand::RaiseNeedsYou { item }` or `AppCommand::WithdrawNeedsYou { key }`; the app answers by calling `raise` or `withdraw`. The hub crate cannot call the app crate, which is why this goes through `AppCommand` like `Deliver` does.

- `raise` writes the line, then emits the `needs-you` event (the log records outcomes, Tier 1.6). Raising an open key replaces its text and choices without a second item.
- `on_resolved` registers a handler for a key prefix (`"limit:"`). The handler applies the effect: S4 raises the cap, S3 accepts the amendment. Register at startup. A prefix with no handler is acknowledge-only.
- Agents have no verb that raises an item directly; items come from conditions a producer detects.

### Operator side

- Tauri command `needs_you_resolve(key, choice, note)`: writes `resolved`, emits `needs-you`, calls the producer's handler. If the choice has a `draft`, the UI puts it in the orch composer.
- Tauri command `needs_you_open()`: the open logged items, for the first paint.
- Event `needs-you`: the full open list after every change.

## Derived items

Derived items are computed in the UI and never written: `pane` items come from the attention poll, `prompt` items from the message log. They clear when their condition does. Their actions are fixed: `pane` offers Open terminal (and Restart when exited); `prompt` offers Reply, which targets the composer at that seat.

## Rendering

The strip lists logged items newest first, then prompts newest first, then pane items (derived items carry no time). The live run's row in the rail counts every open item. Only needs-you uses colour and motion (D-258): coral edge and kind label; the newest item's dot pulses three times, then holds. With nothing open the strip is one quiet line, "Nothing is waiting on you."
