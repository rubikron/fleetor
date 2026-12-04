# WP-37 — Install and first run

status: landed (slices 1-3; the signed release is a recipe, below) size: M
depends-on: — blocks: —
brief-cost: 0

## Outcome

An operator downloads or builds one DMG, drags FLEETOR to Applications, launches it from Finder and reaches a running fleet through the start gate, with no repo checkout as the working directory and no terminal-launch PATH.

## Performance criteria

### Technical

- [x] `npm run package` builds `FLEETOR.app` with `Contents/MacOS/fleet`, passes `codesign --verify --deep --strict`, and prints the app path, the dmg path and its sha256.
- [x] `sh scripts/smoke-bundle.sh` passes against the built app (D-191).
- [x] `fleet_bin_path_from` finds the exe-sibling `fleet` from `cwd=/` (unit test).
- [x] Orch's PATH carries the login-shell PATH and the opencode, cargo and npm-global rungs; a worker's PATH carries only each harness binary's directory (unit tests, `placement_reads_nothing.rs` green).
- [x] The all-not-installed gate state renders (`gate_seat_row_renders.rs`, mutation-checked).
- [x] README and `docs/developing.md` §7 describe the bundle; no doc tells the operator to run from the repo root (`src-tauri/tests/install.rs`).

### Semantic

- [ ] A Finder-launched app on a machine with a logged-in harness reaches Start with real logins. Not run (D-191).

## Invariant guardrails

- **D-110.** The smoke script sets `FLEETOR_PANE_CMD`, sends nothing and asserts no fleet starts; the launch path gained no start.
- **Tier 1.4.** The login-shell probe and the harness-directory lookup run in `Host::discover`, before spawn; `placement_reads_nothing.rs` lists the probe as a constructor reader.
- **Tier 1.1.** Packaging writes only gitignored `src-tauri/binaries`, `src-tauri/target` and `release/`.
- **Tier 1.7 / D-052.** The worker PATH widening does not touch write roots (D-193).

## Current state (verified 2026-11-30)

- Bundle config: `src-tauri/tauri.conf.json` (product `FLEETOR`, identifier `dev.fleetor.app`), `src-tauri/tauri.bundle.conf.json` (`externalBin`, ad-hoc `signingIdentity`), `scripts/package.sh`, `.github/workflows/package.yml` (manual, unchanged).
- Sidecar lookup: `placement/spawn.rs` `fleet_bin_path_from`; the exe-sibling rung is where Tauri puts the sidecar (measured).
- PATH: `placement/spawn.rs` `augmented_path_from`, `worker_augmented_path_from`, `login_shell_path`; `placement/mod.rs` `Host::discover`, `orch_path`, `worker_path`.
- Every prompt, the testbed seed and the guardrail script are `include_str!`-embedded, so the bundle needed no asset work.
- The hub socket binds only when Start is pressed on the gate (`fleet_launch`).

## Scope

**In:** the bundle, the sidecar, the DMG, Finder PATH for orch, the gate and workers, the smoke script, the docs.

**Out:** CI signing and notarization (D-124: CI changes need the `ci-reviewed` label), Intel and universal builds, a welcome screen, install guidance for a missing harness, auto-update, versioning.

## Design sketch

Decisions: D-190 (bundle), D-191 (smoke), D-192 (login-shell PATH), D-193 (worker PATH), D-194 (first run), D-195 (DMG).

### Signed release recipe (not built)

1. Enrol a Developer ID Application certificate; export it as a `.p12`.
2. CI secrets: `APPLE_CERTIFICATE` (base64 `.p12`), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` (`Developer ID Application: <name> (<team>)`), and for notarization either `APPLE_ID`, `APPLE_PASSWORD` (app-specific) and `APPLE_TEAM_ID`, or `APPLE_API_ISSUER`, `APPLE_API_KEY` and `APPLE_API_KEY_PATH`.
3. In the workflow, import the certificate into a temporary keychain before `npm run package`. Tauri reads `APPLE_SIGNING_IDENTITY` over the config's `"-"` and notarizes when the notarization variables are set (the current build logs that it skips for lack of them).
4. Sign the sidecar with the hardened runtime and staple: Tauri signs `Contents/MacOS/fleet` as it does today; after notarization run `xcrun stapler staple` on the app, then build the DMG so it holds the stapled app, and `xcrun notarytool submit` the DMG too.
5. Gate the signing step on the secrets existing so a fork still builds the ad-hoc artifact. Changing the workflow needs the `ci-reviewed` label (D-124). Unmeasured: all of this, since no certificate was available.

## How it landed

Slice 1 (bundle and smoke): the bundle already built; it was renamed, ad-hoc signed and given a script check. The smoke script could not assert the socket and `fleet roster` because the socket needs a Start press (D-191). Slice 2: login-shell probe, extra static rungs, worker harness directories. Slice 3: hdiutil DMG (Tauri's dmg target failed headless, D-195), the all-not-installed render test, the docs. Slice 4 was deferred to the recipe above. Four vendor-tier tests (`codex_trust_gate`, three in `vendor_binary_tier`) fail identically on master and were left alone.
