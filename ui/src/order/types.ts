export type OrderStatus = "none" | "drafting" | "approved" | "shelved";
export interface Assumption { text: string; check?: string }
export interface ApproachOption { text: string; chosen: boolean }
export interface Block { outcome: string; check?: string; kill?: string }
/// A worker the order starts: `codex/gpt-5`, and why orch picked it (D-507).
export interface PlannedWorker { run: string; why?: string }
export interface Limits { spend_usd?: number; time_min?: number; attempts?: number }
export interface OrderBody {
  check?: string; situation?: string; assumptions?: Assumption[]; approach?: string;
  options?: ApproachOption[]; blocks?: Block[]; workers?: PlannedWorker[]; predicted?: string; limits?: Limits;
  triggers?: string[]; suggested_end_state?: string;
}
export interface StandingOrder { text: string; check?: string | null; from_run?: string | null }
export interface Amendment {
  n: number; from: string; seats: string[]; note: string;
  status: "pending" | "accepted" | "rejected" | "withdrawn"; at: number;
  body: OrderBody | null;      // whole proposed body; null = body unchanged
  intent: { purpose: string | null; end_state: string | null } | null;
}
export interface OrderView {
  status: OrderStatus; draft: number | null; drafted_at: number | null;
  approved: { draft: number; at: number } | null;
  intent: { purpose: string | null; end_state: string | null };
  body: OrderBody; standing_orders: StandingOrder[]; amendments: Amendment[];
  /// The log's number for the newest order event; an edit names the one it started from.
  revision: number;
  /// The whole order as Markdown, to read and edit (D-503).
  page: string;
}
