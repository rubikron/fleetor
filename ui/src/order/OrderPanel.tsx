import { useEffect, useRef, useState, type ReactNode } from "react";
import { diffBodies, isMarked, type Row } from "./diff";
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

const isMac = /Mac/.test(navigator.platform);

function metaLine(order: OrderView): string | null {
  if (order.status === "shelved") return "shelved";
  if (order.status === "approved" && order.approved) return `approved · rev ${order.approved.draft}`;
  return order.draft === null ? null : `draft · rev ${order.draft}`;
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

const detailTone = (row: Row<unknown>) =>
  row.state === "removed" ? "del" : row.state === "new" || row.detailChanged ? "ins" : undefined;

function IntentValue({
  label, value, editable, hint, prefix, unset, onSave,
}: {
  label: string;
  value: string | null;
  editable: boolean;
  hint?: string;
  prefix?: ReactNode;
  unset: ReactNode;
  onSave(next: string): void;
}) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState("");
  const cancelled = useRef(false);
  const shown = value === null ? unset : <>{prefix}{value}</>;

  if (!editable) return <span>{shown}</span>;

  if (!editing) {
    const open = () => {
      cancelled.current = false;
      setText(value ?? "");
      setEditing(true);
    };
    if (value === null) {
      return (
        <span>
          {unset}
          <button type="button" className="order__link" aria-label={`Edit ${label}`} onClick={open}>
            Edit
          </button>
        </span>
      );
    }
    return (
      <button type="button" className="order__value" aria-label={`Edit ${label}: ${value}`} onClick={open}>
        {shown}
      </button>
    );
  }

  return (
    <span className="order__editing">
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
    </span>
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
        <span className="order__mute">from {amendment.from === "operator" ? "you" : amendment.from}</span>
        {amendment.seats.length > 0 && <span className="order__seats">{amendment.seats.join(" ")}</span>}
      </div>
      <p>{amendment.note}</p>
      <div className="order__actions">
        <button type="button" className="order__btn" disabled={busy} onClick={() => onReject(amendment.n)}>
          Reject
        </button>
        <button type="button" className="order__btn order__btn--primary" disabled={busy} onClick={() => onAccept(amendment.n)}>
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

  type Section = { title: string; name: string; note?: string; content: ReactNode; changed: boolean; marked: boolean };
  const sections: Section[] = [];
  /// `name` stands for the section in the unchanged line; `marked`: the content carries its own A{n}.
  const add = (title: string, name: string, content: ReactNode, changed = false, marked = false, note?: string) =>
    sections.push({ title, name, content, changed, marked, note });

  add(
    "Intent",
    "intent",
    <>
      <div className="order__intent">
        <IntentValue
          label="End state"
          value={intent.end_state}
          editable={editable}
          hint={hint}
          prefix={<span className="order__mute">Done when </span>}
          unset={<span className="order__mute">Done when not set yet</span>}
          onSave={(v) => onEditIntent("end_state", v)}
        />
      </div>
      {drafted && suggestion && suggestion !== intent.end_state && (
        <div className="order__suggest">
          <span>orch suggests “{suggestion}”</span>
          <button type="button" className="order__btn" disabled={busy} onClick={() => onEditIntent("end_state", suggestion)}>
            Use this
          </button>
        </div>
      )}
      <div className="order__check">
        {shown.check ? <code>{shown.check}</code> : <span className="order__mute">No check yet</span>}
      </div>
    </>,
    diff.changed.check,
    false,
    "only you edit the purpose and end state",
  );

  const prose = (current: string | undefined, next: string | undefined) => {
    if (next) return <Prose markdown={next} className="order__flow" />;
    return current ? <span className="del">{current}</span> : null;
  };

  if (shown.situation || body.situation) {
    add("Situation", "situation", <div>{prose(body.situation, shown.situation)}</div>, diff.changed.situation);
  }

  if (diff.assumptions.length) {
    add(
      "Assumptions",
      "assumptions",
      <ul>
        {diff.assumptions.map((row, i) => (
          <li key={i}>
            <RowText row={row} text={row.item.text} n={n} />
            {row.item.check && <> <code className={detailTone(row)}>{row.item.check}</code></>}
            {row.state === "same" && row.detailChanged && <Mark n={n} />}
          </li>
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
      "approach",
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
    const kills = diff.blocks.some((row) => row.item.kill);
    add(
      "Blocks",
      "blocks",
      <table className="order__blocks">
        <thead>
          <tr>
            <th>Outcome</th>
            <th>Check</th>
            {kills && <th>Kill</th>}
          </tr>
        </thead>
        <tbody>
          {diff.blocks.map((row, i) => (
            <tr key={i}>
              <td><RowText row={row} text={row.item.outcome} n={n} /></td>
              <td className={detailTone(row)}>
                {row.item.check && <code>{row.item.check}</code>}
                {row.state === "same" && row.detailChanged && <Mark n={n} />}
              </td>
              {kills && <td className={`order__kill ${detailTone(row) ?? ""}`}>{row.item.kill}</td>}
            </tr>
          ))}
        </tbody>
      </table>,
      diff.changed.blocks,
      diff.blocks.some((r) => isMarked(r) && r.state !== "removed"),
    );
  }

  const limitsText = (l: Limits = {}) =>
    [
      l.spend_usd != null && `$${l.spend_usd}`,
      l.time_min != null && `${l.time_min} min`,
      l.attempts != null && `${l.attempts} attempts per block`,
    ].filter(Boolean).join(" · ");
  const limits = limitsText(shown.limits);
  const oldLimits = limitsText(body.limits);

  if (body.predicted || shown.predicted || limits || oldLimits) {
    add(
      "Predicted result · Limits",
      "limits",
      <div>
        {prose(body.predicted, shown.predicted)}{" "}
        {(limits || oldLimits) && (
          <span className={limits ? "order__mono" : "order__mono del"}>{limits || oldLimits}</span>
        )}
      </div>,
      diff.changed.predicted || diff.changed.limits,
    );
  }

  if (diff.triggers.length || order.standing_orders.length) {
    add(
      "What needs you · Standing orders",
      "standing orders",
      <p>
        {diff.triggers.map((row, i) => (
          <span key={i}>
            <RowText row={row} text={row.item} n={n} />
            {/[.!?]$/.test(row.item) ? "" : "."}{" "}
          </span>
        ))}
        {order.standing_orders.length > 0 && "Standing: "}
        {order.standing_orders.map((s, i) => (
          <span key={i}>
            {s.text}
            {s.check && <> <code>{s.check}</code></>}
            {s.from_run && <span className="order__mute"> from the last run's review</span>}{" "}
          </span>
        ))}
      </p>,
      diff.changed.triggers,
      diff.triggers.some((r) => isMarked(r) && r.state !== "removed"),
    );
  }

  const visible = proposed ? sections.filter((s) => s.changed) : sections;
  const unchanged = proposed ? sections.filter((s) => !s.changed).map((s) => s.name) : [];
  const unchangedLine = unchanged.length === 0 ? "" : (() => {
    const list = unchanged.length === 1 ? unchanged[0] : `${unchanged.slice(0, -1).join(", ")} and ${unchanged[unchanged.length - 1]}`;
    return `${list[0].toUpperCase()}${list.slice(1)} ${unchanged.length === 1 ? "is" : "are"} unchanged.`;
  })();

  const missing =
    draft === null ? "Waiting for orch's first draft."
    : !intent.purpose ? "Set the purpose to approve."
    : !intent.end_state ? "Set the end state to approve."
    : !body.check ? "Waiting for orch's check to approve."
    : null;

  const approvable = status === "drafting" && !confirming && !busy && missing === null;
  const approve = () => draft !== null && onApprove(draft);

  return (
    <section
      className="order"
      aria-label="Order"
      tabIndex={-1}
      onKeyDown={(e) => {
        const mod = isMac ? e.metaKey : e.ctrlKey;
        if (!mod || e.key !== "Enter" || e.target instanceof HTMLTextAreaElement) return;
        // also keeps a focused Shelve or Keep from being clicked by the chord
        e.preventDefault();
        if (approvable && !e.repeat) approve();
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
      ) : (
        <>
          <header className="order__head">
            <h2 className="order__title">
              <IntentValue
                label="Purpose"
                value={intent.purpose}
                editable={editable}
                hint={hint}
                unset={<span className="order__mute">Untitled goal</span>}
                onSave={(v) => onEditIntent("purpose", v)}
              />
            </h2>
            {meta && <span className="order__meta">{meta}</span>}
          </header>
          <div className="order__scroll">
            {accepted.length > 0 && (
              <p className="order__note-line">
                Amended: {accepted.map((a) => `A${a.n} (${a.from === "operator" ? "you" : a.from})`).join(", ")}
              </p>
            )}
            {status === "shelved" && (
              <p className="order__note-line">Shelved — this goal was closed without building.</p>
            )}
            {pending && <AmendmentCard amendment={pending} busy={busy} onAccept={onAccept} onReject={onReject} />}
            {visible.map((s) => (
              <div className="order__sec" key={s.name}>
                <h3 className="order__label">
                  <span>{s.title}</span>
                  {proposed && s.changed && !s.marked && <Mark n={n} />}
                  {s.note && <span className="order__label-note">{s.note}</span>}
                </h3>
                {s.content}
              </div>
            ))}
            {unchangedLine && <p className="order__note-line">{unchangedLine}</p>}
          </div>
        </>
      )}

      {status === "drafting" && (
        <footer className="order__foot">
          {confirming ? (
            <>
              <span className="order__confirm">
                <strong>Shelve this goal?</strong> The fleet stops and the run is archived as shelved.
              </span>
              <button type="button" className="order__btn" autoFocus onClick={() => setConfirming(false)}>
                Keep
              </button>
              <button
                type="button"
                className="order__btn order__btn--primary"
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
                className="order__btn order__btn--primary"
                title={`Approving tells all ${seatCount} seats to start building.`}
                disabled={busy || missing !== null}
                onClick={approve}
              >
                Approve and build <kbd className="order__kbd">{isMac ? "⌘↵" : "Ctrl ↵"}</kbd>
              </button>
              <button type="button" className="order__btn" disabled={busy} onClick={() => setConfirming(true)}>
                Shelve
              </button>
              <span className="order__note">{missing ?? "Orch drafts; you approve."}</span>
            </>
          )}
        </footer>
      )}
      {error && <p className="order__error" role="alert">{error}</p>}
    </section>
  );
}
