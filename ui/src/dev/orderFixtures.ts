import type { Amendment, OrderBody, OrderView } from "../order/types";

type Sample = Omit<OrderView, "page" | "revision">;

const at = (hours: number, minutes: number) => new Date(2026, 11, 23, hours, minutes).getTime();

const drafting: Sample = {
  status: "drafting",
  draft: 3,
  drafted_at: at(14, 2),
  approved: null,
  intent: { purpose: "Let analysts take report data into a spreadsheet.", end_state: null },
  body: {
    check: "npm test -- reports/export",
    suggested_end_state: "every report table has Export CSV, which downloads exactly the rows on screen.",
    situation:
      "Scouts found one table component, `ReportTable`, used by all seven reports. Filtering is client-side in `useReportRows`; `papaparse` is already a dependency.",
    assumptions: [
      { text: "All seven reports render through ReportTable.", check: "rg -l '<table' src/reports | wc -l" },
      { text: "Filtered rows are already in the client." },
    ],
    approach: "Build the CSV in the browser from rows ReportTable already holds, with papaparse's `unparse`.",
    options: [{ text: "a server endpoint; the rows are already in memory", chosen: false }],
    blocks: [
      { outcome: "ReportTable exposes its visible rows as data.", check: "npm test -- ReportTable" },
      {
        outcome: "Export CSV downloads the visible rows.",
        check: "npm test -- reports/export",
        kill: "still failing after two attempts, stop and report",
      },
    ],
    predicted: "Two small commits, no backend change, export test green within two attempts.",
    limits: { spend_usd: 15, time_min: 90, attempts: 3 },
    triggers: ["An assumption's check fails.", "Export turns out to need a server endpoint."],
  },
  standing_orders: [{ text: "Run npm run lint before every fleet done.", from_run: "last" }],
  amendments: [],
};

const small: Sample = {
  status: "drafting",
  draft: 1,
  drafted_at: at(9, 41),
  approved: null,
  intent: {
    purpose: "Fix the crash when a project path has a space.",
    end_state: "opening a project at a path with spaces works.",
  },
  body: { check: "cargo test -p core paths_with_spaces" },
  standing_orders: [],
  amendments: [],
};

const approved: Sample = {
  ...drafting,
  status: "approved",
  approved: { draft: 3, at: at(14, 10) },
  intent: { ...drafting.intent, end_state: drafting.body.suggested_end_state ?? null },
};

const withExportSplit: OrderBody = {
  ...approved.body,
  blocks: [
    approved.body.blocks![0],
    { ...approved.body.blocks![1], outcome: "Export CSV downloads the visible rows for reports under 10k rows." },
    {
      outcome: "Reports over 10k rows export through a streaming writer without freezing the page.",
      check: "npm test -- reports/export-large",
    },
  ],
};

const proposal: Amendment = {
  n: 1,
  from: "orch",
  seats: ["worker-2", "worker-3"],
  note: "Large reports freeze the tab. Add a streaming-export block for worker-3; worker-2's block 2 now covers small reports only.",
  status: "pending",
  at: at(14, 31),
  body: withExportSplit,
  intent: null,
};

const narrowedEndState = "every report table has Export CSV, which downloads the filtered rows.";

export const orderFixtures = {
  "A drafting": drafting,
  "B small fix": small,
  "C amendment pending": { ...approved, amendments: [proposal] },
  "G amended": {
    ...approved,
    body: withExportSplit,
    intent: { ...approved.intent, end_state: narrowedEndState },
    amendments: [
      { ...proposal, status: "accepted" },
      {
        n: 2,
        from: "operator",
        seats: [],
        note: "",
        status: "accepted",
        at: at(15, 2),
        body: null,
        intent: { purpose: null, end_state: narrowedEndState },
      },
    ],
  },
  "E shelved": { ...drafting, status: "shelved" },
  "H untitled": { ...drafting, intent: { purpose: null, end_state: null } },
  "F none": {
    status: "none",
    draft: null,
    drafted_at: null,
    approved: null,
    intent: { purpose: null, end_state: null },
    body: {},
    standing_orders: [],
    amendments: [],
  },
} satisfies Record<string, Sample>;
