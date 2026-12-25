// The after-run review (WP-45, D-256, D-403; look per the approved spec, D-307).
// Evidence in "order against outcome", every verdict once in "outcome and process".

import { useState, type ReactNode } from "react";
import type { Finding, Review, ReviewCounts, ReviewRow, StandingOrders } from "../fleet/review";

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

const FALLBACK: Record<ReviewRow["outcome"], string> = {
  passed: "Clean.",
  gap: "",
  "not-run": "Never run as one command.",
};

const PATH = /([\w.-]+\/[\w./-]+\.\w+)/;

/// File paths in a finding read as code.
function withPaths(text: string): ReactNode[] {
  return text.split(PATH).map((part, i) => (i % 2 ? <code key={i} className="rv-chip">{part}</code> : part));
}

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

const fit = (el: HTMLTextAreaElement | null) => {
  if (!el) return;
  el.style.height = "0";
  el.style.height = `${el.scrollHeight + 2}px`;
};

function Editor({ finding, onSave, onCancel }: { finding: Finding; onSave: (text: string, check: string | null) => Promise<void>; onCancel: () => void }) {
  const [text, setText] = useState(finding.template);
  const [check, setCheck] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const save = () => {
    setSaving(true);
    onSave(text, check.trim() || null).catch((e) => {
      setError(String(e));
      setSaving(false);
    });
  };
  return (
    <li className="rv-editor">
      <span className="rv-editor__from">From: {finding.text}</span>
      <label className="rv-field">
        Standing order
        <textarea className="rv-input" ref={(el) => fit(el)} rows={1} value={text} onChange={(e) => setText(e.target.value)} autoFocus />
      </label>
      <label className="rv-field">
        <span>
          <span className="rv-dim-inline">Check (optional)</span> · a command a worker can run
        </span>
        <input className="rv-input rv-input--check" value={check} onChange={(e) => setCheck(e.target.value)} placeholder="e.g. npm test -- reports" />
      </label>
      {error && <span className="rv-error">{error}</span>}
      <span className="rv-editor__acts">
        <button className="rv-btn" onClick={onCancel}>
          Cancel
        </button>
        <button className="rv-btn rv-btn--accent" onClick={save} disabled={saving || !text.trim()}>
          Save standing order
        </button>
      </span>
    </li>
  );
}

function Findings({ findings, orders }: { findings: Finding[]; orders?: StandingOrders }) {
  const [editing, setEditing] = useState<number | null>(null);
  const [saved, setSaved] = useState<Set<number>>(() => new Set());
  if (findings.length === 0) return <p className="rv-dim">Nothing to change: every count below is zero.</p>;
  return (
    <ul className="rv-findings">
      {findings.map((f, i) =>
        editing === i && orders ? (
          <Editor
            key={i}
            finding={f}
            onCancel={() => setEditing(null)}
            onSave={(text, check) =>
              orders.add(text, check).then(() => {
                setSaved((s) => new Set(s).add(i));
                setEditing(null);
              })
            }
          />
        ) : (
          <li key={i} className="rv-finding">
            <span>{withPaths(f.text)}</span>
            <span className="rv-finding__kind">{KIND[f.kind]}</span>
            {orders &&
              (saved.has(i) ? (
                <span className="rv-finding__saved">Saved</span>
              ) : (
                <button className="rv-btn" onClick={() => setEditing(i)}>
                  Make standing order
                </button>
              ))}
          </li>
        ),
      )}
    </ul>
  );
}

function Standing({ orders }: { orders: StandingOrders }) {
  const [open, setOpen] = useState(false);
  const view = orders.view;
  if (!view) return null;
  const active = view.orders.filter((o) => !o.retired_at);
  const n = active.length;
  return (
    <div className="rv-standing">
      <p className="rv-standing__line">
        {n === 0 ? `No standing orders for ${view.project} yet.` : `${n} standing order${n === 1 ? "" : "s"} for ${view.project}.`}{" "}
        {n > 0 && (
          <button className="rv-link" onClick={() => setOpen(!open)} aria-expanded={open}>
            {open ? "Hide" : "Show"}
          </button>
        )}
      </p>
      {open && (
        <ul className="rv-findings">
          {active.map((o) => (
            <li key={o.id} className="rv-so">
              <span>
                {o.text}
                <span className="rv-so__sub">
                  {o.check && <span className="rv-mono">{o.check}</span>}
                  {o.check ? ", " : ""}from run {o.from_run}
                </span>
              </span>
              <button className="rv-btn" onClick={() => void orders.retire(o.id)}>
                Retire
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function ReviewContent({
  review,
  error,
  orders,
}: {
  review: Review | null;
  error?: string | null;
  orders?: StandingOrders;
}) {
  return (
    <div className="rv">
      {error && <p className="rv-note">{error}</p>}
      {!review && !error && <p className="rv-note">Reading the archive…</p>}

      {review && (
        <div className="rv-body">
          <div className="rv-col">
            <h4 className="rv-label">
              The order{review.order?.shelved && <span className="rv-label__sub">Shelved before building.</span>}
            </h4>
            {review.order ? (
              <dl className="rv-order">
                <dt>Purpose</dt>
                <dd>{review.order.purpose}</dd>
                <dt>End state</dt>
                <dd>{review.order.end_state}</dd>
                {review.order.check && (
                  <>
                    <dt>Check</dt>
                    <dd className="rv-mono">{review.order.check}</dd>
                  </>
                )}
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

            <h4 className="rv-label">Order against outcome</h4>
            <p className="rv-summary">{summary(review)}</p>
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

            <h4 className="rv-label">Outcome and process, side by side</h4>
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
                      {row.process.length ? sentence(row.process) : FALLBACK[row.outcome]}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>

            <h4 className="rv-label">Findings</h4>
            <Findings findings={review.findings} orders={orders} />
            <p className="rv-counts">
              {countLine(review.counts).map(([label, n]) => (
                <span key={label}>
                  {label} <b>{n ?? "not measured"}</b>
                </span>
              ))}
            </p>
            {orders && <Standing orders={orders} />}
          </div>
        </div>
      )}
    </div>
  );
}

/// Standalone, with its own head: the dev route's frame.
export function ReviewSheet({
  title,
  meta,
  review,
  error,
  onClose,
  orders,
  footer,
}: {
  title: string;
  meta?: string;
  review: Review | null;
  error?: string | null;
  onClose: () => void;
  orders?: StandingOrders;
  footer?: ReactNode;
}) {
  return (
    <section className="rv-frame" aria-label={`Review of ${title}`}>
      <header className="rv-head">
        <h3>{title}</h3>
        {meta && <span className="rv-head__meta">{meta}</span>}
        <span className="rv-head__grow" />
        <button className="rv-btn" onClick={onClose}>
          Close
        </button>
      </header>
      <ReviewContent review={review} error={error} orders={orders} />
      {footer}
    </section>
  );
}
