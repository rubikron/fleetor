import { useEffect, useRef, useState, type ReactNode } from "react";
import { Prose } from "./Prose";
import type { Amendment, OrderView } from "./types";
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

function CheckLine({ check, kill }: { check?: string | null; kill?: string }) {
  if (!check && !kill) return null;
  return (
    <span className="order__check">
      {check && <>check <b>{check}</b></>}
      {check && kill && " · "}
      {kill && `kill: ${kill}`}
    </span>
  );
}

function IntentValue({
  label, value, editable, onSave,
}: {
  label: string;
  value: string | null;
  editable: boolean;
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

  const editable = status === "drafting" || status === "none";
  const meta = metaLine(order);
  const suggestion = body.suggested_end_state;
  const chosen = body.options?.filter((o) => o.chosen) ?? [];
  const rejected = body.options?.filter((o) => !o.chosen).map((o) => o.text.replace(/\.$/, "")) ?? [];
  const limits = body.limits ?? {};

  const sections: { title: ReactNode; content: ReactNode }[] = [];
  const add = (title: ReactNode, content: ReactNode) => sections.push({ title, content });

  add(
    <>Intent <span className="order__yours">yours</span></>,
    <div className="order__intent">
      <div className="order__row">
        <span className="order__key">Purpose</span>
        <IntentValue label="Purpose" value={intent.purpose} editable={editable} onSave={(v) => onEditIntent("purpose", v)} />
      </div>
      <div className="order__row">
        <span className="order__key">End state</span>
        <IntentValue label="End state" value={intent.end_state} editable={editable} onSave={(v) => onEditIntent("end_state", v)} />
      </div>
      {editable && suggestion && suggestion !== intent.end_state && (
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
        {body.check ? <span className="mono">{body.check}</span> : <span className="order__unset">Not set yet.</span>}
      </div>
    </div>,
  );

  if (body.situation) add("Situation", <Prose markdown={body.situation} />);

  if (body.assumptions?.length) {
    add(
      "Assumptions",
      <ul>
        {body.assumptions.map((a, i) => (
          <li key={i}>{a.text}<CheckLine check={a.check} /></li>
        ))}
      </ul>,
    );
  }

  if (body.approach || body.options?.length) {
    add(
      "Approach",
      <div>
        {body.approach && <Prose markdown={body.approach} className="order__flow" />}
        {chosen.map((o, i) => (
          <span key={i}> {o.text}</span>
        ))}
        {rejected.length > 0 && (
          <span className="order__rejected"> Considered and rejected: {rejected.join("; ")}.</span>
        )}
      </div>,
    );
  }

  if (body.blocks?.length) {
    add(
      "Blocks",
      <ol>
        {body.blocks.map((b, i) => (
          <li key={i}>{b.outcome}<CheckLine check={b.check} kill={b.kill} /></li>
        ))}
      </ol>,
    );
  }

  if (body.predicted) add("Predicted result", <Prose markdown={body.predicted} />);

  if (limits.spend_usd != null || limits.time_min != null || limits.attempts != null) {
    add(
      "Limits",
      <div className="order__limits">
        {limits.spend_usd != null && <span><b>${limits.spend_usd}</b> spend</span>}
        {limits.time_min != null && <span><b>{limits.time_min} min</b> time</span>}
        {limits.attempts != null && <span><b>{limits.attempts}</b> attempts per block</span>}
      </div>,
    );
  }

  if (body.triggers?.length) {
    add("What needs you", <ul>{body.triggers.map((t, i) => <li key={i}>{t}</li>)}</ul>);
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

        {status === "none" ? (
          <p className="order__empty">No order yet. Orch drafts it beside your conversation.</p>
        ) : (
          <>
            {status === "shelved" && (
              <p className="order__shelved">Shelved — this goal was closed without building.</p>
            )}
            {status === "approved" &&
              order.amendments
                .filter((a) => a.status === "pending")
                .map((a) => (
                  <AmendmentCard key={a.n} amendment={a} busy={busy} onAccept={onAccept} onReject={onReject} />
                ))}
            <h2 className="order__title">
              {intent.purpose ?? <span className="order__unset">Untitled goal</span>}
            </h2>
            {sections.map((s, i) => (
              <div className="order__sec" key={i}>
                <span className="order__n" aria-hidden="true">{i + 1}</span>
                <div>
                  <h3>{s.title}</h3>
                  {s.content}
                </div>
              </div>
            ))}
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
