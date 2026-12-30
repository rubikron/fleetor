import { useEffect, useState, type ReactNode } from "react";
import { ChangedLine, useDocState } from "../editor/ChangedLine";
import type { LiveDoc } from "../editor/liveDoc";
import { MarkdownEditor } from "../editor/MarkdownEditor";
import { diffBodies, type Row } from "./diff";
import { hints } from "./hints";
import { Prose } from "./Prose";
import type { Amendment, Limits, OrderView, StandingOrder } from "./types";
import { missingToApprove } from "./useOrder";
import "./order.css";

export interface OrderPanelProps {
  order: OrderView;
  /// The order's page, as the operator edits it (D-503).
  page: LiveDoc;
  seatCount: number;
  busy?: boolean;
  error?: string | null;
  /// The run has ended.
  readOnly?: boolean;
  onApprove(): void;
  onShelve(): void;
  onUseSuggestion(endState: string): void;
  onSaveAmendment(): void;
  onAccept(n: number): void;
  onReject(n: number): void;
}

const isMac = /Mac/.test(navigator.platform);

function metaLine(order: OrderView): string | null {
  if (order.status === "shelved") return "shelved";
  if (order.status === "approved" && order.approved) return `approved · rev ${order.approved.draft}`;
  return order.draft === null ? null : `draft · rev ${order.draft}`;
}

/// Inserted text is plain; a coral tag says what changed (D-307).
function RowText({ row, text }: { row: Row<unknown>; text: string }) {
  if (row.state === "removed") return <span className="del">{text}</span>;
  const tag = row.state === "new" ? "new" : row.state === "edited" || row.detailChanged ? "edited" : null;
  return <>{text}{tag && <span className="mark">{tag}</span>}</>;
}

const detailTone = (row: Row<unknown>) => (row.state === "removed" ? "del" : undefined);

function AmendmentCard({
  amendment, busy, onAccept, onReject,
}: {
  amendment: Amendment;
  busy: boolean;
  onAccept(n: number): void;
  onReject(n: number): void;
}) {
  return (
    <div className="order__amend">
      <div className="order__amend-top">
        <h3>Amendment {amendment.n} · needs you</h3>{" "}
        <span className="order__mute">from {amendment.from === "operator" ? "you" : amendment.from}</span>
        {amendment.seats.length > 0 && <span className="order__seats">{amendment.seats.join(" ")}</span>}
      </div>
      <p>{amendment.note}</p>
      <div className="order__actions">
        <button type="button" className="btn" disabled={busy} onClick={() => onReject(amendment.n)}>
          Reject
        </button>
        <button type="button" className="btn btn--primary" disabled={busy} onClick={() => onAccept(amendment.n)}>
          Accept
        </button>
      </div>
    </div>
  );
}

function StandingOrders({ orders }: { orders: StandingOrder[] }) {
  if (orders.length === 0) return null;
  return (
    <div className="order__sec">
      <h3 className="order__label">
        <span>Standing orders</span>
        <span className="order__label-note">kept for every run, not part of this page</span>
      </h3>
      <ul className="order__lines">
        {orders.map((s, i) => (
          <li key={i}>
            {s.text}
            {s.check && <> <code>{s.check}</code></>}
            {s.from_run && <span className="order__mute"> · from the last run's review</span>}
          </li>
        ))}
      </ul>
    </div>
  );
}

/// What an orch amendment changes: the old struck, the new marked, the rest named.
function AmendmentDiff({ order, amendment }: { order: OrderView; amendment: Amendment }) {
  const { body } = order;
  const shown = amendment.body ?? body;
  const diff = diffBodies(body, shown);

  type Section = { title: string; name: string; content: ReactNode; changed: boolean };
  const sections: Section[] = [{ title: "", name: "intent", content: null, changed: false }];
  /// `name` stands for the section in the unchanged line.
  const add = (title: string, name: string, content: ReactNode, changed: boolean) =>
    sections.push({ title, name, content, changed });

  add(
    "Check",
    "check",
    <>
      {body.check && diff.changed.check && <><code className="del">{body.check}</code>{" "}</>}
      {shown.check && <code>{shown.check}</code>}
    </>,
    diff.changed.check,
  );

  /// A rewritten text shows the old one struck before the new.
  const prose = (current: string | undefined, next: string | undefined) => (
    <>
      {current && current !== next && <><span className="del">{current}</span>{" "}</>}
      {next && <Prose markdown={next} className="order__flow" />}
    </>
  );

  if (shown.situation || body.situation) {
    add("Situation", "situation", <div>{prose(body.situation, shown.situation)}</div>, diff.changed.situation);
  }

  if (diff.assumptions.length) {
    add(
      "Assumptions",
      "assumptions",
      <ul className="order__lines">
        {diff.assumptions.map((row, i) => (
          <li key={i}>
            <RowText row={row} text={row.item.text} />
            {row.item.check && <> <code className={detailTone(row)}>{row.item.check}</code></>}
          </li>
        ))}
      </ul>,
      diff.changed.assumptions,
    );
  }

  if (body.approach || shown.approach || diff.options.length) {
    const option = (row: Row<{ text: string }>, text: string) => <RowText row={row} text={text} />;
    const rejected = diff.options.filter((r) => !r.item.chosen);
    add(
      "Approach",
      "approach",
      <div>
        {prose(body.approach, shown.approach)}
        {diff.options.filter((r) => r.item.chosen).map((row, i) => (
          <span key={i}> {option(row, row.item.text)}</span>
        ))}
        {rejected.length > 0 && (
          <span className="order__rejected">
            {" "}Considered and rejected:{" "}
            {rejected.map((row, i) => (
              <span key={i}>
                {i > 0 && "; "}
                {option(row, row.item.text.replace(/\.$/, ""))}
              </span>
            ))}.
          </span>
        )}
      </div>,
      diff.changed.approach,
    );
  }

  if (diff.blocks.length) {
    add(
      "Blocks",
      "blocks",
      <table className="order__blocks">
        <thead>
          <tr>
            <th>Outcome</th>
            <th>Check</th>
          </tr>
        </thead>
        <tbody>
          {diff.blocks.map((row, i) => (
            <tr key={i}>
              <td>
                <RowText row={row} text={row.item.outcome} />
                {row.item.kill && <div className={`order__kill ${detailTone(row) ?? ""}`}>kill: {row.item.kill}</div>}
              </td>
              <td className={detailTone(row)}>{row.item.check && <code>{row.item.check}</code>}</td>
            </tr>
          ))}
        </tbody>
      </table>,
      diff.changed.blocks,
    );
  }

  const limitsOf = (l: Limits = {}) =>
    [
      l.spend_usd != null && `$${l.spend_usd}`,
      l.time_min != null && `${l.time_min} min`,
      l.attempts != null && `${l.attempts} attempts per block`,
    ].filter((v): v is string => Boolean(v));
  const newLimits = limitsOf(shown.limits);
  const limits = newLimits.length ? newLimits : limitsOf(body.limits);

  if (body.predicted || shown.predicted || limits.length) {
    add(
      "Predicted result · Limits",
      "predicted result and limits",
      <>
        <div>{prose(body.predicted, shown.predicted)}</div>
        {limits.length > 0 && (
          <div className={newLimits.length ? "order__limits" : "order__limits del"}>
            {limits.map((v, i) => (
              <span key={v}>{i > 0 && " · "}<span className="order__nowrap">{v}</span></span>
            ))}
          </div>
        )}
      </>,
      diff.changed.predicted || diff.changed.limits,
    );
  }

  if (diff.triggers.length || order.standing_orders.length) {
    add(
      "What needs you",
      "what needs you and standing orders",
      <ul className="order__lines">
        {diff.triggers.map((row, i) => (
          <li key={i}>
            <RowText row={row} text={row.item} />
          </li>
        ))}
      </ul>,
      diff.changed.triggers,
    );
  }

  // names hold their own "and", so the list reads as a colon list
  const unchanged = sections.filter((s) => !s.changed).map((s) => s.name);
  return (
    <>
      {sections.filter((s) => s.changed).map((s) => (
        <div className="order__sec" key={s.name}>
          <h3 className="order__label">
            <span>{s.title}</span>
            <span className="mark">A{amendment.n}</span>
          </h3>
          {s.content}
        </div>
      ))}
      <p className="order__note-line">Unchanged: {unchanged.join(", ")}.</p>
    </>
  );
}

export function OrderPanel({
  order, page, seatCount, busy = false, error, readOnly = false, onApprove, onShelve, onUseSuggestion, onSaveAmendment, onAccept, onReject,
}: OrderPanelProps) {
  const { status, body, intent } = order;
  const typed = useDocState(page);
  const [confirming, setConfirming] = useState(false);
  useEffect(() => setConfirming(false), [status]);

  const meta = metaLine(order);
  // an operator's own amendment is accepted as it is made
  const pending = status === "approved" ? order.amendments.find((a) => a.status === "pending") : undefined;
  const accepted = order.amendments.filter((a) => a.status === "accepted").sort((a, b) => a.n - b.n);
  const locked = readOnly || status === "shelved";
  const suggestion = body.suggested_end_state;

  const about =
    accepted.length > 0 ? `Amended: ${accepted.map((a) => `A${a.n} (${a.from === "operator" ? "you" : a.from})`).join(", ")}`
    : status === "shelved" ? "This goal was closed without building."
    : locked ? "This run has ended."
    : status === "approved" ? "Click anywhere to amend"
    : "Click anywhere to edit";

  const missing = missingToApprove(order);
  // What is typed is saved first, so it may already hold what is missing.
  const blocked =
    typed.theirs !== null ? "Pick a version to approve."
    : typed.error !== null ? "Fix the order to approve."
    : typed.dirty ? null
    : missing;
  // The order lists the workers already running first; Approve starts the rest (D-507).
  const starts = Math.max(0, (body.workers?.length ?? 0) - (seatCount - 1));
  const approvable = status === "drafting" && !locked && !confirming && !busy && blocked === null;
  const changed =
    status === "approved" ? "The order changed while you were typing." : "orch sent a new draft while you were typing.";

  return (
    <section
      className="order"
      aria-label="Order"
      tabIndex={-1}
      onKeyDown={(e) => {
        const mod = isMac ? e.metaKey : e.ctrlKey;
        if (!mod || e.key !== "Enter") return;
        // also keeps a focused Shelve or Keep from being clicked by the chord
        e.preventDefault();
        if (approvable && !e.repeat) onApprove();
      }}
    >
      {status === "none" ? (
        <>
          <header className="order__head">
            <span className="order__mute">No order yet</span>
          </header>
          <div className="order__empty">
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <path d="M4 2h5l3 3v9H4z" />
              <path d="M9 2v3h3" />
            </svg>
            <p>
              orch drafts the order after your first message.
              <br />
              You set the purpose and end state, then approve.
            </p>
          </div>
        </>
      ) : pending ? (
        <>
          <header className="order__head">
            <h2 className="order__title">{intent.purpose ?? <span className="order__mute">Untitled goal</span>}</h2>
            {meta && <span className="order__meta">{meta}</span>}
          </header>
          <div className="order__scroll">
            {typed.dirty && <p className="order__note-line">Your unsaved changes are kept. Accept or reject this first.</p>}
            <AmendmentCard amendment={pending} busy={busy} onAccept={onAccept} onReject={onReject} />
            <AmendmentDiff order={order} amendment={pending} />
          </div>
        </>
      ) : (
        <>
          <header className="order__head">
            <span className="order__about">{about}</span>
            {meta && <span className="order__meta">{meta}</span>}
          </header>
          <ChangedLine doc={page} changed={changed} />
          {status === "drafting" && !locked && suggestion && suggestion !== intent.end_state && (
            <div className="order__suggest">
              <span>orch suggests “{suggestion}” for Done when</span>
              <button type="button" className="btn" disabled={busy} onClick={() => onUseSuggestion(suggestion)}>
                Use this
              </button>
            </div>
          )}
          <div className="order__scroll">
            <MarkdownEditor doc={page} label="The order, Markdown document" readOnly={locked} extensions={hints} />
            <StandingOrders orders={order.standing_orders} />
          </div>
        </>
      )}

      {status === "approved" && !pending && !locked && typed.dirty && (
        <footer className="order__foot">
          <span className="order__confirm">Not saved. The fleet builds to this.</span>
          <button type="button" className="btn" disabled={busy} onClick={() => page.discard()}>
            Discard
          </button>
          <button type="button" className="btn btn--primary" disabled={busy || typed.theirs !== null} onClick={onSaveAmendment}>
            Save as amendment
          </button>
        </footer>
      )}
      {status === "drafting" && !locked && (
        <footer className="order__foot">
          {confirming ? (
            <>
              <span className="order__confirm">
                <strong>Shelve this fleet?</strong> The fleet stops and the run is archived as shelved.
              </span>
              <button type="button" className="btn" autoFocus onClick={() => setConfirming(false)}>
                Keep
              </button>
              <button
                type="button"
                className="btn btn--primary"
                disabled={busy}
                onClick={() => {
                  setConfirming(false);
                  onShelve();
                }}
              >
                Shelve and stop
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                className="btn btn--primary"
                title={`Approving tells all ${seatCount} seats to start building.`}
                disabled={!approvable}
                onClick={onApprove}
              >
                Approve and build <kbd className="order__kbd">{isMac ? "⌘↵" : "Ctrl ↵"}</kbd>
              </button>
              <button type="button" className="btn" disabled={busy} onClick={() => setConfirming(true)}>
                Shelve
              </button>
              <span className="order__note">{blocked ?? (starts ? `Starts ${starts} more worker${starts === 1 ? "" : "s"}.` : "Orch drafts; you approve.")}</span>
            </>
          )}
        </footer>
      )}
      {error && <p className="order__error" role="alert">{error}</p>}
    </section>
  );
}
