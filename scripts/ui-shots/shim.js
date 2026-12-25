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

  // `view=first&nf=<state>`: a first launch, New fleet in one of the spec's states (D-307).
  const nf = view === "first" ? q.get("nf") || "ready" : null;
  const gate = () =>
    nf === "nocli" ? { ...fx.gate, harnesses: fx.gate.harnesses.map((h) => ({ ...h, status: "not-installed", models: [] })) } : fx.gate;
  const specChat = (pane, kind) => {
    const tool = (id, name, what, failed) => [{ id, kind: "tool", name, what }, { id, kind: "tool_done", failed: !!failed, output: "" }];
    const me = { id: "me", kind: "typed", text: "Let analysts export any report table to CSV, exactly the rows on screen." };
    const work = [...tool("t1", "read", "src/reports/stream.ts"), ...tool("t2", "read", "src/reports/useReportRows.ts"), ...tool("t3", "ran", "npm test -- useReportRows"), ...tool("t4", "ran", "npm test -- stream", true)];
    const items =
      kind === "think"
        ? [me, ...work]
        : kind === "seat"
          ? [
              { id: "f", kind: "fleet", from: "orch", to_all: false, text: `${pane}, #14 is yours. Keep the writer separate so worker-4 isn't blocked.` },
              { id: "a1", kind: "assistant", text: "Claimed #14. I'll touch `src/reports/stream.ts` and `tests/stream.test.ts`; worker-4 also declared `stream.ts`, so I'll keep to the writer and leave the reader to them." },
              ...tool("s1", "read", "a"), ...tool("s2", "read", "b"), ...tool("s3", "read", "c"), ...tool("s4", "edited", "d"), ...tool("s5", "ran", "e", true),
              { id: "a2", kind: "assistant", text: "Tables over 50k rows freeze the tab. I wrote up two options in `notes/large-exports.md` and asked orch which to take." },
              { id: "d", kind: "divider", text: "Context compacted" },
              { id: "q", kind: "ask", question: "codex hit its usage limit, which resets at 22:30." },
            ]
          : kind === "busy"
            ? [
                me,
                { id: "a0", kind: "assistant", text: "Order approved. The workers are claiming their blocks." },
                { id: "b1", kind: "fleet", from: "worker-1", to_all: true, text: "[backbrief] 12 Visible rows export\napproach: read rows from ReportTable\nfiles: src/reports/ReportTable.tsx" },
                { id: "b2", kind: "fleet", from: "worker-3", to_all: true, text: "[backbrief] 13 Export button\napproach: a button in the table header\nfiles: src/reports/ExportButton.tsx" },
                { id: "b3", kind: "fleet", from: "worker-4", to_all: true, text: "[backbrief] 15 Large exports\napproach: stream rows\nfiles: src/reports/stream.ts" },
                { id: "b4", kind: "fleet", from: "worker-2", to_all: false, text: "Tables over 50k rows freeze the tab. I wrote up two options in `notes/large-exports.md`: stream to the file, or cap at 50k. Which do you want?" },
                { id: "a1", kind: "assistant", text: "Stream it. I've told worker-2, and the cap stays as a fallback." },
                { id: "r1", kind: "fleet", from: "worker-3", to_all: false, text: "[receipt] 13 · fleet/worker-3 @ 4c1e9a2 · exit 0 · `npm test -- ExportButton` — output: fleet task show 13" },
                { id: "r2", kind: "fleet", from: "worker-4", to_all: false, text: "[receipt] 15 · fleet/worker-4 @ 71d2e05 · exit 1 · `npm test -- stream` — output: fleet task show 15" },
                { id: "b5", kind: "fleet", from: "worker-4", to_all: true, text: "[backbrief] 15 Large exports\napproach: stream rows, smaller batches\nfiles: src/reports/stream.ts" },
                { id: "c1", kind: "fleet", from: "worker-1", to_all: true, text: "I'm changing useReportRows' signature; rebase after 14:20." },
                { id: "me2", kind: "typed", text: "How long until large exports land?" },
              ]
            : [
              me,
              { id: "a1", kind: "assistant", text: "Order approved. The workers claimed their blocks:\n\n| Block | Seat | Check |\n|---|---|---|\n| Visible rows | worker-1 | `npm test -- ReportTable` |\n| Large exports | worker-2 | `npm test -- stream` |\n| Export button | worker-3 | `npm test -- ExportButton` |\n| Filters respected | worker-1 | `npm test -- useReportRows` |\n\nI'm watching `src/reports/stream.ts`, which worker-2 and worker-4 both touch." },
              ...work,
              { id: "a2", kind: "assistant", text: "**worker-3's export button passed**, and its block is closed, so I suspended worker-3. worker-2 hit the codex limit; it resets at 22:30. I suggest:\n\n1. Hand **Large exports** to worker-4, which I added for it.\n2. Bring worker-2 back on review of `stream.ts` after the reset." },
            ];
    return { state: "page", reset: true, cursor: { file: pane + ".jsonl", offset: 1 }, modified_ms: Date.now() - 4100, items };
  };

  // `needs=spec`: the prototype's own Needs-you items, so its Running states can be compared.
  const specNeeds = () => [
    { key: "spec:rate", kind: "pane", seat: "worker-2", text: "rate-limited", detail: "codex usage limit · resets 22:30", choices: [], link: { to: "terminal", seat: "worker-2" }, raised_ms: Date.now() - 180000 },
    { key: "spec:csv", kind: "trigger", seat: "worker-1", text: "Assumption broke: the CSV library isn't in the bundle", ask: "from worker-1 · allow adding papaparse?", choices: [{ id: "allow", label: "Allow" }, { id: "reply", label: "Reply" }], link: null, raised_ms: Date.now() - 360000 },
  ];
  // `docs=spec`, `claims=spec`: the prototype's Files tab, its two documents and its declared files.
  if (q.get("claims") === "spec") {
    const files = { 8: ["src/reports/ReportTable.tsx"], 3: ["src/reports/stream.ts", "tests/stream.test.ts"], 6: ["src/reports/stream.ts"] };
    for (const e of fx.tasks.events) if (e.entry?.entry === "taken-up" && files[e.task]) e.entry.files = files[e.task];
  }
  const specDocs = q.get("docs") === "spec";

  const answers = {
    fleet_config: () => fx.config,
    fleet_next_config: () =>
      nf === "nofolder" ? { ...fx.config, target: "", target_path: "", branch: "", head: null } : nf ? { ...fx.config, dirty: 2, head: "a1b2c3d" } : fx.config,
    fleet_gate: () => gate(),
    fleet_gate_limits: () => ({ spend_usd: 25, time_min: 240, attempts: 3 }),
    fleet_set_seats: (a) => (a && a.seats ? { ...gate(), seats: a.seats } : gate()),
    fleet_pick_target: () => {
      if (nf === "folderr") throw "That folder isn’t a git repository.";
      return null;
    },
    fleet_set_target: (a) => a.path,
    fleet_roster: () => fx.roster,
    fleet_attention: () =>
      q.get("permission")
        ? fx.attention.map((a) => (a.pane === q.get("permission") ? { pane: a.pane, state: "permission", text: "Bash · git push origin pdf-export" } : a))
        : fx.attention,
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
      if (nf === "launcherr") throw { reason: "worker-2: codex is not logged in on this machine", torn_down: false };
      setTimeout(() => {
        for (const e of fx.feed) emit("fleet://event", e);
        for (const e of taskSet().events) emit("fleet://task", e);
        // `suspend=<seat>`: orch suspends that seat after launch (D-335).
        if (q.get("suspend")) emit("fleet://event", { seq: 9100, type: "seat-suspended", pane: q.get("suspend"), by: "orch", reason: "its block closed" });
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
      // `orderstate=empty|drafting|amend`: the prototype's Order states, in its words.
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
    worktree_docs: () => specDocs ? ["notes/large-exports.md", "design/export-flow.html"].map((path, i) => ({ path, kind: i ? "html" : "md", modified_ms: Date.now() - 600000, size: 800 })) : [{ path: "notes/pdf-export.md", kind: "md", modified_ms: Date.now() - 600000, size: 800 }],
    worktree_doc: () => specDocs ? "# Large exports: plan\n\nTables over 50k rows freeze the tab when built in memory. Two options:\n\n1. Stream rows to the file in chunks.\n2. Cap exports at 50k rows and say so.\n\n## Proposed check\n\n`npm test -- stream`" : "# PDF export\n\nThe button calls `GET /invoices/:id/pdf` and disables itself while the request runs.\n\n- streams the file\n- names it `invoice-<id>.pdf`",
    fleet_gate_hosts: () => (nf === "hosts" ? ["docs.rs", "localhost"] : []),
    fleet_worker_hosts: () => 11,
    fleet_seat_picks: () => ({}),
    // `needs=hang`: the first fetch never answers, so the panel shows loading (D-461).
    // `stopfirst=1`: the cap's first choice stops the block, so Enter must skip it (D-462).
    // `needs=fail`: the fetch is refused, so the panel shows the error row (D-461).
    needs_you_open: () => q.get("needs") === "none" ? [] : q.get("needs") === "spec" ? (launched ? specNeeds() : []) : q.get("needs") === "fail" ? Promise.reject(new Error("the hub socket is closed")) : q.get("needs") === "hang" ? new Promise(() => {}) : (launched ? [{ key: "limit:spend", kind: "limit", seat: null, text: "Spend reached $40.00 of $40.00", ask: "Block 3 stopped at its boundary.", choices: q.get("stopfirst") ? [{ id: "stop", label: "Stop block 3" }, { id: "raise-60", label: "Raise to $60" }] : [{ id: "raise-60", label: "Raise to $60" }, { id: "stop", label: "Stop block 3" }], link: null, raised_ms: Date.now() - 180000 }] : []),
    // `resolve=fail|hang`: a row's action fails with the hub's reason, or stays busy (D-461).
    needs_you_resolve: () => {
      if (q.get("resolve") === "fail") throw new Error("the cap was already raised");
      if (q.get("resolve") === "hang") return new Promise(() => {});
      // As the hub does: the resolved item leaves the open list.
      setTimeout(() => emit("fleet://needs-you", q.get("needs") === "spec" ? specNeeds().slice(0, 1) : []), 10);
      return null;
    },
    pane_chat: (a) => {
      // `chat=run|think|seat`: the D-310 prototype's own chat words, to measure against it.
      if (q.get("chat") && !a.cursor) return specChat(a.pane, q.get("chat"));
      // codex (worker-2) and opencode (worker-3) seats sit on a quiet open turn, so the hint shows.
      const quiet = a.pane === "worker-2" || a.pane === "worker-3";
      const modified = Date.now() - (quiet ? 62000 : 5000);
      if (a.cursor) return { state: "page", cursor: a.cursor, reset: false, items: [], modified_ms: modified };
      if (a.pane === "worker-4") return { state: "no_reader" };
      if (a.pane === "worker-2") {
        return { state: "page", reset: true, modified_ms: modified, cursor: { file: "rollout.jsonl", offset: 1 }, items: [
          { id: "u1:f0", kind: "fleet", from: "orch", to_all: false, text: "Take #3: the invoice page needs an Export PDF button that downloads the file." },
          { id: "a1", kind: "assistant", text: "Claimed #3. I'll touch `src/invoices/page.tsx` and `src/invoices/pdf.rs`." },
          { id: "c1", kind: "tool", name: "ran", what: "cargo test -p invoices pdf" },
          { id: "c1", kind: "tool_done", failed: true, output: "test pdf::streams_the_file ... FAILED\n1 failed" },
          { id: "f1", kind: "tool", name: "edited", what: "src/invoices/pdf.rs +1" },
          { id: "f1", kind: "tool_done", failed: false, output: "" },
          { id: "c2", kind: "tool", name: "ran", what: "cargo test -p invoices pdf" },
          { id: "c2", kind: "tool_done", failed: false, output: "4 passed" },
          { id: "a2", kind: "assistant", text: "Tests pass. Asking orch whether to keep the CSV export." },
          { id: "u2:f0", kind: "fleet", from: "orch", to_all: false, text: "Keep CSV; add PDF beside it." },
        ] };
      }
      if (a.pane === "worker-3") {
        return { state: "page", reset: true, modified_ms: modified, cursor: { file: "ses_1.jsonl", offset: 1 }, items: [
          { id: "9:f0", kind: "fleet", from: "orch", to_all: false, text: "Take #5: retries follow an exponential backoff capped at 6 hours." },
          { id: "m1.0", kind: "assistant", text: "On it. The schedule table lives in `src/webhooks/retry.rs`." },
          { id: "t1", kind: "tool", name: "read", what: "src/webhooks/retry.rs" },
          { id: "t1", kind: "tool_done", failed: false, output: "88 lines" },
          { id: "t2", kind: "tool", name: "edited", what: "src/webhooks/retry.rs" },
          { id: "t2", kind: "tool_done", failed: false, output: "" },
          { id: "t3", kind: "tool", name: "ran", what: "cargo test -p webhooks retry" },
        ] };
      }
      return {
        state: "page",
        cursor: { file: a.pane + ".jsonl", offset: 1 },
        reset: true,
        modified_ms: Date.now() - 5000,
        items: [
          { id: "1:f0", kind: "fleet", from: "orch", to_all: false, text: "Take #3: invoice page needs an Export PDF button that downloads the file." },
          { id: "2.0", kind: "assistant", text: "On it. I'll add the button to the **invoice header** and wire it to `GET /invoices/:id/pdf`:\n\n- disable it while the request runs\n- show the file name on success" },
          { id: "tu1", kind: "tool", name: "read", what: "src/invoices/InvoicePage.tsx" },
          { id: "tu1", kind: "tool_done", failed: false, output: "212 lines" },
          { id: "tu2", kind: "tool", name: "edited", what: "src/invoices/InvoicePage.tsx" },
          { id: "tu2", kind: "tool_done", failed: false, output: "" },
          { id: "tu3", kind: "tool", name: "ran", what: "npm test -- invoices" },
          { id: "tu3", kind: "tool_done", failed: true, output: "1 failing: button stays enabled during the request" },
          { id: "5:t", kind: "typed", text: "disable it while the request is in flight" },
          { id: "6.0", kind: "assistant", text: "Disabling the button while the download runs, then re-running the tests." },
          { id: "tu4", kind: "tool", name: "ran", what: "npm test -- invoices" },
          ...(q.get("table") ? [{ id: "7.0", kind: "assistant", text: "Where the blocks stand:\n\n| Block | Seat | Check |\n|---|---|---|\n| Export button | worker-1 | `npm test -- ExportButton` |\n| PDF endpoint | worker-2 | `cargo test -p invoices pdf` |\n| Retries | worker-3 | `cargo test -p webhooks retry` |" }] : []),
        ],
      };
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
    if (view === "continue-draft") {
      byText(".last-run .btn", "Continue this fleet").click();
      await until(() => document.querySelector(".chat-input__draftnote"), "the draft note");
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
      const rail = view.startsWith("task-") || view === "task" ? "tasks" : view.startsWith("review") || view.startsWith("history") ? "history" : view;
      const byGoal = view === "tasks-bygoal" || view === "tasksall" || view === "taskdone" || view === "task" || view.startsWith("task-");
      const allTab = () => byText(".task-tab", "All 6") || [...document.querySelectorAll(".task-tab")].find((e) => e.textContent.startsWith("All"));
      if (rail === "home") (await until(() => byText(".side__text", "Home")?.closest("button"), "the Home row")).click();
      else if (rail === "history") (await until(() => document.querySelector(".side__all"), "All runs")).click();
      else if (rail === "seat") {
        const want = q.get("seatpane") || "worker-1";
        (await until(() => [...document.querySelectorAll(".ctab")].find((e) => e.textContent.trim().startsWith(want)), "the seat tab " + want)).click();
        if (q.get("expand")) {
          await until(() => document.querySelector(".seat-view .chat__work-sum"), "a tool row");
          await wait(800);
          for (const d of document.querySelectorAll(".seat-view details.chat__work")) d.open = true;
        }
      }
      else if (rail !== "terminals") {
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
      (await until(() => document.querySelector(".seat-view .composer__input"), "the composer")).focus();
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
    // `typed=<text>`: that text in the chat's composer, unsent (D-316's `/` menu with `typed=/`).
    if (q.get("typed")) {
      const box = await until(() => document.querySelector(".seat-view:not(.is-hidden) .chat-input__box, .chat-input__box"), "the composer");
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(box, q.get("typed"));
      box.dispatchEvent(new Event("input", { bubbles: true }));
      await wait(300);
    }
    if (q.get("ptab")) (await until(() => byText(".ptab", q.get("ptab")) || [...document.querySelectorAll(".ptab")].find((e) => e.textContent.startsWith(q.get("ptab"))), "the panel tab " + q.get("ptab"))).click();
    if (q.get("shelveask")) (await until(() => byText(".order__foot button", "Shelve"), "Shelve")).click();
    if (q.get("btab")) (await until(() => byText(".btab", q.get("btab")), "the strip tab " + q.get("btab"))).click();
    if (q.get("fold")) (await until(() => document.querySelector(".btabs .ghost"), "the fold chevron")).click();
    if (q.get("sboff")) (await until(() => document.querySelector('[aria-label="Hide sidebar (⌘B)"]'), "the sidebar icon")).click();
    if (q.get("rpoff")) (await until(() => document.querySelector('[aria-label="Hide panel"]'), "the panel icon")).click();
    await wait(1500);
    if (unstubbed.size) console.error("SHOT-FAILED unstubbed " + [...unstubbed].join(","));
    else console.log("SHOT-READY");
  }
  window.addEventListener("DOMContentLoaded", () => {
    document.head.insertAdjacentHTML("beforeend", "<style>html, html * { pointer-events: none !important; }</style>");
    return drive().catch((e) => console.error("SHOT-FAILED " + e.message));
  });
})();
