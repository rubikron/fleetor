# Worktree viewer: does a sandboxed frame keep agent HTML off the network? (WP-42, D-264, D-347, D-349)

Measured 2026-12-23, Safari 27.0.1 (WebKit, the engine under Tauri's WKWebView) on macOS 27.0.1. Re-measured in the app's WKWebView on 2026-12-24 (last section).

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

## In the app's WKWebView (measured 2026-12-24, debug build, WP-42 live check)

A worker's worktree held a page with an external image, stylesheet and iframe, `<meta refresh>`, an inline script that rewrites the heading, calls `fetch` and sets `location.href`, a form, and links. With `sandbox=""` and the CSP: the script did not run, inline styles applied, and nothing reached the test server in the seconds after load. **Pressing a plain link loaded the remote page into the frame**, under the "no network" caption: the sandbox allows a user-activated navigation of the frame itself, and the CSP governs neither navigation nor the document that replaces it.

With links dropped (D-349), plain, `target="_self"`, `<base>`-relative, SVG and image-map links and a form submit all sent nothing; an in-page `#` anchor still works. Markdown renders through react-markdown with links as text and images as their alt text; a remote image there sent nothing.

**Build rule (D-347, D-349).** The viewer renders with `sandbox=""`, puts `default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'` as the head's first child, drops `<base>` and every non-`#` link `href`, and never adds `allow-scripts` or `allow-same-origin`.
