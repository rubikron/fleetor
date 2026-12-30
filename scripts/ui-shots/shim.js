// Stands in for Tauri's bridge: answers every command and event from the generated fixtures,
// then drives the app to the view named in the URL. Runs before the app bundle.
// A blinking caret would make identical runs differ (docs/ui-testing.md).
document.addEventListener("DOMContentLoaded", () => {
  const style = document.createElement("style");
  style.textContent = "* { caret-color: transparent !important; }";
  document.head.appendChild(style);
});

(function () {
  const q = new URLSearchParams(location.search);
  const view = q.get("view") || "home";
  const theme = q.get("theme") === "light" ? "light" : "dark";

  const xhr = new XMLHttpRequest();
  xhr.open("GET", "/__fixtures.json", false);
  xhr.send();
  const fx = JSON.parse(xhr.responseText);
  // `calm=1`: no locally built Needs-you rows (questions, rate limits, plan caps), so only the hub's list decides.
  if (new URLSearchParams(location.search).get("calm")) {
    fx.feed = fx.feed.filter((e) => !(e.type === "message" && e.to === "operator"));
    fx.attention = fx.attention.map((a) => (a.state === "rate-limited" ? { pane: a.pane, state: "working" } : a));
  }

  // `view=fleet`: the Fleet view's sample runs (D-499). `fleet=w3|w20|early` picks one;
  // `cut=<s>` ends the run there, so the view is live at that second.
  const run = view === "fleet" ? fx.fleet[q.get("fleet") || "sample"] : null;
  if (run) {
    const when = new Map([...run.activity.messages, ...run.activity.stamps].map((r) => [r.seq, r.at]));
    const end = q.get("cut") ? run.start + Number(q.get("cut")) * 1000 : Infinity;
    run.feed = run.feed.filter((e) => when.get(e.seq) <= end);
    run.chain = run.chain.filter((e) => e.at <= end);
    run.activity.attention = run.activity.attention.filter((c) => c.ts <= end);
    if (end < Infinity) fx.now = end;
    // `ask=long`: the open question in long words.
    if (q.get("ask") === "long")
      for (const e of run.feed)
        if (e.type === "message" && e.to === "operator")
          e.body = "If a guest makes an account later, should their older guest orders show up in it? This is a privacy choice: anyone who can read the inbox of a shared family address could then see every order placed with it, including gifts, and the support team has no way to split them again. ".repeat(2);
  }

  const RealDate = Date;
  class FixedDate extends RealDate {
    constructor(...a) {
      if (a.length === 0) super(fx.now);
      else super(...a);
    }
    static now() {
      return fx.now;
    }
  }
  window.Date = FixedDate;

  try {
    localStorage.setItem("fleetor:theme", JSON.stringify(theme));
    localStorage.removeItem("fleetor:window-state");
    // `sb=200`: the sidebar at that width
    if (q.get("sb")) localStorage.setItem("fleetor:frame", JSON.stringify({ sb: Number(q.get("sb")) }));
  } catch (e) {}

  const unstubbed = new Set();
  const callbacks = new Map();
  const listeners = [];
  let nextId = 1;
  let launched = false;

  const emit = (event, payload) => {
    for (const l of listeners.slice()) {
      if (l.event !== event) continue;
      const cb = callbacks.get(l.handler);
      if (cb) cb({ event, id: l.id, payload });
    }
  };

  const b64 = (s) => btoa(unescape(encodeURIComponent(s)));

  const taskSet = () => (view === "tasks-empty" ? fx.tasksEmpty : fx.tasks);

  // Headless capture resizes the window, which closes an open menu.
  if (q.get("nfmenu")) window.addEventListener("resize", (e) => e.stopImmediatePropagation(), true);
  // `view=first&nf=<state>`: a first launch, New fleet in one of the spec's states (D-307).
  const nf = view === "first" ? q.get("nf") || "ready" : null;
  const gate = () =>
    nf === "nocli" ? { ...fx.gate, harnesses: fx.gate.harnesses.map((h) => ({ ...h, status: "not-installed", models: [] })) }
      // `nf=loggedout`: codex has no login and opencode is not installed.
      : nf === "loggedout" ? { ...fx.gate, harnesses: fx.gate.harnesses.map((h) => (h.name === "claude" ? h : { ...h, status: h.name === "codex" ? "no-credential" : "not-installed", models: [] })) }
      : fx.gate;
  // `needs=spec`: the prototype's own Needs-you items, so its Running states can be compared.
  const specNeeds = () => [
    { key: "spec:rate", kind: "pane", seat: "worker-2", text: "rate-limited", detail: "codex usage limit · resets 22:30", choices: [], link: { to: "terminal", seat: "worker-2" }, raised_ms: Date.now() - 180000 },
    { key: "spec:csv", kind: "trigger", seat: "worker-1", text: "Assumption broke: the CSV library isn't in the bundle", ask: "from worker-1 · allow adding papaparse?", choices: [{ id: "allow", label: "Allow" }, { id: "reply", label: "Reply" }], link: null, raised_ms: Date.now() - 360000 },
  ];
  let docListings = 0;
  // `docs=spec`, `claims=spec`: the prototype's Files tab, its two documents and its declared files.
  if (q.get("claims") === "spec") {
    const files = { 8: ["src/reports/ReportTable.tsx"], 3: ["src/reports/stream.ts", "tests/stream.test.ts"], 6: ["src/reports/stream.ts"] };
    for (const e of fx.tasks.events) if (e.entry?.entry === "taken-up" && files[e.task]) e.entry.files = files[e.task];
  }
  const specDocs = q.get("docs") === "spec";

  const answers = {
    fleet_config: () => fx.config,
    fleet_next_config: () =>
      nf === "nofolder" ? { ...fx.config, target: "", target_path: "", branch: "", head: null } : nf === "part" ? { ...fx.config, part: "apps/web", dirty: 0, head: "a1b2c3d" } : nf === "norepo" || nf === "nocommit" ? { ...fx.config, head: null, dirty: 0, repo: nf === "norepo" ? "none" : "empty" } : nf ? { ...fx.config, dirty: 2, head: "a1b2c3d" } : fx.config,
    fleet_gate: () => gate(),
    fleet_gate_limits: () => ({ spend_usd: 25, time_min: null, attempts: 3 }),
    fleet_set_seats: (a) => (a && a.seats ? { ...gate(), seats: a.seats } : gate()),
    fleet_pick_target: () => {
      if (nf === "folderr") throw "That folder isn’t a git repository.";
      return null;
    },
    fleet_set_target: (a) => a.path,
    fleet_roster: () => fx.roster,
    // `permission=<seat>` / `dialog=<seat>`: that seat waits on a permission (D-453) or a harness dialog (D-485).
    fleet_attention: () =>
      fx.attention.map((a) =>
        a.pane === q.get("permission") ? { pane: a.pane, state: "permission", text: "Bash · git push origin pdf-export" }
        : a.pane === q.get("dialog") ? { pane: a.pane, state: "dialog", text: "permission" }
        : a),
    fleet_tasks: () => (launched ? taskSet() : fx.idleTasks),
    fleet_integration: () => fx.integrationVariants[q.get("integration")] || fx.integration,
    fleet_stage_git: (a) => fx.stageGit.filter((f) => (a.commits || []).includes(f.commit)),
    fleet_task: () => "ok",
    fleet_task_timeline: (a) => (launched ? fx.timeline[a.task] || [] : []),
    fleet_send: () => ({ outcome: "accepted", id: "x" }),
    fleet_slash_items: () => [{ name: "ship-check", kind: "skill", about: "Run the checks before a release" }],
    // `&reload=1`: the webview reloaded mid-run; the fleet is already up (D-454).
    fleet_current: () => {
      if (!q.get("reload")) return null;
      launched = true;
      return { latest_seq: fx.feed.length, off: [], seats: ["orch", "worker-1", "worker-2", "worker-3", "worker-4"], events: fx.feed };
    },
    fleet_launch: () => {
      if (nf === "starting") return new Promise(() => {});
      // `launchstep=<step>`: the launch stops on that step (D-491).
      if (q.get("launchstep")) {
        setTimeout(() => emit("fleet://launch-step", q.get("launchstep")), 50);
        return new Promise(() => {});
      }
      if (nf === "launcherr") throw { reason: "worker-2: codex is not logged in on this machine", torn_down: false };
      setTimeout(() => {
        for (const e of fx.feed) emit("fleet://event", e);
        for (const e of taskSet().events) emit("fleet://task", e);
        // `suspend=<seat>`: orch suspends that seat after launch (D-335).
        if (q.get("suspend")) emit("fleet://event", { seq: 9100, type: "seat-suspended", pane: q.get("suspend"), by: "orch", reason: "its block closed" });
        // `move=<seat>`: orch moved that seat off codex at its limit (D-508).
        if (q.get("move")) {
          const pane = q.get("move");
          emit("fleet://event", { seq: 9101, type: "seat-moved", pane, by: "orch", reason: "ChatGPT Pro is used up until 22:30", from: "codex/gpt-5", to: "claude-code/sonnet" });
          emit("fleet://event", { seq: 9102, type: "pane-state", pane, from: "dead", to: "spawning", harness: "claude-code", mark: "CC", model: "sonnet" });
        }
        if (q.get("grow")) {
          let seq = 9000;
          for (const [pane, harness, model] of [["worker-5", "claude", "claude-sonnet-4-6"], ["worker-6", "codex", "gpt-5.1-codex"]]) {
            emit("fleet://event", { seq: seq++, type: "seat-added", pane, requested_by: "orch", reason: "the backlog outgrew four seats", harness, model });
            emit("fleet://event", { seq: seq++, type: "pane-state", pane, from: "dead", to: "spawning", harness, model });
          }
        }
      }, 50);
      launched = true;
      return { latest_seq: fx.feed.length };
    },
    fleet_seat: () => q.get("seatpane") || "worker-1",
    run_review: () => ({ ...fx.review, sittings: Number(q.get("sittings") || 1) }),
    land_preview: () => {
      const st = q.get("land") || (view === "review-land" ? "conflict" : "ready");
      if (st === "checking") return new Promise(() => {});
      return fx.landStates[st === "busy" ? "ready" : st];
    },
    land_run: () => new Promise(() => {}),
    landing_trace: () => fx.trace,
    standing_orders_list: () => fx.standing,
    standing_order_add: (a) => ({ id: "so-2", text: a.text, check: a.check, from_run: "r", at: 0 }),
    runs_list: () => {
      const runs = q.get("norun") || nf ? [] : launched ? fx.runs : fx.runs.filter((r) => r.state !== "running");
      return view === "history-closed"
        ? runs.filter((r) => r.state !== "running").map((r) => ({ ...r, cannot_reopen: r.cannot_reopen || "made before fleets had their own copy of the repo" }))
        : runs;
    },
    run_events: () => [],
    run_rename: () => null,
    run_delete: () => null,
    run_export: () => null,
    run_card: () =>
      view === "returning-cant"
        ? { ...fx.runCard, cannot_reopen: "worker-2 ran codex, which is no longer installed" }
        : view === "returning-long"
          ? { ...fx.runCard, goal: "Invoices, credit notes and statements download as PDF from their headers, and large ones stream instead of timing out" }
          : fx.runCard,
    run_counts: () => fx.runCounts,
    run_delete_plan: () => ({
      sittings: 2,
      worktrees: 4,
      branches: 4,
      repo: null,
      kept: ["returning-delete-last", "history-delete"].includes(view) ? [{ name: "fleet/invoices/r3/worker-2", why: "3 commits not in your branches" }] : [],
    }),
    scoreboard_setups: () => fx.setups[q.get("state") || "default"],
    scoreboard_teams: () => fx.teams[q.get("state") || "default"] || fx.teams.default,
    scoreboard_run_tokens: () => q.get("tokens") === "none" ? null : [
      { pane: "orch", harness: "claude-code", model: null, tokens: { input: 412380, cached: 8134200, output: 96410 }, unread: null },
      { pane: "worker-1", harness: "claude-code", model: "claude-sonnet-5-6", tokens: { input: 288120, cached: 5210330, output: 71204 }, unread: null },
      { pane: "worker-2", harness: "codex", model: "gpt-5.6-terra", tokens: { input: 145471, cached: 2636137, output: 38899 }, unread: null },
      { pane: "worker-3", harness: "opencode", model: "beam-free", tokens: { input: 0, cached: 0, output: 0 }, unread: q.get("tokens") === "gap" ? "ses_a: permission denied" : null },
    ],
    scoreboard_setup_detail: (a) => fx.setupDetails[a.model] || fx.setupDetails.default,
    fleet_take_pending_launch: () => false,
    startup_tasks_get: () => false,
    startup_tasks_set: (a) => a.on,
    pty_spawn: (a) => {
      const key = a.pane;
      setTimeout(() => {
        const slot = /^worker-(\d+)$/.exec(key);
        emit("pty://output/" + (slot ? slot[1] : key), b64(fx.pty[key] || ""));
      }, 700);
      return null;
    },
    pty_colors: () => null,
    pty_write: () => null,
    pty_resize: () => null,
    pty_kill: () => null,
    // `stopfail=1`: Stop fails with the backend's reason (D-461).
    fleet_stop: () => {
      if (q.get("stopfail")) throw new Error("the hub did not answer the stop");
      return null;
    },
    fleet_order: () => {
      // `orderstate=empty|drafting|workers|amend`: the prototype's Order states, in its words.
      const os = q.get("orderstate");
      if (os) {
        const intent = { purpose: "CSV export for every report", end_state: "every report table has Export CSV, which downloads exactly the rows on screen." };
        const body = {
          check: "npm test -- ReportTable",
          situation: "All seven reports render through ReportTable; filtering is client-side in useReportRows.",
          approach: "Build the CSV in the browser from the rows ReportTable already holds.",
          blocks: [
            { outcome: "ReportTable exposes its visible rows", check: "cargo test limit" },
            { outcome: "Export CSV downloads the visible rows", check: "npm test -- reports/export", kill: "still failing after two attempts" },
          ],
          predicted: "Two blocks land in about an hour.", limits: { spend_usd: 25, time_min: 240, attempts: 3 },
        };
        const base = { status: "drafting", draft: 2, drafted_at: Date.now() - 3600000, approved: null, intent, body, standing_orders: [], amendments: [] };
        if (os === "empty") return { ...base, status: "none", draft: null, intent: { purpose: null, end_state: null }, body: {} };
        if (os === "drafting") return { ...base, intent: { purpose: null, end_state: null }, body: { ...body, suggested_end_state: "Export CSV downloads exactly the rows on screen" } };
        if (os === "workers") {
          return { ...base, body: { ...body, workers: [
            { run: "claude-code/sonnet" }, { run: "codex/gpt-5.1-codex" }, { run: "opencode/deepseek-v3.2" }, { run: "opencode/beam-free" },
            { run: "claude-code/opus", why: "Large exports are the ambiguous part." },
            { run: "codex/gpt-5.1-codex", why: "The button is a small, well-defined change." },
          ] } };
        }
        if (os === "amend") {
          const was = { ...body, approach: "Build the CSV in the browser." };
          const next = { ...was, approach: "Build the CSV in the browser; an empty table exports a header row, not an error.", blocks: [...body.blocks, { outcome: "An empty table exports a header row", check: "npm test -- empty-table" }] };
          return { ...base, status: "approved", approved: { draft: 2, at: Date.now() - 3000000 }, body: was,
            amendments: [{ n: 1, from: "orch", seats: ["worker-1"], note: "An empty table crashes the export; add a block for it.", status: "pending", at: Date.now() - 60000, body: next, intent: null }] };
        }
        return base;
      }
      const blocks = [
        { outcome: "GET /invoices/:id/pdf returns a valid PDF" },
        { outcome: "Invoice page has an Export PDF button that downloads the file" },
        { outcome: "Retries follow an exponential backoff schedule capped at 6 hours" },
        { outcome: "Deliveries that exhaust their retries land in a dead-letter table" },
        { outcome: "Load test the export path" },
      ];
      const approved = q.get("order") !== "draft";
      return {
        status: approved ? "approved" : "drafting",
        draft: 3, drafted_at: Date.now() - 3600000,
        approved: approved ? { draft: 3, at: Date.now() - 3000000 } : null,
        intent: { purpose: "Invoices export as PDFs, and webhook deliveries never get lost.", end_state: "An invoice can be exported as a PDF from the API and the invoice page; failed webhooks retry, then land in a dead-letter table." },
        body: { situation: "Exports are CSV only; webhooks are fire-and-forget.", blocks, predicted: "Four of five blocks land in about 90 minutes.", triggers: ["Any assumption that fails its check"], limits: { spend_usd: 25, time_min: 240, attempts: 3 } },
        standing_orders: [], amendments: [],
      };
    },
    doc_window_open: () => null,
    // `newdoc=html|md`: the seat in view writes one after its first listing (D-493).
    worktree_docs: () => {
      const doc = (path, ago) => ({ path, kind: path.endsWith(".html") ? "html" : "md", modified_ms: Date.now() - ago, size: 800, ignored: false });
      const had = specDocs ? ["notes/large-exports.md", "design/export-flow.html"].map((p) => doc(p, 600000)) : [doc("notes/pdf-export.md", 600000)];
      if (!q.get("newdoc")) return had;
      const written = q.get("newdoc") === "html" ? "docs/launch-map.html" : "docs/launch-plan.md";
      return docListings++ === 0 ? had : [doc(written, 0), ...had];
    },
    worktree_doc: ({ path }) =>
      path === "docs/launch-map.html"
        ? "<html><style>body{font:14px system-ui;background:#faf9f5;color:#222;margin:24px}h1{font-size:20px}.r{display:flex;gap:10px}.c{border:1px solid #ddd;border-radius:8px;padding:12px;flex:1;background:#fff}</style><h1>Launch map</h1><div class=r><div class=c><b>Install</b><p>download, open</p></div><div class=c><b>First launch</b><p>folder, Start</p></div><div class=c><b>The run</b><p>orch and overview</p></div></div></html>"
        : path === "docs/launch-plan.md"
          ? "# Launch plan\n\nThree stages, in order.\n\n| Stage | Owner |\n| --- | --- |\n| Install | worker-1 |\n| First launch | worker-2 |\n\n- [x] Draft the map\n- [ ] Check it on a new Mac"
          : specDocs ? "# Large exports: plan\n\nTables over 50k rows freeze the tab when built in memory. Two options:\n\n1. Stream rows to the file in chunks.\n2. Cap exports at 50k rows and say so.\n\n## Proposed check\n\n`npm test -- stream`" : "# PDF export\n\nThe button calls `GET /invoices/:id/pdf` and disables itself while the request runs.\n\n- streams the file\n- names it `invoice-<id>.pdf`",
    fleet_gate_hosts: () => (nf === "hosts" ? ["docs.rs", "localhost"] : []),
    fleet_worker_hosts: () => 11,
    fleet_seat_picks: () => ({}),
    // `needs=hang`: the first fetch never answers, so the panel shows loading (D-461).
    // `stopfirst=1`: the cap's first choice stops the block, so Enter must skip it (D-462).
    // `needs=fail`: the fetch is refused, so the panel shows the error row (D-461).
    fleet_handover: () =>
      "## You are taking over this seat\n\nAn earlier session worked here as worker-2 until it reached its usage limit. You are worker-2 now, in the same worktree, on the same branch, holding the same tasks. Its uncommitted files are where it left them. orch moved the seat: ChatGPT Pro is used up until 22:30\n\n### Tasks you hold\n\n#4 [in-progress] GET /invoices/:id/pdf returns a valid PDF\n- technical: cargo test -p invoices pdf\n- worker-2: took this up — files: src/pdf.rs — approach: render from the invoice view model\n\n### The worktree\n\nUncommitted files:\n M src/pdf.rs\n?? tests/pdf.rs\n\n### Its last messages\n\n- orch to worker-2: Keep the invoice number in the file name.\n\n### How its session ended\n\n- said: The renderer passes; the empty invoice case is left.\n- ran shell: cargo test -p invoices pdf (failed)\n",
    needs_you_open: () => q.get("needs") === "moved" ? (launched ? [{ key: "moved:worker-2", kind: "trigger", seat: "worker-2", text: "orch moved worker-2 from codex · gpt-5 to claude-code · sonnet: ChatGPT Pro is used up until 22:30", ask: null, choices: [], link: { to: "handover", seat: "worker-2" }, raised_ms: Date.now() - 60000 }] : []) : q.get("needs") === "none" ? [] : q.get("needs") === "spec" ? (launched ? specNeeds() : []) : q.get("needs") === "fail" ? Promise.reject(new Error("the hub socket is closed")) : q.get("needs") === "hang" ? new Promise(() => {}) : (launched ? [{ key: "limit:spend", kind: "limit", seat: null, text: "Spend reached $40.00 of $40.00", ask: "Block 3 stopped at its boundary.", choices: q.get("stopfirst") ? [{ id: "stop", label: "Stop block 3" }, { id: "raise-60", label: "Raise to $60" }] : [{ id: "raise-60", label: "Raise to $60" }, { id: "stop", label: "Stop block 3" }], link: null, raised_ms: Date.now() - 180000 }] : []),
    // `resolve=fail|hang`: a row's action fails with the hub's reason, or stays busy (D-461).
    needs_you_resolve: () => {
      if (q.get("resolve") === "fail") throw new Error("the cap was already raised");
      if (q.get("resolve") === "hang") return new Promise(() => {});
      // As the hub does: the resolved item leaves the open list.
      setTimeout(() => emit("fleet://needs-you", q.get("needs") === "spec" ? specNeeds().slice(0, 1) : []), 10);
      return null;
    },
    fleet_plan_usage: () => [
      { harness: "claude-code", plan: "Claude Max", windows: [{ label: "5 h", used_percent: 82, resets_at_ms: null }], reached: false },
      { harness: "codex", plan: "ChatGPT Pro", windows: [{ label: "5 h", used_percent: q.get("calm") ? 40 : 100, resets_at_ms: Date.now() + 3600000 }], reached: !q.get("calm") },
    ],
    fleet_activity: () => {
      const now = Date.now(), m = (n) => now - n * 60000;
      const ch = (n, pane, word) => ({ ts: m(n), pane, word });
      return {
        attention: [
          ch(90, "orch", "working"), ch(84, "orch", "idle"), ch(68, "orch", "working"), ch(60, "orch", "idle"), ch(38, "orch", "working"), ch(30, "orch", "idle"),
          ch(90, "worker-1", "working"), ch(50, "worker-1", "quiet"), ch(44, "worker-1", "working"),
          ch(90, "worker-2", "working"), ch(62, "worker-2", "idle"), ch(56, "worker-2", "working"), ch(20, "worker-2", "idle"),
          ch(90, "worker-3", "working"), ch(72, "worker-3", "quiet"), ch(60, "worker-3", "working"), ch(26, "worker-3", "idle"),
          ch(90, "worker-4", "working"), ch(40, "worker-4", "working"), ch(18, "worker-4", "rate-limited"),
        ],
        messages: [
          { seq: 1, at: m(68), from: "orch", to: "worker-1" },
          { seq: 2, at: m(50), from: "worker-1", to: "worker-3" },
          { seq: 3, at: m(38), from: "orch", to: "worker-2" },
          { seq: 4, at: m(26), from: "worker-3", to: "orch" },
        ],
      };
    },
    "plugin:window|available_monitors": () => [],
    "plugin:window|is_maximized": () => false,
    "plugin:window|outer_size": () => ({ width: 1500, height: 1000 }),
    "plugin:window|outer_position": () => ({ x: 0, y: 0 }),
    "plugin:window|scale_factor": () => 1,
    "plugin:window|show": () => null,
    "plugin:window|set_size": () => null,
    "plugin:window|set_position": () => null,
    "plugin:window|maximize": () => null,
    "plugin:window|unmaximize": () => null,
    "plugin:event|listen": (a) => {
      const id = nextId++;
      listeners.push({ event: a.event, handler: a.handler, id });
      return id;
    },
    "plugin:event|unlisten": (a) => {
      const i = listeners.findIndex((l) => l.id === a.eventId);
      if (i >= 0) listeners.splice(i, 1);
      return null;
    },
  };

  // The order's page (D-503). The format is `crates/fleetor-core/src/order_page.rs`; this
  // writes it for the sample orders only.
  const pageOf = ({ intent, body }) => {
    const l = body.limits || {};
    const check = (c, pad) => (c ? "\n" + pad + "- Check: `" + c + "`" : "");
    const part = (name, text) => "\n\n## " + name + "\n\n" + text;
    return "# " + (intent.purpose || "") + part("Done when", intent.end_state || "") + part("Check", body.check ? "`" + body.check + "`" : "") + part("Situation", body.situation || "")
      + part("Assumptions", (body.assumptions || []).map((a) => "- " + a.text + check(a.check, "  ")).join("\n") || "- ")
      + part("Approach", body.approach || "")
      + part("Blocks", (body.blocks || []).map((b, i) => i + 1 + ". " + b.outcome + check(b.check, "   ") + (b.kill ? "\n   - Kill: " + b.kill : "")).join("\n") || "1. ")
      + part("Workers", (body.workers || []).map((w, i) => i + 1 + ". " + w.run + (w.why ? "\n   - Why: " + w.why : "")).join("\n") || "1. ")
      + part("Predicted result", body.predicted || "")
      + part("Limits", "- Spend: " + (l.spend_usd ? "$" + l.spend_usd : "") + "\n- Time: " + (l.time_min ? l.time_min + " min" : "") + "\n- Attempts: " + (l.attempts ? l.attempts + " per block" : ""))
      + part("What needs you", (body.triggers || []).map((t) => "- " + t).join("\n") || "- ") + "\n";
  };
  // `editfail=<why>`: the hub refuses the operator's page. `orchdraft=1`: orch drafts
  // again once the operator has typed.
  const ordered = { rev: 1, page: null, orch: false };
  const paged = (serve) => (a) => {
    if (a?.action.action === "edit") {
      window.__calls.push(["order", "edit", a.action.text]);
      if (q.get("editfail")) throw q.get("editfail");
      if (a.action.revision !== ordered.rev) throw "the order changed since this page was read";
      ordered.rev++;
      ordered.page = a.action.text;
    }
    let o = serve(a);
    if (ordered.orch) o = { ...o, draft: o.draft + 1, body: { ...o.body, situation: o.body.situation + " Two of them page on the server." } };
    return { ...o, revision: ordered.rev, page: ordered.page ?? pageOf(o) };
  };

  // `savedoc=changed|fail`: a Markdown file changed under the typing, or can't be written (D-502).
  const typed = {};
  const readDoc = answers.worktree_doc;
  Object.assign(answers, {
    window_unsaved: () => null,
    worktree_doc: (a) => typed[a.path] ?? readDoc(a),
    worktree_doc_save: (a) => {
      window.__calls.push(["save", a.path, a.text]);
      if (q.get("savedoc") === "fail") throw a.path + ": Permission denied (os error 13)";
      typed[a.path] = q.get("savedoc") === "changed" ? a.base + "\nThe agent added this.\n" : a.text;
      return q.get("savedoc") === "changed" ? "changed" : "saved";
    },
  });

  // What the app sent, for the interaction checks to read.
  window.__calls = [];
  if (run) {
    let seq = 100000;
    const path = `/Users/demo/projects/${run.project}`;
    const last = {};
    for (const c of run.activity.attention) last[c.pane] = c.word;
    let order = q.get("order") === "draft"
      ? { status: "drafting", draft: 1, drafted_at: fx.now, approved: null, intent: { purpose: "Guest checkout", end_state: "A shopper buys without an account." }, body: { check: "npm run test:checkout", blocks: [] }, standing_orders: [], amendments: [] }
      : { status: "approved", draft: 1, drafted_at: run.start, approved: { draft: 1, at: run.start }, intent: { purpose: run.title, end_state: run.title }, body: { blocks: [] }, standing_orders: [], amendments: [] };
    Object.assign(answers, {
      fleet_config: () => ({ ...fx.config, target: run.project, target_path: path }),
      runs_list: () => (launched ? [{ ...fx.runs.find((r) => r.state === "running"), label: run.title, target: path, started_ms: run.start }] : fx.runs.filter((r) => r.state !== "running")),
      fleet_launch: () => {
        setTimeout(() => {
          for (const e of run.feed) emit("fleet://event", e);
          for (const e of run.chain) emit("fleet://task", e);
        }, 50);
        launched = true;
        return { latest_seq: 0, off: [], seats: run.seats };
      },
      fleet_tasks: () => ({ live: launched, target: path, run: "fleet-sample", lineage: "fleet-sample", events: launched ? run.chain : [] }),
      fleet_activity: () => run.activity,
      fleet_stage_git: (a) => run.stageGit.filter((f) => (a.commits || []).includes(f.commit) && f.integration_at <= fx.now),
      fleet_attention: () => Object.entries(last).map(([pane, state]) => ({ pane, state: q.get("permission") === pane ? "permission" : state })),
      fleet_plan_usage: () => [],
      needs_you_open: () => (q.get("limit") ? [{ key: "limit:spend", kind: "limit", seat: null, text: "Spend reached $40.00 of $40.00", ask: null, choices: [{ id: "raise-60", label: "Raise to $60" }, { id: "stop", label: "Stop block 3" }], link: null, raised_ms: fx.now }]
        : q.get("choices") ? [{ key: "assumption:1", kind: "trigger", seat: "worker-2", text: "Assumption broke: the CSV library isn't in the bundle", ask: "from worker-2 · allow adding papaparse?", choices: [{ id: "allow", label: "Allow" }, { id: "reply", label: "Reply" }], link: null, raised_ms: fx.now }]
        : []),
      needs_you_resolve: (a) => {
        window.__calls.push(["resolve", a.key, a.choice, a.note]);
        setTimeout(() => emit("fleet://needs-you", []), 10);
        return null;
      },
      fleet_order: (a) => {
        if (a.action.action !== "show") window.__calls.push(["order", a.action.action, a.action.draft]);
        if (a.action.action === "approve") order = { ...order, status: "approved", approved: { draft: 1, at: fx.now } };
        return order;
      },
      // As the hub does: an accepted or refused message is logged either way.
      fleet_send: ({ target, text }) => {
        window.__calls.push(["send", target, text]);
        const accepted = !window.__sendFails && !q.get("sendfail");
        const id = ++seq;
        run.activity.messages.push({ seq: id, at: fx.now, from: "operator", to: target });
        setTimeout(() => emit("fleet://event", { seq: id, type: "message", id: `op${id}`, from: "operator", to: target, body: text, accepted }), 20);
        return { outcome: accepted ? "accepted" : "undelivered", id: "x", detail: accepted ? undefined : `${target} is not running` };
      },
    });
    try {
      localStorage.setItem("fleetor:fleet-view", q.get("draft") === "b" ? "timeline" : "map");
      localStorage.removeItem("fleetor:frame");
      localStorage.removeItem("fleetor:zoom");
    } catch (e) {}
  }

  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { windowLabel: "main", label: "main" },
    },
    transformCallback(cb) {
      const id = nextId++;
      callbacks.set(id, cb);
      return id;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    convertFileSrc: (p) => p,
    invoke(cmd, args) {
      const fn = answers[cmd];
      if (!fn) {
        unstubbed.add(cmd);
        console.error("UNSTUBBED " + cmd);
        return Promise.reject(new Error("UNSTUBBED " + cmd));
      }
      try {
        return Promise.resolve(fn(args || {}));
      } catch (e) {
        return Promise.reject(e);
      }
    },
  };

  answers.fleet_order = paged(answers.fleet_order);

  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const until = async (find, what) => {
    for (let i = 0; i < 100; i++) {
      const el = find();
      if (el) return el;
      await wait(50);
    }
    console.error("SHOT-FAILED waiting for " + what);
    throw new Error(what);
  };
  const byText = (sel, text) => [...document.querySelectorAll(sel)].find((e) => e.textContent.trim() === text);
  const RAIL = {
    home: "Home",
    terminals: "Terminals",
    feed: "Feed",
    tasks: "Tasks",
    integration: "Integration",
    history: "History",
    review: "History",
    "review-land": "History",
    "review-share": "History",
    scoreboard: "Scoreboard",
    "tasks-bygoal": "Tasks",
    "tasks-empty": "Tasks",
    tasksall: "Tasks",
    taskdone: "Tasks",
    "task-actions": "Tasks",
    "task-blind": "Tasks",
    "task-claude": "Tasks",
  };

  async function drive() {
    if (q.get("norun")) {
      await until(() => document.querySelector(".side__none"), "the empty sidebar");
      await wait(1500);
      console.log("SHOT-READY");
      return;
    }
    if (q.get("reload")) {
      await until(() => document.querySelector(".seats .seat:not(.seat--head)"), "the reattached fleet");
      await wait(1500);
      console.log("SHOT-READY");
      return;
    }
    if (nf) {
      await until(() => document.querySelector(".nf"), "New fleet");
      if (nf === "nocli") await until(() => document.querySelector(".nf__empty"), "the no-CLI state");
      else await until(() => document.querySelector(".nf__adv, .nf__start"), "the form");
      if (["advanced", "models", "hosts"].includes(nf)) (await until(() => document.querySelector(".nf__adv"), "Advanced")).click();
      if (nf === "models") (await until(() => byText(".nf__link", "Type a model name"), "Type a model name")).click();
      if (nf === "hosts") await until(() => document.querySelector(".nf__hosts li"), "an added host");
      // `nfmenu=orch|all workers|worker-1`: that menu, open (D-315).
      if (q.get("nfmenu")) (await until(() => document.querySelector(`.menu[aria-label="${q.get("nfmenu")}"]`), "the menu " + q.get("nfmenu"))).click();
      if (nf === "model") await until(() => document.querySelector('[aria-label="orch"]'), "orch's menu");
      if (nf === "launcherr") {
        (await until(() => document.querySelector(".nf__start:not([disabled])"), "Start")).click();
        await until(() => document.querySelector(".nf__body .nf__err"), "the launch error");
      }
      if (nf === "folderr") {
        (await until(() => document.querySelector('[aria-label="Choose a folder"]'), "the folder")).click();
        await until(() => document.querySelector(".nf__err"), "the folder error");
      }
      if (nf === "starting") {
        (await until(() => document.querySelector(".nf__start:not([disabled])"), "Start")).click();
        await until(() => byText(".nf__start", "Starting…"), "Starting…");
      }
      if (q.get("btab")) (await until(() => byText(".btab", q.get("btab")), "the strip tab")).click();
      await wait(1500);
      if (unstubbed.size) console.error("SHOT-FAILED unstubbed " + [...unstubbed].join(","));
      else console.log("SHOT-READY");
      return;
    }
    // A returning user lands on Home's card (D-445); New fleet opens New fleet.
    await until(() => document.querySelector(".returning-home .last-run"), "Home's last-run card");
    const home = view.startsWith("returning") && view !== "returning-running";
    // `rowdelete=1`: the delete ask on Home's first other-fleet row (D-483).
    if (q.get("rowdelete")) {
      byText(".history-row__quiet button", "Delete").click();
      await until(() => document.querySelector(".history-row--confirm .delete-confirm"), "the row's delete ask");
      await wait(800);
    }
    if (view === "returning-delete-last") {
      byText(".returning-home__delete-last button", "Delete the last run").click();
      await until(() => document.querySelector(".returning-home > .delete-confirm .delete-confirm__kept"), "the delete ask");
    }
    if (view === "reopening") {
      document.querySelector(".history-row.row--go .row__title").click();
      await until(() => document.querySelector(".launch-steps"), "the launch steps");
      await wait(1000);
      console.log("SHOT-READY");
      return;
    }
    if (view === "continue-draft") {
      byText(".last-run .btn", "Continue this fleet").click();
      await until(() => document.querySelector(".bbody .composer__input")?.value, "the draft in the Feed composer");
      await wait(1500);
      console.log("SHOT-READY");
      return;
    }
    if (!home) {
      byText(".last-run .btn", "New fleet").click();
      await until(() => document.querySelector(".nf__start:not([disabled])"), "New fleet");
    }
    // `sheet=<n>` steps New fleet's workers to n.
    if (q.get("sheet")) {
      const want = Number(q.get("sheet"));
      for (let i = 0; i < 8; i++) {
        const plus = await until(() => document.querySelector('[aria-label="one more worker"]'), "the + button");
        const shown = Number(plus.previousElementSibling?.textContent);
        if (!want || shown >= want) break;
        (await until(() => document.querySelector('[aria-label="one more worker"]'), "the + button")).click();
        await wait(100);
      }
    }
    if (view !== "gate" && !home && !q.get("focus")) {
      document.querySelector(".nf__start").click();
      await until(() => document.querySelector(".terminal-host"), "launch");
      await wait(600);
      if (view === "returning-running") {
        (await until(() => byText(".side__text", "Home")?.closest("button"), "the Home row")).click();
        await until(() => document.querySelector('.last-run[aria-label="Running now"]'), "the running card");
        await wait(1500);
        console.log("SHOT-READY");
        return;
      }
      // The command palette (D-460) over the running fleet: open, filtered, no match.
      if (view.startsWith("palette")) {
        const mac = /Mac/.test(navigator.platform);
        window.dispatchEvent(new KeyboardEvent("keydown", { key: "k", code: "KeyK", metaKey: mac, ctrlKey: !mac, bubbles: true }));
        const input = await until(() => document.querySelector(".cp__input"), "the palette");
        const typed = view === "palette-filtered" ? "feed" : view === "palette-none" ? "deploy staging" : "";
        if (typed) {
          Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, typed);
          input.dispatchEvent(new Event("input", { bubbles: true }));
          await until(() => document.querySelector(view === "palette-none" ? ".cp__none" : ".cp__row"), "the filtered list");
        }
        await wait(800);
        console.log("SHOT-READY");
        return;
      }
      if (q.get("newdoc")) {
        await until(() => document.querySelector('.viewer__tab[aria-selected="true"]')?.title.startsWith("docs/launch-"), "the document opening by itself");
        if (q.get("full")) document.querySelector('[aria-label="Full screen"]').click();
        await wait(800);
        console.log("SHOT-READY");
        return;
      }
      const rail = view.startsWith("task-") || view === "task" ? "tasks" : view.startsWith("review") || view.startsWith("history") ? "history" : view;
      const byGoal = view === "tasks-bygoal" || view === "tasksall" || view === "taskdone" || view === "task" || view.startsWith("task-");
      const allTab = () => byText(".task-tab", "All 6") || [...document.querySelectorAll(".task-tab")].find((e) => e.textContent.startsWith("All"));
      if (rail === "home") (await until(() => byText(".side__text", "Home")?.closest("button"), "the Home row")).click();
      else if (rail === "history") (await until(() => document.querySelector(".side__all"), "All runs")).click();
      else if (rail === "seat") {
        const want = q.get("seatpane") || "worker-1";
        (await until(() => [...document.querySelectorAll(".ctab")].find((e) => e.textContent.trim().startsWith(want)), "the seat tab " + want)).click();
      }
      else if (rail !== "terminals" && rail !== "fleet") {
        const tab = await until(() => byText(".side__text", RAIL[rail])?.closest(".side__row"), "sidebar " + rail);
        tab.click();
      }
      if (byGoal) (await until(() => byText(".task-tab", "By goal") || [...document.querySelectorAll(".task-tab")].find((e) => e.textContent.startsWith("By goal")), "the By goal tab")).click();
      if (view === "tasksall" || view === "taskdone") (await until(allTab, "the All tab")).click();
      if (view === "taskdone") {
        const row = await until(() => [...document.querySelectorAll(".task-row:not(.task-row--goal)")].find((e) => e.textContent.includes("#2")), "task #2");
        row.click();
      }
      if (view === "task-actions" || view === "task-blind" || view === "task-claude") {
        const num = view === "task-blind" ? "#6" : "#2";
        (await until(allTab, "the All tab")).click();
        const row = await until(() => [...document.querySelectorAll(".task-row:not(.task-row--goal)")].find((e) => e.textContent.includes(num)), "task " + num);
        row.click();
        if (view === "task-actions") (await until(() => document.querySelector(".chain__acts-line"), "the actions line")).click();
        else await until(() => document.querySelector(".chain__entry--actions"), "the actions line");
      }
      if (view.startsWith("review")) {
        (await until(() => byText(".run .btn-link", "Review"), "a Review link")).click();
        await until(() => document.querySelector(".sheet .rv-finding"), "the review");
        if (view === "review-land") {
          (await until(() => byText(".sheet .rv-btn", "Make standing order"), "Make standing order")).click();
          if (!q.get("land")) await until(() => document.querySelector(".sheet .land--refused"), "a refused Land");
          if (q.get("saved")) {
            (await until(() => byText(".sheet .rv-btn", "Save standing order"), "Save standing order")).click();
            await until(() => document.querySelector(".sheet .rv-finding__saved"), "a Saved row");
          }
        }
        if (q.get("standing") === "open") {
          (await until(() => byText(".sheet .rv-link", "Show"), "Show standing orders")).click();
          (await until(() => document.querySelector(".sheet .rv-so"), "the standing orders")).scrollIntoView({ block: "end" });
        }
        if (q.get("land") === "busy") {
          (await until(() => byText(".sheet .land__btn", "Land to trunk"), "Land to trunk")).click();
          await until(() => byText(".sheet .land__btn", "Landing…"), "Landing…");
        }
        if (view === "review-share") {
          (await until(() => byText(".ctop__doc .btn", "Share card"), "Share card")).click();
          await until(() => document.querySelector(".sheet .share-preview"), "the run card");
        }
      }
      if (view.startsWith("history")) {
        await until(() => document.querySelector(".goals .run"), "All fleets");
        if (view === "history-delete") {
          byText(".run__quiet button", "Delete").click();
          await until(() => document.querySelector(".run--confirm .delete-confirm__kept"), "the delete ask");
        }
        if (view === "history-rename") {
          byText(".run__quiet button", "Rename").click();
          await until(() => document.querySelector(".run__rename"), "the rename field");
        }
        // Hover can't be shot headless; keyboard focus shows the same row actions.
        if (view === "history-hover") byText(".run__quiet button", "Export").focus();
      }
      if (view === "task") {
        // Wait for By goal's rows: a "Now" row found first is detached by the re-render and its click is lost.
        await until(() => document.querySelector(".task-row--goal"), "the By goal rows");
        (await until(() => document.querySelector(".task-row:not(.task-row--goal)"), "a task row")).click();
        await until(() => document.querySelector(".tasks-view:not(.tasks-view--list)"), "the task page");
      }
    }
    if (run) {
      // `tab=orch` stays on the seat tabs, for the sidebar miniature alone.
      await wait(800);
      if (q.get("tab") !== "orch") (await until(() => byText(".ctab", "Fleet"), "the Fleet tab")).click();
      if (q.get("t")) {
        const range = await until(() => document.querySelector(".fl-transport input[type=range]"), "the scrubber");
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(range, q.get("t"));
        range.dispatchEvent(new Event("input", { bubbles: true }));
        range.dispatchEvent(new Event("change", { bubbles: true }));
      }
      if (q.get("whole")) (await until(() => byText(".fl-tlbar .fl-ctl", "Whole run"), "Whole run")).click();
      // `pick=worker-3`: that seat selected.
      if (q.get("pick")) (await until(() => document.querySelector(`.fl-seat[data-seat="${q.get("pick")}"]`) || byText(".fl-lname b", q.get("pick")), "the seat")).click();
      for (let i = 0; i < Number(q.get("zoomin") || 0); i++) {
        await wait(100);
        document.querySelector('[aria-label="Zoom in"]').click();
      }
    }
    if (q.get("focus")) {
      (await until(() => document.querySelector(".nf__orch-hint .seat-row__hint-link"), "orch's hint link")).click();
      await until(() => document.querySelector(".sb-chip--focus"), "the setup focus chip");
    }
    if (q.get("tab") === "teams") {
      (await until(() => byText(".task-tab", "Teams"), "the Teams tab")).click();
      await until(() => document.querySelector(".sb-row--team"), "the team rows");
    }
    if (q.get("sort") === "cost") {
      const head = await until(() => byText(".sb-sort", "cost per accepted"), "the cost header");
      head.click();
    }
    if (q.get("open") === "sonnet") {
      const row = await until(() => [...document.querySelectorAll(".sb-row--click")].find((e) => e.textContent.includes("sonnet")), "the sonnet row");
      row.click();
      await until(() => document.querySelector(".sb-dr__list"), "the drill-in");
    }
    if (q.get("stop")) {
      (await until(() => byText(".btn", "Stop fleet"), "Stop fleet")).click();
      await until(() => document.querySelector(".stop-confirm"), "the stop card");
    }
    // `&newfleet=1`: New fleet opened from the sidebar over a running fleet (D-307).
    if (q.get("newfleet")) {
      [...document.querySelectorAll(".side__row")].find((e) => e.textContent.trim() === "New fleet").click();
      await until(() => document.querySelector(".nf__start:not([disabled])"), "New fleet over the fleet");
    }
    if (q.get("compose")) {
      (await until(() => document.querySelector(".bbody .composer__input"), "the composer")).focus();
    }
    // The frame (D-307): `ptab` and `btab` pick the panel's and the strip's tab;
    // `fold`, `sboff` and `rpoff` fold the strip and hide the side columns.
    // `suspendask=1` opens the shown worker's Suspend ask from the top bar (D-458).
    if (q.get("suspendask")) (await until(() => [...document.querySelectorAll(".ctop .btn")].find((e) => e.textContent.trim().startsWith("Suspend ")), "the Suspend button")).click();
    // D-461: `act=1` takes the first row's main action; `focusbtn=1` gives a row button keyboard focus;
    // `tipfocus=1` focuses a seat's task so its tooltip shows; `stopgo=1` confirms Stop.
    if (q.get("act")) (await until(() => document.querySelector(".need .btn--primary"), "a row's main action")).click();
    if (q.get("focusbtn")) (await until(() => document.querySelector(".need .btn"), "a row button")).focus();
    if (q.get("tipfocus")) (await until(() => document.querySelector(".seat__task:not(.seat__task--none)"), "a seat's task")).focus();
    if (q.get("stopgo")) (await until(() => byText(".btn", "Stop and review"), "Stop and review")).click();
    // D-462: `keys=j,j,Enter` presses each key on whatever holds focus, as the operator would.
    if (q.get("keys")) {
      await until(() => document.querySelector(".need"), "a Needs-you row");
      for (const key of q.get("keys").split(",")) {
        (document.activeElement || document.body).dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
        await new Promise((r) => setTimeout(r, 60));
      }
    }
    // `scroll=end`: the review scrolled to its foot.
    if (q.get("scroll")) {
      await wait(500);
      document.querySelector(".rv-body").scrollTop = 1e6;
    }
    // `typed=<text>`: that text in the Feed composer, unsent.
    if (q.get("typed")) {
      const box = await until(() => document.querySelector(".bbody .composer__input"), "the composer");
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(box, q.get("typed"));
      box.dispatchEvent(new Event("input", { bubbles: true }));
      await wait(300);
    }
    if (q.get("ptab")) (await until(() => byText(".ptab", q.get("ptab")) || [...document.querySelectorAll(".ptab")].find((e) => e.textContent.startsWith(q.get("ptab"))), "the panel tab " + q.get("ptab"))).click();
    // `after=<text>&write=<text>`: the operator types in the shown document (D-502, D-503).
    if (q.get("write") !== null) {
      await typeAfter(q.get("after"), q.get("write"));
      if (q.get("orchdraft")) {
        Object.assign(ordered, { rev: ordered.rev + 1, orch: true });
        emit("fleet://event", { type: "order-drafted" });
      }
      await wait(1200);
    }
    if (q.get("shelveask")) (await until(() => byText(".order__foot button", "Shelve"), "Shelve")).click();
    if (q.get("btab")) (await until(() => byText(".btab", q.get("btab")), "the strip tab " + q.get("btab"))).click();
    if (q.get("fold")) (await until(() => document.querySelector(".btabs .ghost"), "the fold chevron")).click();
    if (q.get("sboff")) (await until(() => document.querySelector('[aria-label="Hide sidebar (⌘B)"]'), "the sidebar icon")).click();
    if (q.get("rpoff")) (await until(() => document.querySelector('[aria-label="Hide panel"]'), "the panel icon")).click();
    await wait(1500);
    if (unstubbed.size) console.error("SHOT-FAILED unstubbed " + [...unstubbed].join(","));
    else console.log("SHOT-READY");
  }
  // Puts the cursor after `after` in the Markdown editor and types `text` there.
  async function typeAfter(after, text) {
    const box = await until(() => document.querySelector(".md-editor .cm-content"), "the Markdown editor");
    box.focus();
    const walk = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
    for (let n; (n = walk.nextNode()); ) {
      const at = n.data.indexOf(after);
      if (at < 0) continue;
      getSelection().collapse(n, at + after.length);
      await wait(100);
      const clipboardData = new DataTransfer();
      clipboardData.setData("text/plain", text);
      box.dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
      return wait(100);
    }
    throw new Error("no text " + after + " in the editor");
  }
  window.addEventListener("DOMContentLoaded", () => {
    // `interact=1`: a script drives the page, so the pointer reaches it.
    if (!q.get("interact")) document.head.insertAdjacentHTML("beforeend", "<style>html, html * { pointer-events: none !important; }</style>");
    return drive().catch((e) => console.error("SHOT-FAILED " + e.message));
  });
})();
