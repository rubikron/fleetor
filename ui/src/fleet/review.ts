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
  check: string;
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
}
