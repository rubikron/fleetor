# Worktree viewer: does a sandboxed frame keep agent HTML off the network? (WP-42, D-264, D-347)

Measured 2026-12-23, Safari 27.0.1 (WebKit, the engine under Tauri's WKWebView) on macOS 27.0.1. Not yet re-measured inside the app's own webview.

**Setup.** A page served from `127.0.0.1` renders agent HTML in `<iframe sandbox="allow-scripts" srcdoc="…">`. The agent HTML loads an external image, stylesheet and script, calls `fetch`, opens a WebSocket, reads `parent.document` and `localStorage`, and sets `top.location`. Each result is posted to the parent, which reports it to the test server; the server log also shows every request that reached it.

| | `sandbox="allow-scripts"` only | plus `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:">` first in `srcdoc` |
|---|---|---|
| external img, css, script | reached the server | blocked, no request |
| `fetch` | request reached the server (response unreadable) | blocked, no request |
| WebSocket | connected | `SecurityError` |
| inline script | ran | ran |
| `parent.document`, `localStorage`, `top.location` | blocked | blocked |

**Finding.** The sandbox alone isolates the frame from the app (no same-origin, no storage, no navigation) but **does not stop network requests**. The CSP meta tag, prepended by the viewer before the agent's HTML, is what makes "no network" true. Agent HTML cannot remove it: a later, looser policy cannot relax an earlier one.

## Navigation (measured 2026-12-23, headless Chrome, not WebKit)

With `allow-scripts` and the CSP tag, `location.href = "http://127.0.0.1:…/leak"` inside the frame **still sent the request**: CSP `default-src` does not govern navigation. With `sandbox=""` (no scripts), neither a script navigation nor `<meta http-equiv="refresh">` sent anything.

**Build rule (D-347).** The viewer renders with `sandbox=""`, prepends `default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:` as the first bytes of `srcdoc`, and never adds `allow-scripts` or `allow-same-origin`. Not yet re-measured in WKWebView.
