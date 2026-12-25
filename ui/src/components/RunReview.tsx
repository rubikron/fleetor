// The review as a document tab (WP-45, D-405, D-307); App loads its data (useRunReview).

import type { ReactNode } from "react";
import type { Review } from "../fleet/review";
import type { RunReviewData } from "../fleet/useRunReview";
import { useStandingOrders } from "../fleet/useStandingOrders";
import { Sheet } from "../shell/sheets";
import { LandBar } from "./LandBar";
import { ReviewContent } from "./ReviewSheet";

function clock(ms: number, now: Date): string {
  const d = new Date(ms);
  const hm = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
  if (d.toDateString() === now.toDateString()) return hm;
  return `${d.toLocaleDateString([], { month: "short", day: "numeric" })}, ${hm}`;
}

function span(ms: number): string {
  const m = Math.max(1, Math.round(ms / 60000));
  return m < 60 ? `${m} m` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} m` : ""}`;
}

/// The prototype's head line: "ended 15:21 · ran 1 h 19 m with 4 seats".
export function headLine(r: Review | null, now = new Date()): string {
  if (!r?.ended_ms) return "Review";
  const parts = [`ended ${clock(r.ended_ms, now)}`];
  // A reopened sitting records its lineage's start, so this spans the lineage.
  const ran = r.started_ms ? r.ended_ms - r.started_ms : null;
  if (ran !== null) {
    const seats = r.seats ? ` with ${r.seats} seat${r.seats === 1 ? "" : "s"}` : "";
    parts.push(`ran ${span(ran)}${seats}`);
  }
  if (r.sittings && r.sittings > 1) parts.push(`${r.sittings} sittings`);
  return parts.join(" · ");
}

export function RunReview({
  run,
  label,
  backLabel,
  onBack,
  headActions,
  data,
}: {
  run: string;
  label: string;
  backLabel: string;
  onBack: () => void;
  headActions?: ReactNode;
  data: RunReviewData;
}) {
  const orders = useStandingOrders(run);
  return (
    <Sheet
      width="wide"
      title={label}
      meta={headLine(data.review)}
      actions={headActions}
      backLabel={backLabel}
      onBack={onBack}
      footer={<LandBar state={data.land} busy={data.landing} onLand={data.press} onCheck={data.check} />}
    >
      <ReviewContent review={data.review} error={data.error} orders={orders} />
    </Sheet>
  );
}
