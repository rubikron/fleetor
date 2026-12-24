# Browser access inside the worker sandbox (D-263)

**Version-stamped: Claude Code 2.1.358, codex-cli 0.167.0, Google Chrome (system install), macOS 27.** Measured 2026-12-23.

The question: can a worker drive a browser from inside its harness's own sandbox (D-232, D-239), so a browser tool could be offered without widening the fence?

**No, for all three.** Headless Chrome does not start inside any of the sandboxes fLeetor runs workers in. A browser MCP server would run outside the sandbox on every harness, so it is not contained either. Per D-263's reverse condition, only the per-run host allow-list ships.

| Arm | Command | Result |
|---|---|---|
| control, no sandbox | `Chrome --headless=new --screenshot=… http://127.0.0.1:8765/` | screenshot written |
| codex `sandbox`, default (read-only) | same | exit 134, nothing written (a plain `touch` is refused too) |
| codex `sandbox`, `workspace-write` + network | same, with and without `--no-sandbox --disable-gpu` | exit 134 both times; in the same sandbox `touch` succeeds and `curl` to localhost returns 200 |
| fLeetor's opencode profile shape (`allow default`, writes to cwd/tmp, `deny network*`) via `sandbox-exec` | same, for `file://` and `http://127.0.0.1` | exit 21, nothing written |
| Claude Code sandbox (`sandbox.enabled`, network allowed to 127.0.0.1, one live haiku turn running the command through Bash) | same | `EXIT=21`, nothing written |

Files and localhost are reachable inside codex's sandbox and Chrome still aborts, so the block is what the sandbox denies Chrome's own process model, not the files or the network.

## What ships instead

The first screen's "change" sheet adds hosts per run (docs sites, localhost, github.com), on top of D-233's defaults, so workers can fetch what they need with their shell tools.

## What would reverse this

A headless browser that starts under a seatbelt profile (for example a build without multi-process IPC), or a harness that sandboxes MCP servers. Re-run these arms against it.
