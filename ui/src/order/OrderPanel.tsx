import { useEffect, useRef, useState, type ReactNode } from "react";
import { diffBodies, formatRuns, isMarked, type Row } from "./diff";
import { Prose } from "./Prose";
import type { Amendment, Limits, OrderView } from "./types";
import "./order.css";

type IntentField = "purpose" | "end_state";

export interface OrderPanelProps {
  order: OrderView;
  seatCount: number;
  busy?: boolean;
  error?: string | null;
  onApprove(draft: number): void;
  onShelve(): void;
  onEditIntent(field: IntentField, value: string): void;
  onAccept(n: number): void;
  onReject(n: number): void;
}

function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });
}

function metaLine(order: OrderView): string | null {
  if (order.status === "approved" && order.approved) {
    return `draft ${order.approved.draft} · approved ${clock(order.approved.at)}`;
  }
  if (order.draft === null) return null;
  const at = order.drafted_at === null ? "" : ` · ${clock(order.drafted_at)}`;
  return `draft ${order.draft}${at}`;
}

function CheckLine({ check, kill, className }: { check?: string | null; kill?: string; className?: string }) {
  if (!check && !kill) return null;
  return (
    <span className={className ? `order__check ${className}` : "order__check"}>
      {check && <>check <b>{check}</b></>}
      {check && kill && " · "}
      {kill && `kill: ${kill}`}
    </span>
  );
}

function Mark({ n }: { n: number }) {
  return <span className="mark">A{n}</span>;
}

function RowText({ row, text, n }: { row: Row<unknown>; text: string; n: number }) {
  if (row.state === "removed") return <span className="del">{text}</span>;
  if (row.state === "new") return <span className="ins">{text}<Mark n={n} /></span>;
  if (row.state === "edited" && row.inserted) {
    const [start, end] = row.inserted;
    return (
      <>
        {text.slice(0, start)}
        <span className="ins">{text.slice(start, end)}</span>
        {text.slice(end)}
        <Mark n={n} />
      </>
    );
  }
  return <>{text}</>;
}

/// A list item's text with its check/kill line.
function RowBody({ row, text, check, kill, n }: {
  row: Row<unknown>; text: string; check?: string; kill?: string; n: number;
}) {
  const detailOnly = row.state === "same" && row.detailChanged;
  const tone = row.state === "removed" ? "del" : row.state === "new" || row.detailChanged ? "ins" : undefined;
  return (
    <>
      <RowText row={row} text={text} n={n} />
      {detailOnly && !check && !kill && <Mark n={n} />}
      <CheckLine check={check} kill={kill} className={tone} />
      {detailOnly && (check || kill) && <Mark n={n} />}
    </>
  );
}

function IntentValue({
  label, value, editable, hint, onSave,
}: {
  label: string;
  value: string | null;
  editable: boolean;
  hint?: string;
  onSave(next: string): void;
}) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState("");
  const cancelled = useRef(false);
  const shown = value ?? <span className="order__unset">Not set yet.</span>;

  if (!editable) return <span>{shown}</span>;

  if (!editing) {
    return (
      <button
        type="button"
        className="order__value"
        aria-label={`Edit ${label}: ${value ?? "not set"}`}
        onClick={() => {
          cancelled.current = false;
          setText(value ?? "");
          setEditing(true);
        }}
      >
        {shown}
      </button>
    );
  }

  return (
    <div>
      <textarea
        className="order__field"
        aria-label={label}
        autoFocus
        rows={2}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onFocus={(e) => e.target.setSelectionRange(e.target.value.length, e.target.value.length)}
        onBlur={() => {
          setEditing(false);
          const next = text.trim();
          if (!cancelled.current && next !== (value ?? "")) onSave(next);
        }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Escape") cancelled.current = true;
          else if (e.key !== "Enter" || e.shiftKey) return;
          e.preventDefault();
          e.currentTarget.blur();
        }}
      />
      {hint && <span className="order__hint">{hint}</span>}
    </div>
  );
}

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
        <h3>Amendment {amendment.n} · needs you</h3>
        <span className="order__from">from {amendment.from === "operator" ? "you" : amendment.from}</span>
        <span className="order__grow" />
        {amendment.seats.map((seat) => (
          <span key={seat} className="order__seat">{seat}</span>
        ))}
      </div>
      <p>{amendment.note}</p>
      <div className="order__actions">
        <button type="button" className="order__btn" disabled={busy} onClick={() => onReject(amendment.n)}>
          Reject
        </button>
        <button type="button" className="order__btn order__btn--ink" disabled={busy} onClick={() => onAccept(amendment.n)}>
          Accept
        </button>
      </div>
    </div>
  );
}

export function OrderPanel({
  order, seatCount, busy = false, error, onApprove, onShelve, onEditIntent, onAccept, onReject,
}: OrderPanelProps) {
  const { status, body, intent, draft } = order;
  const [confirming, setConfirming] = useState(false);
  useEffect(() => setConfirming(false), [status]);

  const drafted = status === "drafting" || status === "none";
  const editable = status !== "shelved";
  const hint = status === "approved" ? "Saving records this as your amendment." : undefined;
  const meta = metaLine(order);

  // an operator's intent amendment has no body and is never pending
  const pending = status === "approved"
    ? order.amendments.find((a) => a.status === "pending" && !(a.body === null && a.intent))
    : undefined;
  const proposed = pending?.body ?? null;
  const shown = proposed ?? body;
  const diff = diffBodies(body, shown);
  const n = pending?.n ?? 0;
  const accepted = order.amendments.filter((a) => a.status === "accepted").sort((a, b) => a.n - b.n);

  const suggestion = body.suggested_end_state;

  const sections: { title: ReactNode; content: ReactNode; changed: boolean; marked?: boolean }[] = [];
  /// `marked`: the content carries its own A{n}, so the heading needs none.
  const add = (title: ReactNode, content: ReactNode, changed = false, marked = false) =>
    sections.push({ title, content, changed, marked });

  add(
    <>Intent <span className="order__yours">yours</span></>,
    <div className="order__intent">
      <div className="order__row">
        <span className="order__key">Purpose</span>
        <IntentValue label="Purpose" value={intent.purpose} editable={editable} hint={hint} onSave={(v) => onEditIntent("purpose", v)} />
      </div>
      <div className="order__row">
        <span className="order__key">End state</span>
        <IntentValue label="End state" value={intent.end_state} editable={editable} hint={hint} onSave={(v) => onEditIntent("end_state", v)} />
      </div>
      {drafted && suggestion && suggestion !== intent.end_state && (
        <div className="order__row">
          <span />
          <span className="order__suggest">
            orch suggests: “{suggestion}”
            <button type="button" className="order__link" disabled={busy} onClick={() => onEditIntent("end_state", suggestion)}>
              Use this
            </button>
          </span>
        </div>
      )}
      <div className="order__row">
        <span className="order__key">Check</span>
        {shown.check ? <span className="mono">{shown.check}</span> : <span className="order__unset">Not set yet.</span>}
      </div>
    </div>,
    diff.changed.check,
  );

  const prose = (title: string, current: string | undefined, next: string | undefined, changed: boolean) => {
    if (next) add(title, <Prose markdown={next} />, changed);
    else if (current) add(title, <div className="del"><Prose markdown={current} /></div>, changed);
  };

  prose("Situation", body.situation, shown.situation, diff.changed.situation);

  if (diff.assumptions.length) {
    add(
      "Assumptions",
      <ul>
        {diff.assumptions.map((row, i) => (
          <li key={i}><RowBody row={row} text={row.item.text} check={row.item.check} n={n} /></li>
        ))}
      </ul>,
      diff.changed.assumptions,
      diff.assumptions.some((r) => isMarked(r) && r.state !== "removed"),
    );
  }

  if (body.approach || shown.approach || diff.options.length) {
    const option = (row: Row<{ text: string }>, text: string) => (
      <>
        <RowText row={row} text={text} n={n} />
        {row.state === "same" && row.detailChanged && <Mark n={n} />}
      </>
    );
    const rejected = diff.options.filter((r) => !r.item.chosen);
    add(
      "Approach",
      <div>
        {shown.approach ? (
          <Prose markdown={shown.approach} className="order__flow" />
        ) : (
          body.approach && <span className="del">{body.approach}</span>
        )}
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
      !diff.changed.approachProse && diff.options.some((r) => isMarked(r) && r.state !== "removed"),
    );
  }

  if (diff.blocks.length) {
    let number = 0;
    add(
      "Blocks",
      <ol>
        {diff.blocks.map((row, i) => (
          <li
            key={i}
            value={row.state === "removed" ? undefined : ++number}
            className={row.state === "removed" ? "order__gone" : undefined}
          >
            <RowBody row={row} text={row.item.outcome} check={row.item.check} kill={row.item.kill} n={n} />
          </li>
        ))}
      </ol>,
      diff.changed.blocks,
      diff.blocks.some((r) => isMarked(r) && r.state !== "removed"),
    );
  }

  prose("Predicted result", body.predicted, shown.predicted, diff.changed.predicted);

  const hasLimits = (l: Limits = {}) => l.spend_usd != null || l.time_min != null || l.attempts != null;
  if (hasLimits(body.limits) || hasLimits(shown.limits)) {
    const gone = !hasLimits(shown.limits);
    const limits = (gone ? body.limits : shown.limits) ?? {};
    add(
      "Limits",
      <div className={gone ? "order__limits del" : "order__limits"}>
        {limits.spend_usd != null && <span><b>${limits.spend_usd}</b> spend</span>}
        {limits.time_min != null && <span><b>{limits.time_min} min</b> time</span>}
        {limits.attempts != null && <span><b>{limits.attempts}</b> attempts per block</span>}
      </div>,
      diff.changed.limits,
    );
  }

  if (diff.triggers.length) {
    add(
      "What needs you",
      <ul>{diff.triggers.map((row, i) => <li key={i}><RowText row={row} text={row.item} n={n} /></li>)}</ul>,
      diff.changed.triggers,
      diff.triggers.some((r) => isMarked(r) && r.state !== "removed"),
    );
  }

  if (order.standing_orders.length) {
    add(
      "Standing orders",
      <ul>
        {order.standing_orders.map((s, i) => (
          <li key={i}>
            {s.text}
            {s.from_run && <span className="order__from"> from the last run's review</span>}
            <CheckLine check={s.check} />
          </li>
        ))}
      </ul>,
    );
  }

  const numbered = sections.map((s, i) => ({ ...s, number: i + 1 }));
  const visible = proposed ? numbered.filter((s) => s.changed) : numbered;
  const unchanged = proposed ? numbered.filter((s) => !s.changed).map((s) => s.number) : [];

  const missing =
    draft === null ? "Waiting for orch's first draft."
    : !intent.purpose ? "Set the purpose to approve."
    : !intent.end_state ? "Set the end state to approve."
    : !body.check ? "Waiting for orch's check to approve."
    : null;

  return (
    <section className="order" aria-label="Order">
      <div className="order__scroll">
        <header className="order__head">
          <span className="order__label">Order</span>
          {(status === "approved" || status === "shelved") && (
            <span className={`order__status order__status--${status}`}>{status}</span>
          )}
          <span className="order__grow" />
          {meta && status !== "none" && <span className="order__meta">{meta}</span>}
        </header>

        {status !== "none" && accepted.length > 0 && (
          <p className="order__history">
            Amended: {accepted.map((a) => `A${a.n} (${a.from === "operator" ? "you" : a.from})`).join(", ")}
          </p>
        )}

        {status === "none" ? (
          <p className="order__empty">No order yet. Orch drafts it beside your conversation.</p>
        ) : (
          <>
            {status === "shelved" && (
              <p className="order__shelved">Shelved — this goal was closed without building.</p>
            )}
            {pending && <AmendmentCard amendment={pending} busy={busy} onAccept={onAccept} onReject={onReject} />}
            <h2 className="order__title">
              {intent.purpose ?? <span className="order__unset">Untitled goal</span>}
            </h2>
            {visible.map((s) => (
              <div className="order__sec" key={s.number}>
                <span className="order__n" aria-hidden="true">{s.number}</span>
                <div>
                  <h3>
                    {s.title}
                    {proposed && s.changed && !s.marked && <Mark n={n} />}
                  </h3>
                  {s.content}
                </div>
              </div>
            ))}
            {unchanged.length > 0 && (
              <p className="order__unchanged">
                {unchanged.length === 1 ? "Section" : "Sections"} {formatRuns(unchanged)}{" "}
                {unchanged.length === 1 ? "is" : "are"} unchanged.
              </p>
            )}
          </>
        )}
      </div>

      {status === "drafting" && (
        <footer className="order__foot">
          {confirming ? (
            <>
              <span className="order__foot-text">
                <strong>Shelve this goal?</strong> The fleet stops and the run is archived as shelved. Reopen can bring it back.
              </span>
              <button type="button" className="order__btn" autoFocus onClick={() => setConfirming(false)}>
                Keep
              </button>
              <button
                type="button"
                className="order__btn order__btn--strong"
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
              <span className="order__foot-text">
                {missing ?? `Approving tells all ${seatCount} seats to start building.`}
              </span>
              <button type="button" className="order__btn" disabled={busy} onClick={() => setConfirming(true)}>
                Shelve
              </button>
              <button
                type="button"
                className="order__btn order__btn--ink"
                disabled={busy || missing !== null}
                onClick={() => draft !== null && onApprove(draft)}
              >
                {draft === null ? "Approve" : `Approve draft ${draft}`}
              </button>
            </>
          )}
        </footer>
      )}
      {error && <p className="order__error" role="alert">{error}</p>}
    </section>
  );
}
