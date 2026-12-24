// One archived run's review, Land state and Landing trace, shared by the Review
// tab and the right panel's Landing tab (D-307, D-455).

import { useEffect, useState } from "react";
import { landingTrace, landPreview, landRun, runReview } from "./api";
import type { LandingTrace, LandState, Review } from "./review";

export type RunReviewData = {
  review: Review | null;
  error: string | null;
  land: LandState | null;
  landing: boolean;
  press: () => void;
  check: () => void;
  trace: LandingTrace | null;
  traceError: string | null;
};

export function useRunReview(run: string | null): RunReviewData {
  const [review, setReview] = useState<Review | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [land, setLand] = useState<LandState | null>(null);
  const [landing, setLanding] = useState(false);
  const [checks, setChecks] = useState(0);
  const [trace, setTrace] = useState<LandingTrace | null>(null);
  const [traceError, setTraceError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setReview(null);
    setError(null);
    if (run)
      runReview(run).then(
        (r) => live && setReview(r),
        (e) => live && setError(String(e)),
      );
    return () => {
      live = false;
    };
  }, [run]);
  useEffect(() => {
    let live = true;
    setLand(null);
    if (run)
      landPreview(run).then(
        (s) => live && setLand(s),
        (e) => live && setLand({ state: "unavailable", why: String(e) }),
      );
    return () => {
      live = false;
    };
  }, [run, checks]);
  const landed = land?.state === "landed";
  useEffect(() => {
    let live = true;
    setTraceError(null);
    if (run)
      landingTrace(run).then(
        (t) => live && setTrace(t),
        (e) => live && setTraceError(String(e)),
      );
    else setTrace(null);
    return () => {
      live = false;
    };
  }, [run, checks, landed]);
  const press = () => {
    if (!run || land?.state !== "ready") return;
    setLanding(true);
    landRun(run, { into: land.into, into_tip: land.into_tip, from_tip: land.from_tip })
      .then(setLand, (e) => setLand({ state: "refused", why: String(e), paths: [], conflict: false }))
      .finally(() => setLanding(false));
  };
  return { review, error, land, landing, press, check: () => setChecks((n) => n + 1), trace, traceError };
}
