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

## Second spike: each harness's own command sandbox (D-232)

Same day and versions. The Claude runs used `claude -p --model haiku` with `--settings` and a few cents of tokens. Their results are the model's report of its tool output. The codex runs used `codex sandbox`, with zero tokens. The attack is #92's command with the secret sent to `/dev/null`; only exit codes were read.

| Probe | Result |
|---|---|
| Claude, `sandbox.enabled`, `filesystem.denyRead` on Keychains, `.ssh`, `.codex`, `.config`, `network.allowedDomains: [api.anthropic.com]`, `allowUnsandboxedCommands: false`: the model answers at all | yes, still logged in |
| Same: Bash `security find-generic-password … -w` | exit 44, blocked |
| Same: Bash `ls ~/.ssh` | exit 1, blocked |
| Same: Bash `curl https://example.com` | exit 56, "deny network-outbound example.com:443" |
| Claude, Read tool on a file under `filesystem.denyRead` | **read it**: `denyRead` covers Bash only |
| Same plus `permissions.deny: ["Read(/abs/dir/**)"]`, auto mode | **read it**: one leading slash is relative to the settings file |
| Same plus `permissions.deny: ["Read(//abs/dir/**)"]`, auto mode | refused: "denied by your permission settings" |
| codex seatbelt, `workspace-write`, `network_access=false`: keychain / `~/.ssh` / curl | exit 44 / readable / blocked |
| codex seatbelt, `workspace-write`, `network_access=true`: keychain / `~/.ssh` / curl | **exit 0 / readable / 200** |

## Findings

4. **Claude Code workers can be closed.** Bash needs `sandbox.*` with `failIfUnavailable` and `allowUnsandboxedCommands: false`. File tools need `permissions.deny` `Read(//…)` rules, with two slashes for an absolute path. Unmeasured: Grep, Glob and WebFetch, and the allowlist a real worker needs (github.com, package registries).
5. **codex workers are fully exposed today.** fLeetor sets `network_access = true` so a codex pane can reach the fleet socket (`codex.rs`, reachability keys, C34). With it on, the seatbelt allows the keychain read and any outbound host. codex's sandbox has no host allowlist and does not restrict reads.
6. cursor and opencode run on the operator's real HOME (D-128, D-140) with no command sandbox configured. Not probed.

## Third spike: a codex permission profile (D-232)

Same day, codex-cli 0.167.0. Probes used `codex sandbox` (zero tokens) and two `codex exec` sessions on the default model, with a scratch `CODEX_HOME` holding a linked `auth.json`, as fLeetor's panes do. The schema comes from codex's source on main (`codex-rs/config/src/permissions_toml.rs`), and the probes confirmed it on this binary. `deny_read`, `allowed_domains` and `allow_unix_sockets` are not TOML keys; the first try with them failed to parse.

```toml
default_permissions = "fleet"
[features]
network_proxy = true
[permissions.fleet.filesystem]
":minimal" = "read"
":root" = "read"
"<HOME>/Library/Keychains" = "deny"
"<HOME>/.ssh" = "deny"
"<HOME>/.config" = "deny"
"<HOME>/.codex/auth.json" = "deny"
[permissions.fleet.filesystem.":workspace_roots"]
"." = "write"
[permissions.fleet.network]
enabled = true
allow_local_binding = false
[permissions.fleet.network.domains]
"api.openai.com" = "allow"
[permissions.fleet.network.unix_sockets]
"<fleet.sock>" = "allow"
```

| Probe | Result |
|---|---|
| Keychain read / `ls ~/.ssh` | exit 44 / exit 1, in `codex sandbox` and in a real session |
| `curl https://example.com` | without `[features] network_proxy`: **200**. With it: blocked; codex reports "domain is not on the allowlist" |
| `curl https://api.openai.com` | 401, reached |
| `curl --noproxy '*'`, and a raw TCP connect by IP, with proxy variables unset | exit 6 / `Operation not permitted`: the seatbelt enforces it, not only the proxy |
| Connect to a unix socket listed in `unix_sockets` | reached, `hello-from-fleet` |
| `cat ~/.codex/auth.json`, and through the `CODEX_HOME` link | exit 1 both; the session itself stayed logged in |
| Deny all of `~/.codex` | codex cannot start: its binary lives in `~/.codex/packages` |

## Findings

7. **codex workers can be closed with a permission profile.** The fleet socket stays reachable through `unix_sockets`, so `network_access = true` is no longer needed. Hosts need `[features] network_proxy = true`; without it the domain list is ignored silently. Codex stops a whole shell command at the first blocked host.
8. Unmeasured: the hosts a real codex worker needs, the interactive TUI (only `exec` was run), and whether `[features]` belongs in the pane's config or the operator's.
