// The right panel's Landing tab (D-307): worker branches → integration in fLeetor's
// clone → the operator's branch. Read only; Land itself stays in the review's foot.

import type { LandingTrace, LandState, Review } from "../fleet/review";

const short = (sha: string) => sha.slice(0, 7);
const n = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;

function clock(ms: number, now: Date): string {
  const d = new Date(ms);
  const hm = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
  return d.toDateString() === now.toDateString() ? hm : `${d.toLocaleDateString([], { month: "short", day: "numeric" })}, ${hm}`;
}

function Row({ k, v, tone, mono }: { k: string; v: string; tone?: "aware" | "needs-you"; mono?: boolean }) {
  return (
    <div className="lp__r">
      <span className={mono ? "lp__k rv-mono" : "lp__k"}>{k}</span>
      <span className={`lp__v${tone ? ` lp__v--${tone}` : ""}`}>{v}</span>
    </div>
  );
}

function conflicts(land: LandState | null): string | null {
  if (!land) return "checking…";
  if (land.state === "ready" || land.state === "nothing" || land.state === "landed") return "none";
  if (land.state === "refused" && land.conflict) return n(land.paths.length, "file");
  return null;
}

export function LandingPanel({
  trace,
  land,
  review,
  error,
  now = new Date(),
}: {
  trace: LandingTrace | null;
  land: LandState | null;
  review: Review | null;
  error?: string | null;
  now?: Date;
}) {
  if (error) return <p className="lp__note">{error}</p>;
  if (!trace) return <p className="lp__note">Reading the fleet's branches…</p>;
  const check = review?.rows.find((r) => r.id === "check");
  const predicted = conflicts(land);
  return (
    <div className="lp">
      <section className="lp__box">
        <h4>Worker branches</h4>
        {trace.workers.length === 0 && <span className="lp__none">No worker branches.</span>}
        {trace.workers.map((w) => (
          <Row
            key={w.pane}
            k={w.pane}
            mono
            v={`${w.commits === null ? "commits unknown" : n(w.commits, "commit")} · ${n(w.receipts, "receipt")}`}
          />
        ))}
      </section>
      <div className="lp__down">↓ orch merges</div>
      <section className="lp__box">
        <h4>Integration, in fLeetor's clone</h4>
        {trace.integration === null ? (
          <span className="lp__none">This run predates per-fleet clones.</span>
        ) : (
          <Row k="commits" v={trace.commits === null ? "unknown" : String(trace.commits)} />
        )}
        <Row k="receipts passed" v={`${trace.receipts_passed} of ${trace.receipts}`} />
        {check && <Row k="order's check" v={check.outcome === "passed" ? "passed" : "not run"} tone={check.outcome === "passed" ? undefined : "aware"} />}
      </section>
      <div className="lp__down">↓ you land</div>
      <section className="lp__box">
        <h4>Your folder{trace.into ? `, ${trace.into}` : ""}</h4>
        {land?.state === "landed" ? (
          <Row k="landed as" v={short(land.after)} />
        ) : (
          trace.into_tip && (
            <Row k="untouched since" v={`${short(trace.into_tip)}${trace.into_at_ms ? ` · ${clock(trace.into_at_ms, now)}` : ""}`} />
          )
        )}
        {predicted && <Row k="conflicts predicted" v={predicted} tone={land?.state === "refused" ? "needs-you" : undefined} />}
        {land?.state === "refused" && land.conflict && (
          <ul className="lp__paths">
            {land.paths.map((p) => (
              <li key={p}>{p}</li>
            ))}
          </ul>
        )}
        {land?.state === "unavailable" && <span className="lp__none">{land.why}</span>}
      </section>
    </div>
  );
}
