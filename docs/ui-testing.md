# Verifying a UI change

Every UI change is checked against the approved spec, `docs/notes/design/prototype.html`, state by state and in both themes. The PR says which layer verified each state (D-308). This page is the protocol; `.claude/skills/ui-check` is the same protocol for an agent.

## 1. The three layers

Run them cheapest first. Layers 1 and 2 need no window and no permission; layer 3 needs one grant.

| Layer | What it proves | How |
|---|---|---|
| 1. Code | It builds, the render tests pass, colours come from tokens | `npm run build`; `cargo test` in `src-tauri` (the render tests assert `styles.css` text, and `ui_tokens.rs` rejects raw colours and retired token names) |
| 2. Headless shots | Each state looks like the spec, in dark and light | `scripts/ui-shots.sh <dir> <views>` against fixtures, then `scripts/ui-diff.py <before> <after>` against master |
| 3. Real app | The state is reached by the real code path, in WKWebView | `scripts/real-app.sh start`, scripted panes, `app_screenshot` |

A state shown only through a fixture is "fixture only" in the PR, never "verified". A fixture proves layout and copy; it doesn't prove the real path reaches that state.

## 2. Which states

Take the states from the spec's State bar for the screen you changed, then add these:

- **Data size:** empty, one item, many items, a long title or path (truncates with an ellipsis, never wraps a row out of line).
- **Time:** loading or checking, done, error with the failing action named.
- **Window:** the narrowest width each column allows, the sidebar and right panel hidden, the bottom strip folded.
- **Zoom:** Cmd+ and Cmd− (type is rem against an 18 px root).
- **Keyboard:** Tab order, Esc, focus shown as an ink border (#163).
- **Themes:** dark and light, plus the theme switch's morph.
- **Reduced motion:** durations collapse to zero.

And the spec's rules:
- colour only from tokens;
- the accent only on the main action, send, the active tab, the wordmark and progress;
- needs-you always carries words;
- no highlight bars or tinted washes;
- controls in one row share a height;
- harness names are Claude Code, codex and opencode.

## 3. Layer 2: headless shots

```sh
scripts/ui-shots.sh /tmp/before review review-land     # on master
scripts/ui-shots.sh /tmp/after  review review-land     # on your branch
scripts/ui-diff.py /tmp/before /tmp/after              # changed pixels and the box they sit in
```

- A new state needs a view or a query in `scripts/ui-shots/shim.js` and its data in `gen-fixtures.ts`. Add them in the same PR.
- The shim fixes the clock and the time zone and hides text carets. Chrome finishes compositing before each shot. So two runs of the same code diff to zero.
- A one-shade difference over a few pixels is colour rounding.
- Anything else is a change you must name in the PR.

## 4. Layer 3: the real app

```sh
scripts/real-app.sh start --fleet          # builds a debug bundle, fresh test root, starts orch + 3 on a sample repo
scripts/real-app.sh start --no-build       # relaunch the last bundle, at the first screen
scripts/real-app.sh stop                   # stops only what start launched

# operator acts, from your shell (debug builds only, D-346):
export FLEET_SOCKET=~/harness/.fleetor-roots/<worktree>-real/_shell/fleet.sock FLEETOR_PANE=operator
target/debug/fleet order intent --purpose "…" --end-state "…"
target/debug/fleet order approve --draft 1
```

With `--fleet`, orch's pane script drafts the sample order, so the Order screen has content with no click. Intent and approve then bring up the running screen.

- **Test root:** it lives in `~/harness/.fleetor-roots/<worktree>-real`, never `~/.fleetor`. Start makes a fresh one each time unless you pass `--keep`.
- **Panes:** they run `tests/fake-pane/scripted-pane.sh`. When a pane starts, it runs `tests/fake-pane/scripts/<pane>.sh` if that file exists, then echoes like the plain fake pane. Fleet verbs must run inside a pane, because the hub refuses them from any other process (#94).
  - To draft an order, put `fleet order draft …` in `orch.sh`.
  - To raise a permission prompt or a needs-you item, put its command in that worker's script.
  - Pass `--scripts <dir>` to use your own set.
- **Operator acts:** intent, approve, accept, reject and shelve go through the debug build's hidden operator subcommands (D-346). Never type them into a pane.
- **Looking and clicking:** use `app_screenshot` and `app_click` by `element_index`, in the background, on bundle id `dev.fleetor.app`.
- **Typing:** never type into a terminal pane in the background. xterm drops characters. Use a pane script instead.

## 5. What the PR carries

- A table: state | spec reference (screen › state) | layer (code, shots, real, fixture only) | screenshot.
- Before and after for every changed view, in dark and light. Images go on your session's screens branch, never in master.
- The `ui-diff` summary for views you didn't mean to change.
- What you didn't verify and why, in one line each.
- A review from the design owner (S1) before merge, for any change to a spec'd screen.

## 6. Permissions, so nothing stalls

| Step | Needs | Avoid the stall by |
|---|---|---|
| Layers 1 and 2 | shell only | nothing to grant |
| Layer 3, looking and clicking | the operator grants computer use for `dev.fleetor.app` | asking once, at the start of the session, naming the app and why |
| Opening a page for the operator | Brave | `open -a "Brave Browser" <file>`; never Safari or a bare `open` |
| Shots of a page | headless Chrome | `ui-shots.sh` already uses it |
| Fleet verbs | a pane | pane scripts (#94) |
| Operator acts | the debug build | D-346's hidden subcommands |
| Claude Code prompts for these commands | the operator's allowlist | the operator adds the commands below with `/permissions` (or runs `/fewer-permission-prompts`); agents never edit permission settings themselves |

Commands worth allowing: `scripts/ui-shots.sh`, `scripts/ui-diff.py`, `scripts/real-app.sh`, `npm run build`, `cargo test`, `cargo clippy`, `cargo fmt --check`, `gh pr view`, `gh pr checks`.

Stop only the processes you started. `real-app.sh stop` reads the pid it wrote.

## 7. The design review

S1 reviews every UI PR for a spec'd screen at the level of small details: small infractions, balance, and clear separation between elements that do different things. Owners can run the same pass on their own work before asking.

```sh
SHOT_SCALE=2 scripts/ui-shots.sh /tmp/impl review review-land     # 3000x2000 shots of the PR's states
scripts/ui-tiles.py /tmp/impl /tmp/impl-tiles                     # 6 overlapping tiles per shot
# the spec at the same scale: headless Chrome with --force-device-scale-factor=2 on
#   docs/notes/design/prototype.html?s=<screen>&st=<state>&theme=<dark|light>, then ui-tiles.py
```

- **One reviewer agent per screen.** Each gets [`notes/design/review-brief.md`](./notes/design/review-brief.md), the folders, the mapping from each shot to its spec state, the PR's scope and the owner's declared departures.
- **The agent reads the full shot, then every tile,** against the spec's, and returns findings as must-fix, should-fix or nit, each with the tile it was seen in.
- **The reviewer checks each must-fix against the tile** before passing it on. A subagent's finding is a lead, not a fact.
- **The owner gets one list,** most severe first, and answers each item: fixed, or why not.

