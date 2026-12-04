# Test mode — a webview data store per state root (WP-39, D-220)

Measured 2026-12-01 on **macOS 27.0.1 (26A434), Tauri 2.11.5, wry 0.55.1**, with
`examples/test-mode-webview/` (a standalone Tauri app: one hidden window loads a page at
`tauri://localhost`, reads `localStorage["probe"]`, writes a new value, and reports by
navigating to a `spike://` URL the Rust side intercepts). Each row is a separate process,
run in this order.

| Run | Builder option | Wrote | Read before writing |
|---|---|---|---|
| 1 | `data_store_identifier("alpha")` | `a` | `null` |
| 2 | `data_store_identifier("beta")` | `b` | `null` |
| 3 | `data_store_identifier("alpha")` | `a2` | `a` |
| 4 | none (default store) | `d` | `null` |
| 5 | none | `d2` | `d` |
| 6 | `data_directory(<scratch dir>)` | `x` | `d2` |

## Findings

1. **`data_store_identifier` isolates `localStorage`, and the store persists across
   restarts.** Two identifiers never see each other's values, and neither sees the
   default store's (runs 1–5).
2. **`data_directory` is ignored on macOS.** Run 6 read the default store's value.
3. **WebKit keys the default store by executable name, not by the bundle identifier.**
   Stores land in `~/Library/WebKit/<executable>/` (`fleetor-shell` for the debug
   binary). An identified store is `WebsiteDataStore/<the 16 bytes as a UUID>/` beneath
   it. Two instances of the same binary therefore share the default store whatever their
   `identifier`, which is why test mode needs its own store.
4. **A store lives outside the test root.** `rm -rf $FLEETOR_TEST_ROOT` leaves
   `~/Library/WebKit/fleetor-shell/WebsiteDataStore/<uuid>/` behind, as `rm -rf ~/.fleetor`
   leaves the default store today. A tester that makes many roots accumulates one small
   directory per root.

## What was built

`tauri.conf.json`'s window has `"create": false`. `lib.rs` builds it in `setup` with
`WebviewWindowBuilder::from_config`, so outside test mode the window is the same as before.
Under `FLEETOR_TEST_ROOT` the builder also gets `data_store_identifier`, 16 bytes hashed
(FNV-1a, two seeds) from the root path, so the same root gets the same store on every
launch. The localStorage-prefix fallback was not needed, and the webview is never told it
is in test mode.

`data_store_identifier` needs macOS 14 or later.
