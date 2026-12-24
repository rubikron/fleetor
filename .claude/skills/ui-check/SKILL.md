---
name: ui-check
description: Verify a fLeetor UI change against the spec before you push or ask for review. Use whenever a change touches ui/src (components, styles, tokens), the screenshot harness, or a screen in docs/notes/design/prototype.html, and before writing the PR description for one.
---

Follow `docs/ui-testing.md` (D-308). In short:

1. **Find the states.** Open the spec, `docs/notes/design/prototype.html` (`?s=<screen>&st=<state>&theme=dark|light`). List every state of each screen you touched, plus:
   - data size: empty, one, many, long text;
   - time: loading, done, error;
   - window: narrowest widths, panels hidden;
   - zoom, keyboard (Tab, Esc, an ink focus border), both themes, reduced motion.
2. **Layer 1.** Run `npm run build`, then `cargo test` in `src-tauri`, then clippy and fmt. The render tests and `ui_tokens.rs` read the CSS: a raw colour or a retired token name fails.
3. **Layer 2.** Run `scripts/ui-shots.sh` on master and on your branch for those views, in both themes. Then run `scripts/ui-diff.py before after`.
   - Add a shim view or query for any state the harness can't show yet.
   - Name every difference you didn't intend.
4. **Layer 3**, when the state depends on the real code path:
   - Run `scripts/real-app.sh start --fleet`.
   - Drive it with pane scripts in `tests/fake-pane/scripts/<pane>.sh` (fleet verbs only run inside a pane), and with `FLEETOR_PANE=operator FLEET_SOCKET=<root>/_shell/fleet.sock target/debug/fleet order intent|approve` for operator acts (D-346).
   - Look with `app_screenshot` on `dev.fleetor.app`. Ask the operator for that grant once, at the start.
   - Never type into a terminal pane in the background.
   - Finish with `scripts/real-app.sh stop`.
5. **Look closely before you ask for review.** Shoot at `SHOT_SCALE=2`, cut tiles with `scripts/ui-tiles.py`, and compare each tile with the spec's: alignment, balanced padding, one control height per row, a clear border or gap between elements that do different things. S1's review does this with `docs/notes/design/review-brief.md`.
6. **Write the PR:**
   - a table of state | spec screen › state | layer (code, shots, real, fixture only) | screenshot;
   - before and after in dark and light, uploaded to your session's screens branch;
   - the unverified states, one line each;
   - a request for S1's design review.

Rules from the spec:
- colour only from tokens;
- the accent only on the main action, send, the active tab, the wordmark and progress;
- needs-you always in words;
- no highlight bars or washes;
- one control height per row;
- harness names are Claude Code, codex and opencode.

Never open Safari; use `open -a "Brave Browser"` for pages, and headless Chrome for shots. Never use `~/.fleetor` in a test. Never edit permission settings; if a command keeps prompting, name it to the operator.
