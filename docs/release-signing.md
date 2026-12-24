# Ship a signed and notarized fLeetor DMG

Today `npm run package` signs ad-hoc (`signingIdentity` `"-"` in `src-tauri/tauri.bundle.conf.json`), so Gatekeeper blocks a downloaded DMG until the user removes the quarantine attribute by hand. After this checklist the app and the DMG are signed with your Developer ID and the DMG is notarized, so a downloaded copy opens normally. The build stays Apple Silicon only. You can ship with today's `scripts/package.sh` by running section 5 by hand; section 4 lists what a later PR automates.

## Building on CI

`.github/workflows/package.yml` builds the same ad-hoc DMG as `npm run package`, on GitHub's arm64 `macos-26` runner (D-227). A run takes about six minutes. Start it from the Actions tab, or run:

```bash
gh workflow run package.yml --ref master
```

The run uploads one artifact, `fleetor-dmg`: `fLeetor-<git sha>-arm64.dmg` and a `.sha256` file holding the value `npm run package` printed. The app ships inside the DMG; the workflow does not upload the `.app` directory, because an artifact zip drops its executable bits.

**If no runner picks the job up**, GitHub cancels it after about 15 minutes with "The job was not acquired by Runner of type hosted even after multiple attempts". Dispatch it again later, or build on any Apple Silicon Mac from a clean checkout of the same commit. `npm run package` builds the same app and DMG and prints its sha256 (D-334). The bytes differ between machines, so publish the sha256 of the DMG you ship. Hosted arm64 runners have left jobs unacquired before (D-268).

**The `signed` input is a stub.** With it ticked, the run fails at once: it names any of `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` that are not set as repository secrets, and otherwise says signing is not automated yet. Until the PR in section 4 lands, sign and notarize by hand (section 5). Wiring signing into CI changes `.github/`, so it needs a decision and the `ci-reviewed` label (D-124).

## 1. Account steps

Do these once.

- [ ] Turn on two-factor authentication for your Apple Account.
- [ ] Enroll in the [Apple Developer Program](https://developer.apple.com/programs/enroll/) (99 USD per year, priced locally). An individual enrolls with their legal name. An organization also needs a D-U-N-S Number and a public website on its own domain.
- [ ] Create a certificate signing request. In Keychain Access choose Keychain Access > Certificate Assistant > Request a Certificate from a Certificate Authority. Enter your email and a key name, leave CA Email Address empty, and choose "Saved to disk".
- [ ] In [Certificates, Identifiers & Profiles](https://developer.apple.com/account/resources) click Certificates, then the add button. Choose Developer ID, then "Developer ID Application". Upload the request and download the `.cer` file. Only the Account Holder can do this.
- [ ] Double-click the `.cer` file to install it in the login keychain.
- [ ] Back up the certificate with its private key as a password-protected `.p12` from Keychain Access. Keep it outside the repo.
- [ ] Find the signing identity:

```bash
security find-identity -v -p codesigning
```

  Copy the whole quoted name, `Developer ID Application: <NAME> (<TEAM_ID>)`. The `<TEAM_ID>` in parentheses is your team ID.
- [ ] Create an [app-specific password](https://support.apple.com/en-us/102654) at account.apple.com, under Sign-In and Security.
- [ ] Store it for `notarytool`. Paste the password at the secure prompt.

```bash
xcrun notarytool store-credentials "fleetor-notary" --apple-id "<APPLE_ID>" --team-id "<TEAM_ID>"
```

I recommend this over an App Store Connect API key because you sign on your own Mac, and the keychain profile leaves no key file or password variable to guard.

## 2. What gets signed

| Item | Signed by | Hardened runtime | Secure timestamp |
| --- | --- | --- | --- |
| `fLeetor.app/Contents/MacOS/fleet` (sidecar) | Tauri | required | required |
| `fLeetor.app/Contents/MacOS/fLeetor` | Tauri | required | required |
| `fLeetor.app` | Tauri | required | required |
| `fLeetor-<git sha>-arm64.dmg` | you | not applicable | required |

The app bundle holds no other executable and no `Frameworks` directory.

Tauri signs the `fleet` sidecar itself. In tauri-cli 2.11.4, the version in `package-lock.json`, the bundler signs the sidecar first and the app last, with `--options runtime`. `APPLE_SIGNING_IDENTITY` overrides the `"-"` in the config. Tauri does not pass `--timestamp` to `codesign`, so section 5 checks for the timestamp. The `tauri` crate is 2.11.5 (`src-tauri/Cargo.lock`).

The hardened runtime is already on today: an ad-hoc build shows `flags=0x10002(adhoc,runtime)` on the app and on `fleet`.

**Entitlements: none.** Do not add an entitlements file.

- The app is not sandboxed, so it needs no sandbox entitlements to start `fleet`, the harnesses, `git` or `sandbox-exec`.
- The login check runs Apple's `security` tool, which needs no entitlement on fLeetor (unverified under Developer ID).
- The webview's JIT runs in Apple's own WebKit process, so fLeetor needs no `com.apple.security.cs.allow-jit` (unverified).
- The sources show no camera, microphone or Apple events use by fLeetor itself. Programs run inside a pane are different: see open question 1.
- Never add `com.apple.security.get-task-allow`. It fails notarization.

## 3. Before you build

- [ ] `xcrun --find notarytool` and `xcrun --find stapler` both print a path.
- [ ] `git status` is clean. A dirty tree names the DMG `-dirty`.
- [ ] None of `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_CERTIFICATE` is set. Tauri would otherwise notarize or import on its own.

## 4. Changes for a later PR

`scripts/package.sh`:

1. If `APPLE_SIGNING_IDENTITY` is unset, build the ad-hoc DMG as today.
2. If it is set, require `NOTARY_PROFILE` and a clean tree, and fail before building otherwise.
3. After the existing `codesign --verify --deep --strict "$app"`, fail unless the app and `fleet` each show a Developer ID authority, the `runtime` flag and a `Timestamp`.
4. After `hdiutil create`, sign the DMG, submit it with `--wait`, fail unless the status is `Accepted`, then staple and validate it (commands in section 5).
5. Keep the `sha256` line after stapling, because stapling changes the DMG.

Config:

- `src-tauri/tauri.bundle.conf.json`: no change. `"-"` stays as the fallback and no identity is committed.
- `src-tauri/tauri.conf.json`: no change. Hardened runtime is Tauri's default.

Docs and decisions:

- `docs/developing.md` section 7 and `README.md`: describe the signed release and drop the `xattr` step for it.
- `docs/roadmap/37-install.md`: its recipe notarizes the app and the DMG separately. Replace it with this doc.
- Record a new decision for Developer ID signing, and update `D-190` and `decisions/INDEX.md`.

CI signing is not part of this PR. The workflow's `signed` input is the stub it would replace ("Building on CI").

## 5. Build, notarize, staple, verify

Run from the repo root in one shell.

- [ ] Build with your identity. The build logs that it skips app notarization, which is expected.

```bash
export APPLE_SIGNING_IDENTITY="Developer ID Application: <NAME> (<TEAM_ID>)"
npm run package
app=src-tauri/target/release/bundle/macos/fLeetor.app
dmg="release/fLeetor-$(git rev-parse --short HEAD)-arm64.dmg"
```

- [ ] Check the signatures. Each of the two outputs must show `Authority=Developer ID Application`, `runtime` in `flags`, and a `Timestamp=` line. A `Signed Time=` line instead means there is no secure timestamp: stop.

```bash
codesign --verify --deep --strict --verbose=2 "$app"
codesign -dvv "$app"
codesign -dvv "$app/Contents/MacOS/fleet"
```

- [ ] Sign the DMG.

```bash
codesign --sign "$APPLE_SIGNING_IDENTITY" --timestamp -i dev.fleetor.app.dmg "$dmg"
```

- [ ] Notarize the DMG. This covers the app and `fleet` inside it. Save the `id` it prints and continue only on `status: Accepted`.

```bash
xcrun notarytool submit "$dmg" --keychain-profile "fleetor-notary" --wait
```

- [ ] Read the log, even when accepted, and fix any warnings.

```bash
xcrun notarytool log <SUBMISSION_ID> --keychain-profile "fleetor-notary" release/notary-log.json
```

- [ ] Staple and verify.

```bash
xcrun stapler staple "$dmg"
xcrun stapler validate "$dmg"
spctl -a -vvv -t install "$dmg"
spctl -a -vvv -t open --context context:primary-signature "$dmg"
spctl -a -vvv -t exec "$app"
shasum -a 256 "$dmg"
```

  Each `spctl` command should print `accepted` and `source=Notarized Developer ID` (unverified). Publish this `shasum` value, not the one `npm run package` printed before stapling.

- [ ] Test on a second Mac, or a fresh user account, that never built fLeetor.
  1. Upload the DMG somewhere you control and download it with a browser, so it gets the quarantine attribute.
  2. `xattr -p com.apple.quarantine ~/Downloads/fLeetor-<git sha>-arm64.dmg` prints a value.
  3. Open the DMG, drag fLeetor to Applications, and launch it from Finder. macOS may ask you to confirm a download from the internet. It must not say the app is damaged or from an unidentified developer.
  4. Run `spctl -a -vvv -t exec /Applications/fLeetor.app`.
  5. Log in to a harness, press Start, and check that the panes come up. This path has not been run from a Finder launch (D-191).

Do not run `xattr -d` on the test machine. It hides the failure you are testing for.

## 6. Troubleshooting

`release/notary-log.json` has a `status`, a `statusSummary` and an `issues` list. For each issue read `severity`, `path` (which file) and `message`. If you lost the submission id, run `xcrun notarytool history --keychain-profile "fleetor-notary"`. Fix, rebuild and resubmit.

The three rejections most likely for this build (the ranking is unverified):

1. `The binary is not signed with a valid Developer ID certificate.` `APPLE_SIGNING_IDENTITY` was unset or named another certificate type, so the build is ad-hoc or wrongly signed. Export it again and rebuild.
2. `The signature does not include a secure timestamp.` Check that the Mac can reach `timestamp.apple.com`. If Tauri's signatures lack a timestamp, the PR must re-sign `fleet`, then the app, with `codesign --force --options runtime --timestamp`, before building the DMG.
3. `The executable does not have the hardened runtime enabled.` The named file was signed without `--options runtime`. Check that nothing set `bundle.macOS.hardenedRuntime` to `false`, and that any newly embedded binary is signed.

Other messages are in Apple's [Resolving common notarization issues](https://developer.apple.com/documentation/security/resolving-common-notarization-issues).

## Open questions

1. Do programs run inside a pane need entitlements on fLeetor? macOS can attribute their permission requests to fLeetor. Under the hardened runtime, a pane that uses Apple events (`osascript`) or the microphone may be refused without `com.apple.security.automation.apple-events` or `com.apple.security.device.audio-input` and a matching usage string (unverified). Test both on the signed build. I recommend shipping with none until a test fails.
2. Does `codesign` add a secure timestamp when Tauri omits `--timestamp`? Its man page says the default varies. The check in section 5 settles it on the first build.
3. Is the dragged app accepted on an offline Mac? Only the DMG is stapled, following Apple's guidance to notarize the outermost container. If offline first launch matters, notarize and staple the app before building the DMG.
4. Does a Developer ID build read the harness logins in the keychain without a prompt? Step 5 of the second-machine test answers it (unverified).
5. Should the public DMG still carry version `0.0.0`? D-195 defers versioning to the first signed release.

## Sources

- [Tauri: macOS code signing](https://v2.tauri.app/distribute/sign/macos/)
- [Tauri bundler source, tauri-cli-v2.11.4](https://github.com/tauri-apps/tauri/tree/tauri-cli-v2.11.4/crates)
- [Apple: Notarizing macOS software before distribution](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)
- [Apple: Customizing the notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow)
- [Apple: Packaging Mac software for distribution](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution)
- [Apple: Create Developer ID certificates](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/)
