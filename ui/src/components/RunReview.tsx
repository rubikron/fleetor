// The review as a shell sheet (WP-45, D-405): reads one archived run on open.

import { useEffect, useState, type ReactNode } from "react";
import { runReview } from "../fleet/api";
import type { Review } from "../fleet/review";
import { useStandingOrders } from "../fleet/useStandingOrders";
import { Sheet } from "../shell/sheets";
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
    <Sheet width="wide" title={label} meta="Review" actions={headActions} backLabel={backLabel} onBack={onBack}>
      <ReviewContent review={review} error={error} orders={orders} />
    </Sheet>
  );
}
