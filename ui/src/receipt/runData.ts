import type { LandState, ReceiptFact, Review } from "../fleet/review";
import type { RunCard } from "../fleet/types";
import type { RunCardData } from "./card";
import { harnessName } from "../lib/names";

const repoName = (target: string | null | undefined) =>
  target
    ? (target
        .replace(/\.git$/, "")
        .split(/[/:]/)
        .filter(Boolean)
        .pop() ?? null)
    : null;

/// "nothing" means trunk already holds every commit, so the run's receipted commits landed.
function landed(land: LandState | null, receipts: ReceiptFact[]): number {
  if (land?.state === "landed") return land.commits;
  if (land?.state === "nothing") return new Set(receipts.flatMap((r) => (r.commit ? [r.commit] : []))).size;
  return 0;
}

export function runCardData(review: Review, card: RunCard, land: LandState | null, now = Date.now()): RunCardData {
  const seen = new Set<string>();
  const receipts = review.rows
    .flatMap((r) => r.receipts)
    .filter((r) => {
      const key = `${r.task} ${r.check} ${r.commit}`;
      return !seen.has(key) && seen.add(key);
    });
  const first = receipts.find((r) => r.status === "exit 0") ?? receipts[0] ?? null;
  const lines = review.rows.filter((r) => r.id !== "check");
  const start = card.started_ms ?? now;
  const end = card.ended_ms ?? now;
  return {
    title: review.order?.purpose || card.goal || card.label,
    repo: repoName(card.target),
    workers: card.seats.filter((s) => s.pane !== "orch").length,
    harnesses: [...new Set(card.seats.map((s) => harnessName(s.harness)))],
    at: end,
    linesMet: lines.filter((r) => r.outcome === "passed").length,
    linesTotal: lines.length,
    receiptsPassed: card.counts.receipts_passed,
    commitsLanded: landed(land, receipts),
    durationMs: Math.max(0, end - start),
    receipt: first && {
      check: first.check,
      status: first.status,
      commit: first.commit,
    },
    moreReceipts: Math.max(0, receipts.length - 1),
  };
}
