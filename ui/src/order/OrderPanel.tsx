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
  prefix?: string;
  unset: ReactNode;
  onSave(next: string): void;
}) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState("");
  const cancelled = useRef(false);
  const shown = value === null ? unset : <>{prefix}{value}</>;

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
    "Intent",
    <>
      <div className="order__yours">YOURS · ONLY YOU EDIT THE PURPOSE ABOVE AND THIS END STATE</div>
      <div className="order__done">
        <IntentValue
          label="End state"
          value={intent.end_state}
          editable={editable}
          hint={hint}
          prefix="Done when "
          unset={<span className="order__unset">Done when … <span className="order__hint">Not set yet</span></span>}
          onSave={(v) => onEditIntent("end_state", v)}
        />
      </div>
      {drafted && suggestion && suggestion !== intent.end_state && (
        <div className="order__suggest">
          orch suggests: “{suggestion}”
          <button type="button" className="order__link" disabled={busy} onClick={() => onEditIntent("end_state", suggestion)}>
            Use this
          </button>
        </div>
      )}
      <div className="order__ownc">check: {shown.check ?? <span className="order__unset">not set yet</span>}</div>
    </>,
    diff.changed.check,
  );

  const prose = (current: string | undefined, next: string | undefined) => {
    if (next) return <Prose markdown={next} className="order__flow" />;
    return current ? <span className="del">{current}</span> : null;
  };

  if (shown.situation || body.situation) {
    add("Situation", <div>{prose(body.situation, shown.situation)}</div>, diff.changed.situation);
  }

  if (diff.assumptions.length) {
    add(
      "Assumptions",
      <ul>
        {diff.assumptions.map((row, i) => (
          <li key={i}>
            <RowText row={row} text={row.item.text} n={n} />
            {row.item.check && <> <span className={`order__mono ${detailTone(row) ?? ""}`}>check: {row.item.check}</span></>}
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
    add(
      "Blocks",
      <ul className="order__blocks">
        {diff.blocks.map((row, i) => (
          <li key={i} className="order__blk">
            <span className="order__outcome"><RowText row={row} text={row.item.outcome} n={n} /></span>
            <span className={`order__mono ${detailTone(row) ?? ""}`}>
              {row.item.check && `check: ${row.item.check}`}
              {row.state === "same" && row.detailChanged && <Mark n={n} />}
            </span>
            <span className={`order__mono order__kill ${detailTone(row) ?? ""}`}>
              {row.item.kill && `kill: ${row.item.kill}`}
            </span>
          </li>
        ))}
      </ul>,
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
            {s.check && <> <span className="order__mono">check: {s.check}</span></>}
            {s.from_run && <span className="order__from"> from the last run's review</span>}{" "}
          </span>
        ))}
      </p>,
      diff.changed.triggers,
      diff.triggers.some((r) => isMarked(r) && r.state !== "removed"),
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
      <div className="order__scroll">
        {status === "none" ? (
          <p className="order__empty">
            The order fills in here as you and orch talk. You write the intent; orch drafts the rest.
          </p>
        ) : (
          <>
            <header className="order__head">
              <h2 className="order__title">
                <IntentValue
                  label="Purpose"
                  value={intent.purpose}
                  editable={editable}
                  hint={hint}
                  unset={<span className="order__unset">Untitled goal</span>}
                  onSave={(v) => onEditIntent("purpose", v)}
                />
              </h2>
              {meta && <span className="order__meta">{meta}</span>}
            </header>
            {accepted.length > 0 && (
              <p className="order__history">
                Amended: {accepted.map((a) => `A${a.n} (${a.from === "operator" ? "you" : a.from})`).join(", ")}
              </p>
            )}
            {status === "shelved" && (
              <p className="order__shelved">Shelved — this goal was closed without building.</p>
            )}
            {pending && <AmendmentCard amendment={pending} busy={busy} onAccept={onAccept} onReject={onReject} />}
            {visible.map((s) => (
              <div className="order__sec" key={s.number}>
                <span className="order__n" aria-hidden="true">{s.number}</span>
                <h3>
                  {s.title}
                  {proposed && s.changed && !s.marked && <Mark n={n} />}
                </h3>
                {s.content}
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
              <span className="order__confirm">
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
              <button
                type="button"
                className="order__btn order__btn--ink"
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
