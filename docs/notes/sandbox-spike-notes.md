# Worker sandbox spike (D-228, #92)

Measured 2026-12-05 on macOS 27.0.1, Claude Code 2.1.337, codex-cli 0.167.0. Zero model tokens spent. Probe profiles were in the session scratchpad, not the repo.

| Probe | Result |
|---|---|
| `sandbox-exec` present | yes, `/usr/bin/sandbox-exec` |
| `security find-generic-password -s "Claude Code-credentials"`, no sandbox | exit 0 |
| Same, under `(deny file-read* file-write* (subpath "~/Library/Keychains"))` | exit 44, "item could not be found" |
| `claude auth status`, no sandbox | `loggedIn: true` |
| `claude auth status`, under the same profile | `loggedIn: false`, `authMethod: none` |
| `(allow network-outbound (remote tcp "api.anthropic.com:443"))` | profile refused: "host must be * or localhost" |
| Profile allowing only `localhost` outbound, `curl https://api.anthropic.com` | exit 7, blocked |

## Findings

1. **An outer profile around the whole worker cannot tell claude's login read from an attacker's.** The binary's strings show Claude Code reads its credential by running `security find-generic-password`, the same command #92 uses to exfiltrate it. Deny the keychain and the worker logs out.
2. **Seatbelt cannot allowlist hosts.** Network rules take only `*` or `localhost`. A vendor allowlist needs a local filtering proxy, with the profile allowing only `localhost` and the worker's `HTTPS_PROXY` pointed at it.
3. So D-228 as written fails its own reversal condition for Claude Code. The boundary has to wrap the agent's tool commands, not the agent: Claude Code's and codex's own sandboxes do that. Unmeasured: their config on these versions, and what cursor and opencode offer.
