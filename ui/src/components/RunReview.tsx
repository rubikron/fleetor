// The review as a shell sheet (WP-45, D-405): reads one archived run on open.

import { useEffect, useState, type ReactNode } from "react";
import { landPreview, landRun, runReview } from "../fleet/api";
import type { LandState, Review } from "../fleet/review";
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
}: {
  run: string;
  label: string;
  backLabel: string;
  onBack: () => void;
  headActions?: ReactNode;
}) {
  const [review, setReview] = useState<Review | null>(null);
  const [error, setError] = useState<string | null>(null);
  const orders = useStandingOrders(run);
  const [land, setLand] = useState<LandState | null>(null);
  const [landing, setLanding] = useState(false);
  const [checks, setChecks] = useState(0);
  useEffect(() => {
    let live = true;
    setLand(null);
    landPreview(run).then(
      (s) => live && setLand(s),
      (e) => live && setLand({ state: "unavailable", why: String(e) }),
    );
    return () => {
      live = false;
    };
  }, [run, checks]);
  const press = () => {
    if (land?.state !== "ready") return;
    setLanding(true);
    landRun(run, { into: land.into, into_tip: land.into_tip, from_tip: land.from_tip })
      .then(setLand, (e) => setLand({ state: "refused", why: String(e), paths: [], conflict: false }))
      .finally(() => setLanding(false));
  };
  useEffect(() => {
    let live = true;
    setReview(null);
    setError(null);
    runReview(run).then(
      (r) => live && setReview(r),
      (e) => live && setError(String(e)),
    );
    return () => {
      live = false;
    };
  }, [run]);
  return (
    <Sheet
      width="wide"
      title={label}
      meta={headLine(review)}
      actions={headActions}
      backLabel={backLabel}
      onBack={onBack}
      footer={<LandBar state={land} busy={landing} onLand={press} onCheck={() => setChecks((n) => n + 1)} />}
    >
      <ReviewContent review={review} error={error} orders={orders} />
    </Sheet>
  );
}
