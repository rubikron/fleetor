// The review as a shell sheet (WP-45, D-405): reads one archived run on open.

import { useEffect, useState, type ReactNode } from "react";
import { landPreview, landRun, runReview } from "../fleet/api";
import type { LandState, Review } from "../fleet/review";
import { useStandingOrders } from "../fleet/useStandingOrders";
import { Sheet } from "../shell/sheets";
import { LandBar } from "./LandBar";
import { ReviewContent } from "./ReviewSheet";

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
      .then(setLand, (e) => setLand({ state: "refused", why: String(e), paths: [] }))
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
      meta="Review"
      actions={headActions}
      backLabel={backLabel}
      onBack={onBack}
      footer={<LandBar state={land} busy={landing} onLand={press} onCheck={() => setChecks((n) => n + 1)} />}
    >
      <ReviewContent review={review} error={error} orders={orders} />
    </Sheet>
  );
}
