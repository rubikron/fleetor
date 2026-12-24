// The after-run review (WP-45, D-256, D-403; look per S1's hi-fi, D-305).
// Evidence in "order against outcome", every verdict once in "outcome and process".

import type { ReactNode } from "react";
import type { Finding, Review, ReviewCounts, ReviewRow } from "../fleet/review";

const KIND: Record<Finding["kind"], string> = {
  rework: "Rework",
  interventions: "Your interventions",
  "never-closed": "Never closed",
  "duplicated-files": "Duplicated files",
  "silent-seat": "Silent seat",
  "no-receipt": "Claim without a receipt",
  moved: "Moved between seats",
  "outside-the-order": "Outside the order",
};

const VERDICT: Record<ReviewRow["outcome"], string> = {
  passed: "Passed",
  gap: "Gap",
  "not-run": "Not run",
};

function short(sha: string | null): string | null {
  return sha ? sha.slice(0, 7) : null;
}

function Evidence({ row }: { row: ReviewRow }) {
  if (row.missing) return <span className="rv-ev__why">{row.missing}</span>;
  if (row.receipts.length > 1) {
    return <span className="rv-chip">{row.receipts.length} receipts · all exit 0</span>;
  }
  const r = row.receipts[0];
  return (
    <span className="rv-chip">
      {r.check} · {r.status}
      {r.commit && <> · {short(r.commit)}</>}
    </span>
  );
}

function sentence(parts: string[]): string {
  const text = parts.join(", ");
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
}

function summary(review: Review): string {
  const lines = review.rows.filter((r) => r.id !== "check");
  const passed = lines.filter((r) => r.outcome === "passed").length;
  const noun = review.order ? "blocks" : "goals and tasks";
  const check = review.rows.find((r) => r.id === "check");
  const tail = check && check.outcome !== "passed" ? ". The order's own check never passed." : "";
  return `${passed} of ${lines.length} ${noun} have a passing receipt${tail}`;
}

function countLine(c: ReviewCounts): [string, number | null][] {
  return [
    ["Rework", c.rework],
    ["Your interventions", c.interventions],
    ["Never closed", c.never_closed],
    ["Duplicated files", c.duplicated_files],
    ["Silent seats", c.silent_seats],
    ["Claims without a receipt", c.no_receipt],
    ["Moved between seats", c.moved],
    ["Outside the order", c.outside_the_order],
  ];
}

export function ReviewSheet({
  title,
  meta,
  review,
  error,
  onClose,
  headActions,
}: {
  title: string;
  meta?: string;
  review: Review | null;
  error?: string | null;
  onClose: () => void;
  /// Beside Close, for actions other sessions own (S1's run card).
  headActions?: ReactNode;
}) {
  return (
    <section className="rv" aria-label={`Review of ${title}`}>
      <header className="rv-head">
        <h3>{title}</h3>
        {meta && <span className="rv-head__meta">{meta}</span>}
        <span className="rv-head__grow" />
        {headActions}
        <button className="rv-btn" onClick={onClose}>
          Close
        </button>
      </header>

      {error && <p className="rv-note">{error}</p>}
      {!review && !error && <p className="rv-note">Reading the archive…</p>}

      {review && (
        <div className="rv-body">
          <section className="rv-sec">
            <h4>The order</h4>
            {review.order ? (
              <dl className="rv-order">
                <dt>Purpose</dt>
                <dd>{review.order.purpose}</dd>
                <dt>End state</dt>
                <dd>{review.order.end_state}</dd>
                <dt>Check</dt>
                <dd className="rv-mono">{review.order.check}</dd>
                {review.order.predicted && (
                  <>
                    <dt>Predicted</dt>
                    <dd>{review.order.predicted}</dd>
                  </>
                )}
                {review.order.amendments.length > 0 && (
                  <>
                    <dt>Amended</dt>
                    <dd>{review.order.amendments.join("; ")}</dd>
                  </>
                )}
              </dl>
            ) : (
              <p className="rv-dim">This run had no order, so its goals stand in for the end state.</p>
            )}
          </section>

          <section className="rv-sec">
            <h4>
              Order against outcome <span className="rv-h-sub">{summary(review)}</span>
            </h4>
            <ul className="rv-rows">
              {review.rows.map((row) => (
                <li key={row.id} className={`rv-row ${row.outcome === "gap" ? "rv-row--gap" : ""}`}>
                  <span className="rv-row__label">{row.label}</span>
                  <span className="rv-row__ev">
                    <Evidence row={row} />
                  </span>
                  <span className="rv-row__tasks">
                    {row.tasks.length > 0 && row.tasks.map((t) => `#${t}`).join(", ")}
                  </span>
                </li>
              ))}
            </ul>
          </section>

          <section className="rv-sec">
            <h4>Outcome and process, side by side</h4>
            <table className="rv-rate">
              <thead>
                <tr>
                  <th />
                  <th>Outcome</th>
                  <th>Process</th>
                </tr>
              </thead>
              <tbody>
                {review.rows.map((row) => (
                  <tr key={row.id}>
                    <td>{row.label}</td>
                    <td className={row.outcome === "passed" ? "" : "rv-aware"}>{VERDICT[row.outcome]}</td>
                    <td className={row.lucky ? "rv-aware" : ""}>
                      {row.lucky && "Lucky pass. "}
                      {row.process.length ? sentence(row.process) : row.outcome === "passed" ? "Clean." : ""}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <section className="rv-sec">
            <h4>Findings</h4>
            {review.findings.length === 0 ? (
              <p className="rv-dim">Nothing to change: every count below is zero.</p>
            ) : (
              <ul className="rv-findings">
                {review.findings.map((f, i) => (
                  <li key={i} className="rv-finding">
                    <span>{f.text}</span>
                    <span className="rv-finding__kind">{KIND[f.kind]}</span>
                  </li>
                ))}
              </ul>
            )}
            <p className="rv-counts">
              {countLine(review.counts).map(([label, n]) => (
                <span key={label}>
                  {label} <b>{n ?? "not measured"}</b>
                </span>
              ))}
            </p>
          </section>
        </div>
      )}
    </section>
  );
}
