// Writes fixtures.json: what the stubbed Tauri commands answer. Shapes follow ui/src/fleet/types.ts.
// usage: ~/.bun/bin/bun scripts/ui-shots/gen-fixtures.ts > scripts/ui-shots/fixtures.json

export const NOW = Date.UTC(2026, 11, 1, 10, 30, 0);
const ago = (min: number) => NOW - min * 60_000;

const TARGET = "/Users/demo/projects/ledgerline";
const LIVE = "2026-12-01T09-40-00Z";
const A1 = "2026-11-28T14-02-11Z";
const A2 = "2026-11-29T09-15-40Z";
const B1 = "2026-11-25T16-30-05Z";
const SESSION = "s-9f3a1c";
const PANES = ["orch", "worker-1", "worker-2", "worker-3", "worker-4"];

const SEATS = [
  { pane: "orch", harness: "claude", mark: "CC", model: "claude-opus-4-7" },
  { pane: "worker-1", harness: "claude", mark: "CC", model: "claude-sonnet-4-6" },
  { pane: "worker-2", harness: "codex", mark: "CX", model: "gpt-5.1-codex" },
  { pane: "worker-3", harness: "opencode", mark: "OC", model: "deepseek-v3.2" },
  { pane: "worker-4", harness: "cursor", mark: "CR", model: "composer-1" },
];

let seq = 0;
const chain = (task: number, from: string, at: number, entry: unknown) => ({
  seq: ++seq,
  type: "chain",
  task,
  from,
  at,
  run: LIVE,
  lineage: LIVE,
  entry,
});

const block = (kind: string, outcome: string, extra: Record<string, unknown> = {}) => ({
  kind,
  outcome,
  technical: [],
  vision: [],
  ...extra,
});

const events = [
  chain(1, "operator", ago(48), {
    entry: "opened",
    block: block("goal", "An invoice can be exported as a PDF from the API and from the invoice page", {
      vision: ["The PDF matches what the customer sees on screen", "Export works for invoices with 200 line items"],
    }),
  }),
  chain(2, "orch", ago(46), {
    entry: "opened",
    block: block("task", "GET /invoices/:id/pdf returns a valid PDF for a paid invoice", {
      technical: ["Use the existing renderer in billing/render.rs", "Content-Type application/pdf"],
      vision: ["A paid invoice downloads and opens in Preview"],
      owner: "worker-1",
      parent: 1,
      reviewer: "worker-2",
      instructions: "Start from the renderer; do not add a new dependency.",
    }),
  }),
  chain(3, "orch", ago(46), {
    entry: "opened",
    block: block("task", "Invoice page has an Export PDF button that downloads the file", {
      technical: ["Button in InvoiceHeader", "Disabled while the request is running"],
      vision: ["One click downloads; errors show inline"],
      owner: "worker-2",
      parent: 1,
      reviewer: "worker-1",
    }),
  }),
  chain(4, "operator", ago(44), {
    entry: "opened",
    block: block("goal", "Failed webhook deliveries are retried and never lost", {
      vision: ["A customer endpoint that is down for an hour still receives every event"],
    }),
  }),
  chain(5, "orch", ago(43), {
    entry: "opened",
    block: block("task", "Retries follow an exponential backoff schedule capped at 6 hours", {
      technical: ["Schedule lives in webhooks/backoff.rs", "Jitter of up to 10 percent"],
      vision: ["Attempt times are predictable and tested"],
      owner: "worker-3",
      parent: 4,
      reviewer: "worker-1",
    }),
  }),
  chain(6, "orch", ago(43), {
    entry: "opened",
    block: block("task", "Deliveries that exhaust their retries land in a dead-letter table", {
      technical: ["Migration adds webhook_dead_letters"],
      vision: ["Nothing is dropped silently"],
      owner: "worker-4",
      parent: 4,
      reviewer: "worker-3",
    }),
  }),
  chain(7, "orch", ago(30), {
    entry: "opened",
    block: block("task", "Invoice list shows the export state of each invoice", {
      vision: ["Exported invoices carry a small PDF marker"],
      parent: 1,
    }),
  }),

  chain(2, "worker-1", ago(41), { entry: "taken-up", note: "reading billing/render.rs first" }),
  chain(2, "worker-1", ago(22), {
    entry: "receipt",
    check: "cargo test -p billing pdf",
    status: "exit 0",
    branch: `fleet/${SESSION}/worker-1`,
    commit: "a41c9e2",
    uncommitted: false,
    accepted: true,
    tail: "test pdf::paid_invoice_downloads ... ok\ntest pdf::large_invoice_200_lines ... ok\n\ntest result: ok. 7 passed; 0 failed",
  }),
  chain(2, "worker-1", ago(21), { entry: "status", status: "done", note: "endpoint and tests on the branch" }),
  chain(2, "worker-2", ago(18), { entry: "reviewed", met: true, reason: "Downloaded a paid and a 200-line invoice; both open.", requested: true }),

  chain(3, "worker-2", ago(40), { entry: "taken-up", note: null }),
  chain(3, "worker-2", ago(19), {
    entry: "receipt",
    check: "npm test -- InvoiceHeader",
    status: "exit 1",
    branch: `fleet/${SESSION}/worker-2`,
    commit: "7be03d1",
    uncommitted: false,
    accepted: false,
    tail: "FAIL InvoiceHeader.test.tsx\n  x button is disabled while the request runs\n    expected disabled, received enabled",
  }),
  chain(3, "worker-2", ago(17), { entry: "status", status: "done", note: "button wired, one test still red" }),
  chain(3, "worker-1", ago(12), {
    entry: "reviewed",
    met: false,
    reason: "The button stays enabled during the request, so a double click starts two downloads.",
    requested: true,
  }),
  chain(3, "orch", ago(11), { entry: "status", status: "in-progress", note: "sent back to worker-2 for the disabled state" }),

  chain(5, "worker-3", ago(38), { entry: "taken-up", note: "starting with the schedule table" }),
  chain(5, "worker-3", ago(9), {
    entry: "receipt",
    check: "cargo test -p webhooks backoff",
    status: "exit 0",
    branch: `fleet/${SESSION}/worker-3`,
    commit: "c0d8f55",
    uncommitted: false,
    accepted: true,
    tail: "test backoff::capped_at_six_hours ... ok\n\ntest result: ok. 5 passed; 0 failed",
  }),
  chain(5, "worker-3", ago(7), { entry: "commented", text: "Jitter is seeded per delivery so tests stay deterministic." }),

  chain(6, "orch", ago(14), { entry: "status", status: "planned", note: "assigned to worker-4" }),
  chain(6, "worker-4", ago(13), { entry: "taken-up", note: null }),
  chain(7, "worker-1", ago(5), { entry: "flagged", reason: "Overlaps the PDF button task; the marker needs the export state first." }),

  chain(8, "orch", ago(36), {
    entry: "opened",
    block: block("task", "Webhook payloads carry a stable event id", {
      technical: ["Event id is a UUID assigned at enqueue"],
      vision: ["A receiver can deduplicate retries"],
      owner: "worker-1",
      parent: 4,
      reviewer: "worker-2",
    }),
  }),
  chain(8, "worker-1", ago(34), { entry: "taken-up", note: null }),
  chain(8, "worker-1", ago(28), {
    entry: "receipt",
    check: "cargo test -p webhooks event_id",
    status: "exit 0",
    commit: "5c2e9b4",
    uncommitted: false,
    accepted: true,
    tail: "test event_id::stable_across_retries ... ok\n\ntest result: ok. 3 passed; 0 failed",
  }),
  chain(8, "worker-2", ago(25), { entry: "reviewed", met: true, reason: "Retried deliveries keep the same id.", requested: true }),
];

const closeNow = [3, 5, 8].map((task, i) => chain(task, "orch", ago(4 - i), { entry: "status", status: "done", note: null }));

const stageGit = [
  { commit: "a41c9e2", known: true, in_integration: true, in_trunk: true },
  { commit: "7be03d1", known: true, in_integration: false, in_trunk: false },
  { commit: "c0d8f55", known: true, in_integration: true, in_trunk: false },
  { commit: "5c2e9b4", known: true, in_integration: true, in_trunk: false },
];

const msg = (id: string, from: string, to: string, body: string, at: number) => ({
  seq: ++seq,
  type: "message",
  id,
  from,
  to,
  body,
  accepted: to !== "operator",
  _at: at,
});

const feed = [
  ...SEATS.map((s) => ({
    seq: ++seq,
    type: "pane-state",
    pane: s.pane,
    from: "spawning",
    to: "live",
    harness: s.harness,
    mark: s.mark,
    model: s.model,
  })),
  { seq: ++seq, type: "notice", level: "info", text: `working in ${TARGET} on branch main` },
  msg("m1", "operator", "orch", "Two goals today: PDF export and webhook retries. Keep the webhook work off the invoice code.", ago(47)),
  msg("m2", "orch", "worker-1", "Task 2: the PDF endpoint. Start from billing/render.rs and do not add a dependency.", ago(46)),
  msg("m3", "orch", "worker-2", "Task 3: the Export PDF button. worker-1 owns the endpoint it will call.", ago(46)),
  msg("m4", "worker-1", "orch", "Endpoint is on my branch with tests; marked done and asked worker-2 to review.", ago(21)),
  msg("m5", "worker-3", "orch", "Backoff schedule passes its tests. Jitter is seeded per delivery.", ago(9)),
  msg("m6", "orch", "operator", "Task 3 came back not met: the button stays enabled during the request. worker-2 is fixing it.", ago(11)),
].map(({ _at, ...e }) => e);

const counts = (o: Partial<Record<string, number>> = {}) => ({
  claimed: 0,
  accepted: 0,
  receipt_only: 0,
  receipts_ok: 0,
  receipts_other: 0,
  reviews_met: 0,
  reviews_rework: 0,
  reviews_given: 0,
  released: 0,
  handoffs: 0,
  sent_clear: 0,
  sent_compact: 0,
  ...o,
});
const sum = (list: ReturnType<typeof counts>[]) => {
  const t = counts();
  for (const c of list) for (const k of Object.keys(t) as (keyof typeof t)[]) t[k] += c[k];
  return t;
};
const seat = (s: (typeof SEATS)[number], a: ReturnType<typeof counts>, b: ReturnType<typeof counts>) => ({
  pane: s.pane,
  harness: s.harness,
  model: s.model,
  total: sum([a, b]),
  runs: [
    { run: A1, counts: a },
    { run: A2, counts: b },
  ],
});
const tok = (input: number, output: number, cache_read = 0, cache_write = 0, total = 0, reasoning = 0) => ({
  total,
  input,
  output,
  cache_read,
  cache_write,
  reasoning,
});
const money = (usd: number | null, note: string | null, tokens: ReturnType<typeof tok>) => ({ usd, note, tokens });

const scoreboardA = {
  id: A2,
  lineage: A1,
  live: false,
  runs: [
    { id: A1, started_ms: ago(3 * 24 * 60 + 500) },
    { id: A2, started_ms: ago(2 * 24 * 60 + 300) },
  ],
  board: {
    runs: [A1, A2],
    seats: [
      seat(SEATS[0], counts({ handoffs: 1, sent_clear: 2, sent_compact: 1, reviews_given: 1 }), counts({ handoffs: 1, sent_clear: 1 })),
      seat(
        SEATS[1],
        counts({ claimed: 3, accepted: 2, receipt_only: 1, receipts_ok: 3, reviews_met: 1, reviews_given: 1 }),
        counts({ claimed: 2, accepted: 2, receipts_ok: 2, reviews_met: 1, reviews_rework: 1, reviews_given: 2 }),
      ),
      seat(
        SEATS[2],
        counts({ claimed: 2, accepted: 1, receipt_only: 1, receipts_ok: 1, receipts_other: 1, reviews_given: 1, reviews_rework: 1 }),
        counts({ claimed: 2, accepted: 1, receipt_only: 1, receipts_ok: 2, released: 1, reviews_met: 1, reviews_given: 1 }),
      ),
      seat(
        SEATS[3],
        counts({ claimed: 2, accepted: 2, receipts_ok: 2 }),
        counts({ claimed: 3, accepted: 2, receipt_only: 1, receipts_ok: 2, receipts_other: 1, sent_compact: 1 }),
      ),
      seat(
        SEATS[4],
        counts({ claimed: 1, receipt_only: 1, receipts_other: 1 }),
        counts({ claimed: 2, accepted: 1, receipt_only: 1, receipts_ok: 1, released: 1 }),
      ),
    ],
  },
  spend: [
    {
      pane: "worker-1",
      harness: "claude",
      model: "claude-sonnet-4-6",
      state: "read",
      unit: "USD at the vendor's own price",
      priced: true,
      note: null,
      total: money(6.82, null, tok(1_240_000, 188_000, 9_400_000, 610_000)),
      runs: [
        { run: A1, added: money(3.41, null, tok(610_000, 92_000, 4_800_000, 300_000)) },
        { run: A2, added: money(3.41, null, tok(630_000, 96_000, 4_600_000, 310_000)) },
      ],
      compactions: 1,
    },
    {
      pane: "worker-2",
      harness: "codex",
      model: "gpt-5.1-codex",
      state: "read",
      unit: "tokens as the vendor counts them",
      priced: false,
      note: "codex writes no price, so only tokens are shown",
      total: money(null, "no price written", tok(0, 0, 0, 0, 2_960_000)),
      runs: [
        { run: A1, added: money(null, "no price written", tok(0, 0, 0, 0, 1_400_000)) },
        { run: A2, added: money(null, "no price written", tok(0, 0, 0, 0, 1_560_000)) },
      ],
      compactions: 0,
    },
    {
      pane: "worker-3",
      harness: "opencode",
      model: "deepseek-v3.2",
      state: "read",
      unit: "USD at the provider's price",
      priced: true,
      note: null,
      total: money(1.04, null, tok(2_100_000, 240_000, 6_000_000, 0, 0, 90_000)),
      runs: [
        { run: A1, added: money(0.48, null, tok(900_000, 100_000, 2_600_000, 0, 0, 40_000)) },
        { run: A2, added: money(0.56, null, tok(1_200_000, 140_000, 3_400_000, 0, 0, 50_000)) },
      ],
      compactions: 0,
    },
    {
      pane: "worker-4",
      harness: "cursor",
      model: "composer-1",
      state: "gap",
      gap: { kind: "unavailable", why: "cursor does not write a per-call record" },
    },
  ],
  errors: [],
};

const scoreboardLive = {
  ...scoreboardA,
  id: LIVE,
  lineage: LIVE,
  live: true,
  runs: [{ id: LIVE, started_ms: ago(50) }],
  board: {
    runs: [LIVE],
    seats: SEATS.map((s, i) =>
      seat(s, counts(), counts()) && {
        pane: s.pane,
        harness: s.harness,
        model: s.model,
        total: [
          counts({ handoffs: 0, sent_clear: 1 }),
          counts({ claimed: 1, accepted: 1, receipts_ok: 1, reviews_given: 1, reviews_met: 0 }),
          counts({ claimed: 1, receipt_only: 1, receipts_other: 1, reviews_given: 1, reviews_met: 1 }),
          counts({ claimed: 1, receipts_ok: 1, receipt_only: 1 }),
          counts(),
        ][i],
        runs: [
          {
            run: LIVE,
            counts: [
              counts({ sent_clear: 1 }),
              counts({ claimed: 1, accepted: 1, receipts_ok: 1, reviews_given: 1 }),
              counts({ claimed: 1, receipt_only: 1, receipts_other: 1, reviews_given: 1, reviews_met: 1 }),
              counts({ claimed: 1, receipts_ok: 1, receipt_only: 1 }),
              counts(),
            ][i],
          },
        ],
      },
    ),
  },
  spend: [],
};

const scoreboardB = {
  ...scoreboardA,
  id: B1,
  lineage: B1,
  runs: [{ id: B1, started_ms: ago(6 * 24 * 60) }],
  board: {
    runs: [B1],
    seats: SEATS.map((s, i) => ({
      pane: s.pane,
      harness: ["claude", "claude", "claude", "claude", "claude"][i],
      model: "claude-sonnet-4-6",
      total: counts(i === 0 ? { handoffs: 1, sent_clear: 1 } : { claimed: 2, accepted: 1, receipt_only: 1, receipts_ok: 2 }),
      runs: [{ run: B1, counts: counts(i === 0 ? { handoffs: 1, sent_clear: 1 } : { claimed: 2, accepted: 1, receipt_only: 1, receipts_ok: 2 }) }],
    })),
  },
  spend: [],
};

const goals = {
  id: A2,
  groups: [
    { goal: 1, title: "An invoice can be exported as a PDF", tasks: 5, accepted: 4, rework_rounds: 1, receipt_only: 1, seats: ["worker-1", "worker-2"], tokens: { input: 1_900_000, output: 260_000 } },
    { goal: 2, title: "Failed webhook deliveries are retried", tasks: 4, accepted: 2, rework_rounds: 1, receipt_only: 2, seats: ["worker-3", "worker-4"], tokens: null },
    { goal: null, title: null, tasks: 1, accepted: 1, rework_rounds: 0, receipt_only: 0, seats: ["worker-1"], tokens: { input: 80_000, output: 9_000 } },
  ],
  unattributed: [{ pane: "orch", tokens: { input: 310_000, output: 41_000 } }],
  errors: [],
};

const run = (id: string, label: string, started: number, ended: number | undefined, extra: Record<string, unknown> = {}) => ({
  id,
  label,
  target: TARGET,
  started_ms: started,
  ...(ended ? { ended_ms: ended } : {}),
  events: 120,
  messages: 31,
  tasks: 9,
  bytes: 184_000,
  transcripts: 5,
  sessions: A1,
  reopened: 0,
  state: "archived",
  ...extra,
});

const runs = [
  run(LIVE, "", ago(50), undefined, { events: 22, messages: 6, tasks: 7, transcripts: 0, sessions: LIVE, state: "running" }),
  run(A2, "pdf export, second pass", ago(2 * 24 * 60 + 300), ago(2 * 24 * 60 + 40), { parent: A1, messages: 52, events: 210, tasks: 12 }),
  run(A1, "pdf export and webhooks", ago(3 * 24 * 60 + 500), ago(3 * 24 * 60 + 120), { reopened: 1, messages: 21, events: 96, tasks: 8 }),
  run(B1, "ledger migration", ago(6 * 24 * 60), ago(6 * 24 * 60 - 190), { sessions: B1, cannot_reopen: "worker-4 ran a harness that is no longer installed", tasks: 8 }),
];

const model = (slug: string, display_name: string) => ({ slug, display_name });
const harness = (name: string, o: Record<string, unknown>) => ({
  name,
  orchestrator: name === "claude",
  invoked: name,
  status: "logged-in",
  account: "plan login",
  reason: null,
  caveat: "A passing check shows a credential exists, not that it has quota left.",
  guidance: null,
  version: "1.0.0",
  provider: null,
  models: [],
  readings_agree: true,
  resolved: `/usr/local/bin/${name}`,
  ...o,
});

const gate = {
  harnesses: [
    harness("claude", { account: "subscription login", version: "2.1.4", models: [model("opus", "Opus 4.7"), model("sonnet", "Sonnet 4.6")] }),
    harness("codex", { account: "ChatGPT login", version: "0.58.0", models: [model("gpt-5.1-codex", "GPT-5.1 Codex")] }),
    harness("opencode", { account: "provider API key", version: "1.4.2", provider: "deepseek", models: [model("beam-free", "Beam Free")] }),
    harness("cursor", { account: "Cursor login", version: "2025.11", models: [model("auto", "Auto")] }),
  ],
  seats: {
    orch: { harness: "claude", model: "opus" },
    workers: [
      { harness: "claude", model: "sonnet" },
      { harness: "codex", model: "gpt-5.1-codex" },
      { harness: "opencode", model: "beam-free" },
      { harness: "cursor", model: "auto" },
    ],
  },
  verdict: {
    refusals: [],
    cost: [
      { seats: "orchestrator and worker seat 1", harness: "claude", sentence: "runs on your subscription plan" },
      { seats: "worker seat 2", harness: "codex", sentence: "runs on your ChatGPT plan" },
      { seats: "worker seat 3", harness: "opencode", sentence: "bills your deepseek API key per token" },
      { seats: "worker seat 4", harness: "cursor", sentence: "runs on your Cursor plan" },
    ],
    fallbacks: [],
    plan_seats: "4 seats spend your plans",
  },
  harnesses_with_a_login: ["claude", "codex", "opencode", "cursor"],
};

const config = {
  target: "ledgerline",
  target_path: TARGET,
  branch: "main",
  lead_model: "claude-opus-4-7",
  gate: "worker work lands on branches; nothing merges without you",
};

const sha = (s: string) => s.padEnd(40, "0");
const integration = {
  session: SESSION,
  worktree: `${TARGET}/.fleetor/integration`,
  git: true,
  trunk: { name: "main", tip: sha("3d2f6a1") },
  detached: false,
  trunk_fallback: false,
  integration: { name: `fleet/${SESSION}/integration`, tip: sha("8e51b07") },
  integration_vs_trunk: { ahead: 5, behind: 0 },
  trunk_merge: { state: "clean" },
  rows: [
    {
      slot: 1,
      branch: `fleet/${SESSION}/worker-1`,
      exists: true,
      tip: sha("a41c9e2"),
      vs_trunk: { ahead: 3, behind: 0 },
      vs_integration: { ahead: 0, behind: 0 },
      in_integration: true,
      receipt: { commit: "a41c9e2", known: true, at_tip: true, in_integration: true },
      prediction: null,
    },
    {
      slot: 2,
      branch: `fleet/${SESSION}/worker-2`,
      exists: true,
      tip: sha("7be03d1"),
      vs_trunk: { ahead: 2, behind: 1 },
      vs_integration: { ahead: 2, behind: 3 },
      in_integration: false,
      receipt: { commit: "7be03d1", known: true, at_tip: true, in_integration: false },
      prediction: { state: "conflict", paths: ["ui/src/InvoiceHeader.tsx", "ui/src/invoice.css"] },
    },
    {
      slot: 3,
      branch: `fleet/${SESSION}/worker-3`,
      exists: true,
      tip: sha("e5a7310"),
      vs_trunk: { ahead: 5, behind: 0 },
      vs_integration: { ahead: 1, behind: 0 },
      in_integration: false,
      receipt: { commit: "c0d8f55", known: true, at_tip: false, in_integration: true },
      prediction: { state: "clean" },
    },
    {
      slot: 4,
      branch: `fleet/${SESSION}/worker-4`,
      exists: true,
      tip: sha("3d2f6a1"),
      vs_trunk: { ahead: 0, behind: 0 },
      vs_integration: { ahead: 0, behind: 3 },
      in_integration: false,
      receipt: null,
      prediction: null,
    },
  ],
};

const noBranch = { ...integration, integration: null, integration_vs_trunk: null, trunk_merge: null };
const [w1, w2, w3, w4] = integration.rows;
const ready3 = { ...w3, tip: sha("c0d8f55"), vs_integration: { ahead: 4, behind: 0 }, receipt: { commit: "c0d8f55", known: true, at_tip: true, in_integration: false } };
const integrationVariants = {
  ready: { ...integration, rows: [w1, { ...w2, prediction: { state: "clean" } }, ready3, w4] },
  quiet: { ...integration, rows: [w1, w4] },
  conflict: { ...integration, trunk_merge: { state: "conflict", paths: ["billing/render.rs"] } },
  level: { ...integration, integration_vs_trunk: { ahead: 0, behind: 0 }, trunk_merge: null },
  detached: { ...integration, trunk: null, detached: true, integration_vs_trunk: null, trunk_merge: null },
  none: { ...noBranch, rows: [] },
};

const roster = [
  { pane: "orch", state: "live" },
  { pane: "worker-1", state: "live", context: { used_tokens: 96_000, window_tokens: 200_000, pct: 48 } },
  { pane: "worker-2", state: "live", context: { used_tokens: 61_000, window_tokens: 272_000, pct: 22 } },
  { pane: "worker-3", state: "live", context: { used_tokens: 142_000, window_tokens: 164_000, pct: 87 } },
  { pane: "worker-4", state: "live" },
  { pane: "operator", state: "present" },
];

const attention = [
  { pane: "orch", state: "quiet", quiet_ms: 95_000 },
  { pane: "worker-1", state: "quiet", quiet_ms: 310_000 },
  { pane: "worker-2", state: "working" },
  { pane: "worker-3", state: "working" },
  { pane: "worker-4", state: "rate-limited", error: "rate_limit", text: "usage limit reached; resets at 14:00" },
];

const call = (min: number, tool: string, what: string) => ({ at: ago(min), tool, what });
const timeline = {
  2: [
    {
      kind: "actions",
      at: ago(41),
      by: "worker-1",
      harness: "claude-code",
      calls: [
        call(40.9, "read", "billing/"),
        call(40.8, "ran", "ls billing"),
        call(40.5, "read", "billing/render.rs"),
        call(39, "edited", "billing/pdf.rs"),
        call(38, "ran", "cargo check -p billing"),
        call(37, "edited", "billing/pdf.rs"),
        call(36, "edited", "billing/routes.rs"),
        call(35, "ran", "cargo test -p billing pdf"),
        call(34, "read", "billing/tests/pdf.rs"),
        call(33, "edited", "billing/tests/pdf.rs"),
        call(32, "ran", "cargo test -p billing pdf"),
        call(31, "ran", "git add billing"),
        call(30.5, "ran", 'git commit -m "render the invoice PDF endpoint"'),
        call(30.2, "ran", "git log --oneline -3"),
      ],
    },
    { kind: "commit", at: ago(30), by: "worker-1", hash: "0ef0436", subject: "render the invoice PDF endpoint", added: 61, removed: 4 },
  ],
  6: [
    { kind: "actions", at: ago(13), by: "worker-4", harness: "cursor", calls: null },
    { kind: "commit", at: ago(8), by: "worker-4", hash: "7d2a9b4", subject: "add webhook_dead_letters migration", added: 22, removed: 3 },
  ],
  3: [
    { kind: "message", seq: 101, at: ago(41), from: "orch", to: "worker-2", body: "take #3, reviewer will be worker-1", accepted: true },
    { kind: "commit", at: ago(35), by: "worker-2", hash: "3c91a0e", subject: "add Export PDF button to InvoiceHeader", added: 34, removed: 2 },
    { kind: "commit", at: ago(24), by: "worker-2", hash: "7be03d1", subject: "disable the button while the request runs", added: 9, removed: 1 },
    { kind: "message", seq: 102, at: ago(16), from: "orch", to: "worker-1", body: "review #3 on worker-2's branch @ 7be03d1", accepted: true },
  ],
};

const pty = Object.fromEntries(
  PANES.map((p) => [
    p,
    [
      `\x1b[2m$ ${p === "orch" ? "claude" : "agent"} in ${TARGET}\x1b[0m`,
      "",
      p === "orch"
        ? "\x1b[33m>\x1b[0m Task 3 came back not met. Sending it back to worker-2."
        : "\x1b[33m>\x1b[0m Running the check before I post a receipt.",
      "  cargo test -p billing pdf",
      "  \x1b[32mtest result: ok. 7 passed; 0 failed\x1b[0m",
      "",
    ].join("\r\n"),
  ]),
);

const wilson = (k: number, n: number) => {
  const z2 = 1.96 * 1.96;
  const p = k / n;
  const d = 1 + z2 / n;
  const c = (p + z2 / (2 * n)) / d;
  const h = (1.96 * Math.sqrt((p * (1 - p)) / n + z2 / (4 * n * n))) / d;
  return { pct: p * 100, lo: Math.max(0, (c - h) * 100), hi: Math.min(100, (c + h) * 100) };
};
const measure = (k: number, n: number) => ({ k, n, interval: n >= 5 ? wilson(k, n) : null });
type Cost = { state: "priced"; usd: number } | { state: "tokens-only" | "not-comparable" | "not-available" };
const MIN = 60_000;
const setupRow = (
  role: "orch" | "worker",
  harness: string,
  model: string,
  n: number,
  confirmed: number,
  rework: number | null,
  gap: number | null,
  touched: number,
  total: number,
  cost: Cost,
  medianMin: number | null,
) => ({
  role,
  harness,
  model,
  n,
  runs: Math.ceil(n / 2.25),
  enough: n >= 5,
  confirmed: measure(confirmed, n),
  rework: rework === null ? null : measure(rework, n),
  check_gap: gap === null ? null : measure(gap, n),
  interventions: { total, per_task: total / n, k: touched, n },
  cost,
  median_ms: medianMin === null ? null : medianMin * MIN,
});
const confirmedBand = (rows: ReturnType<typeof setupRow>[]) => {
  const ivs = rows.filter((r) => r.role === "worker" && r.enough).map((r) => r.confirmed.interval!);
  const lo = Math.max(...ivs.map((i) => i.lo));
  const hi = Math.min(...ivs.map((i) => i.hi));
  return ivs.length >= 2 && lo <= hi ? { setups: ivs.length, lo, hi } : null;
};
const setupsOf = (rows: ReturnType<typeof setupRow>[]) => ({
  rows,
  tasks: rows.filter((r) => r.role === "worker").reduce((a, r) => a + r.n, 0),
  overlap: confirmedBand(rows),
  repos: ["dubhacks26", "harness-test"],
  lineages: 4,
  errors: [],
});
const setups = setupsOf([
  setupRow("orch", "claude", "opus", 3, 2, null, null, 2, 2, { state: "not-available" }, null),
  setupRow("worker", "claude", "sonnet", 9, 7, 3, 1, 4, 4, { state: "priced", usd: 0.31 }, 11),
  setupRow("worker", "opencode", "beam-free", 7, 4, 2, 0, 5, 5, { state: "tokens-only" }, 16),
  setupRow("worker", "codex", "gpt-5.6-terra", 5, 4, 1, 1, 2, 2, { state: "not-comparable" }, 9),
  setupRow("worker", "cursor", "auto", 3, 2, 1, 0, 1, 1, { state: "not-available" }, 14),
]);
const setupsEarly = setupsOf([
  setupRow("worker", "claude", "sonnet", 4, 3, 1, 0, 2, 2, { state: "priced", usd: 0.31 }, 11),
  setupRow("worker", "opencode", "beam-free", 4, 2, 2, 0, 1, 1, { state: "tokens-only" }, 16),
  setupRow("worker", "cursor", "auto", 3, 2, 1, 0, 1, 1, { state: "not-available" }, 14),
]);

const teamRow = (
  name: string,
  seats: number,
  runs: number,
  n: number,
  confirmed: number,
  rework: number,
  touched: number,
  total: number,
  cost: Cost,
) => ({
  name,
  seats,
  runs,
  n,
  enough: n >= 5,
  confirmed: measure(confirmed, n),
  rework: measure(rework, n),
  interventions: { total, per_task: total / n, k: touched, n },
  cost,
});
const teams = {
  rows: [
    teamRow("opus orch + 4\u00d7 sonnet", 5, 4, 22, 17, 5, 9, 9, { state: "priced", usd: 0.31 }),
    teamRow("opus orch + 4\u00d7 beam-free", 5, 2, 11, 7, 4, 6, 5.5, { state: "tokens-only" }),
    teamRow("opus orch + 2\u00d7 sonnet + 2\u00d7 codex", 5, 1, 4, 3, 1, 2, 2, { state: "not-comparable" }),
  ],
  tasks: 37,
  repos: ["dubhacks26", "harness-test"],
  lineages: 4,
  errors: [],
};

const line = (task: number, title: string, outcome: string, open = false) => ({
  task,
  title,
  outcome,
  run: LIVE,
  open_in_app: open,
});
const sonnetDetail = {
  n: 9,
  tasks: [
    line(14, "parser reports unknown keys", "confirmed-after-rework", true),
    line(12, "parser: lexer keeps line numbers", "confirmed", true),
    line(9, "config loader reads nested tables", "confirmed"),
    line(8, "parser accepts empty arrays", "confirmed"),
    line(6, "parser accepts trailing commas", "confirmed"),
    line(5, "config keys are lowercase", "needed-rework"),
    line(4, "error messages name the file", "confirmed-after-rework"),
    line(3, "drop the legacy flag parser", "dropped"),
    line(2, "cli prints the version", "confirmed"),
  ],
  context: {
    tasks: 9,
    messages: 14,
    messages_per_task: 14 / 9,
    clears_compacts: 1,
    clears_compacts_per_task: 1 / 9,
    survival: { state: "collecting" },
  },
  reviewer: { gave: 6, met: 5, contradicted: 1, first: { task: 9, how: "reopened" } },
  guardrail: {
    state: "read",
    blocks: 2,
    tasks: 9,
    latest: { task: 5, what: "write outside worktree refused", at_ms: Date.UTC(2026, 11, 1, 14, 2) },
  },
  availability: {
    state: "read",
    rate_limited_ms: 12 * 60_000,
    errored_ms: 0,
    exited: 1,
    runs: 4,
    share: 0.04,
  },
  head_to_head: [
    {
      task: 12,
      title: "lexer keeps line numbers",
      this: "sonnet",
      other: "opus",
      this_what: "met first review",
      other_what: "needed 1 rework",
    },
  ],
};
const plainDetail = {
  ...sonnetDetail,
  n: 3,
  tasks: sonnetDetail.tasks.slice(0, 3),
  head_to_head: [],
  guardrail: { state: "not-available" },
  availability: { state: "collecting" },
};

console.log(
  JSON.stringify(
    {
      now: NOW,
      config,
      gate,
      runs,
      roster,
      attention,
      feed,
      tasks: { live: true, target: TARGET, run: LIVE, lineage: LIVE, events },
      tasksEmpty: { live: true, target: TARGET, run: LIVE, lineage: LIVE, events: [...events, ...closeNow] },
      idleTasks: { live: false, target: TARGET, run: null, lineage: null, events: [] },
      integration,
      stageGit,
      integrationVariants,
      timeline,
      scoreboard: { live: scoreboardLive, [A1]: scoreboardA, [A2]: scoreboardA, [B1]: scoreboardB },
      goals,
      setups: { default: setups, early: setupsEarly },
      teams: { default: teams },
      setupDetails: { sonnet: sonnetDetail, default: plainDetail },
      pty,
    },
    null,
    1,
  ),
);
