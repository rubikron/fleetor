// The after-run review's shape, as `fleetor_core::review` serializes it (WP-45, D-403).

export type Outcome = "passed" | "gap" | "not-run";

export interface ReceiptFact {
  task: number;
  check: string;
  status: string;
  commit: string | null;
}

export interface ReviewRow {
  id: string;
  label: string;
  tasks: number[];
  receipts: ReceiptFact[];
  missing: string | null;
  outcome: Outcome;
  process: string[];
  lucky: boolean;
}

export type FindingKind =
  | "rework"
  | "interventions"
  | "never-closed"
  | "duplicated-files"
  | "silent-seat"
  | "no-receipt"
  | "moved"
  | "outside-the-order";

export interface Finding {
  kind: FindingKind;
  text: string;
  template: string;
}

export interface ReviewCounts {
  rework: number;
  interventions: number;
  never_closed: number;
  duplicated_files: number | null;
  silent_seats: number;
  no_receipt: number;
  moved: number;
  outside_the_order: number | null;
}

export interface Order {
  purpose: string;
  end_state: string;
  check: string | null;
  shelved: boolean;
  predicted: string | null;
  blocks: string[];
  amendments: string[];
}

export interface Review {
  run: string;
  order: Order | null;
  rows: ReviewRow[];
  findings: Finding[];
  counts: ReviewCounts;
  /// The archive's own facts, for the sheet's head line (D-405).
  started_ms?: number | null;
  ended_ms?: number | null;
  seats?: number;
  /// Sittings covered: a reopened goal's newest sitting covers its lineage.
  sittings?: number;
}

export interface StandingOrderEntry {
  id: string;
  text: string;
  check?: string;
  from_run: string;
  at: number;
  retired_at?: number;
}

export interface StandingOrdersView {
  project: string;
  orders: StandingOrderEntry[];
}

/// What the sheet needs to accept and retire standing orders; the dev route fakes it.
export interface StandingOrders {
  view: StandingOrdersView | null;
  add: (text: string, check: string | null) => Promise<void>;
  retire: (order: string) => Promise<void>;
}

export interface CommitLine {
  sha: string;
  subject: string;
}

/// What the Land bar showed; the press lands exactly this or refuses (D-401).
export interface LandSeen {
  into: string;
  into_tip: string;
  from_tip: string;
}

export type LandState =
  | { state: "unavailable"; why: string }
  | { state: "nothing"; into: string }
  | { state: "refused"; why: string; paths: string[]; conflict: boolean }
  | { state: "ready"; from: string; from_tip: string; into: string; into_tip: string; commits: CommitLine[]; files: number }
  | { state: "landed"; into: string; before: string; after: string; commits: number };

export type WorkerTrace = { pane: string; commits: number | null; receipts: number };

/// The Landing tab's path, worker branches → integration → the folder's branch (D-307).
export type LandingTrace = {
  workers: WorkerTrace[];
  integration: string | null;
  commits: number | null;
  receipts_passed: number;
  receipts: number;
  into: string | null;
  into_tip: string | null;
  into_at_ms: number | null;
};
