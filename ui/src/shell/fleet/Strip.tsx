// The caption row (D-499): what is happening, or what needs the operator, then the zoom.

import { useState, type ReactNode } from "react";
import { QuestionAnswer } from "../../components/QuestionAnswer";
import { isWorkerQuestion } from "../../fleet/answers";
import type { NeedsYouItem } from "../../fleet/needsYou";
import type { MessageEvent } from "../../fleet/types";
import type { ViewState } from "../../fleet/view/model";
import { itemActions, titleOf, type NeedsYouActions, type RowFeedback } from "../Overview";
import type { OrderView } from "../../order/types";

export interface NeedsProps {
  items: NeedsYouItem[];
  act: NeedsYouActions;
  feedback: Record<string, RowFeedback>;
  resolved: { item: NeedsYouItem; text: string }[];
  onDismiss: () => void;
  messages: MessageEvent[];
  order: OrderView | null;
  orderBusy: boolean;
  onApprove: (draft: number) => void;
  onOpenOrder: () => void;
  onOpenIntegration: () => void;
}

/// A question reads in full; every other item as the needs-you list words it.
const wordsOf = (item: NeedsYouItem, messages: MessageEvent[]) => {
  if (item.kind !== "prompt") return titleOf(item);
  return `${item.seat} asks: ${messages.find((m) => `prompt:${m.seq}` === item.key)?.body ?? item.text}`;
};

function needing(needs: NeedsProps, at: number, step: () => void): ReactNode {
  const { items, act, feedback, resolved, order } = needs;
  const answered = resolved.find((r) => isWorkerQuestion(r.item) && !items.some((i) => i.key === r.item.key));
  if (answered)
    return (
      <>
        <div className="fl-say">
          <p>
            <b>Answered.</b> {wordsOf(answered.item, needs.messages)}
          </p>
          <p className="fl-mute">{answered.text}</p>
        </div>
        <div className="acts">
          <button type="button" className="fl-ctl" onClick={needs.onDismiss}>
            OK
          </button>
        </div>
      </>
    );
  if (order?.status === "drafting" && order.draft !== null && !order.approved) {
    const ready = order.intent.purpose && order.intent.end_state && order.body.check;
    return (
      <>
        <p className="fl-say">
          <b className="fl-hot">Needs you.</b> {ready ? "Approve the order?" : "orch drafted an order. It needs your purpose and end state."}
        </p>
        <div className="acts">
          {ready && (
            <button type="button" className="fl-ctl primary" disabled={needs.orderBusy} onClick={() => needs.onApprove(order.draft!)}>
              Approve the order
            </button>
          )}
          <button type="button" className="fl-ctl" onClick={needs.onOpenOrder}>
            Open Order
          </button>
        </div>
      </>
    );
  }
  if (items.length === 0) return null;
  const item = items[at % items.length];
  const f = feedback[item.key];
  return (
    <>
      <p className="fl-say">
        <b className="fl-hot">Needs you.</b> {wordsOf(item, needs.messages)}
        {item.ask && <span className="fl-mute"> {item.ask}</span>}
        {f?.bad && (
          <span className="act-result act-result--bad" role="alert">
            {" "}
            {f.bad}
          </span>
        )}
      </p>
      <div className="acts">
        {itemActions(item, act, f?.busy)}
        {items.length > 1 && (
          <button type="button" className="fl-ctl" onClick={step}>
            Next of {items.length}
          </button>
        )}
      </div>
      {isWorkerQuestion(item) && <QuestionAnswer item={item} onAnswered={(a) => act.onAnswered?.(item, a)} />}
    </>
  );
}

export function Strip({ st, live, needs, zoom }: { st: ViewState; live: boolean; needs: NeedsProps; zoom: ReactNode }) {
  const [at, setAt] = useState(0);
  const waiting = live ? needing(needs, at, () => setAt((n) => n + 1)) : null;
  const handedOff = live && st.handoffAt !== null && !needs.order?.amendments.some((a) => a.status === "pending");
  const moment = st.moments[st.moments.length - 1];
  return (
    <div className="fl-strip" aria-live="polite">
      {waiting ?? (
        <>
          {handedOff ? (
            <>
              <p className="fl-say">
                <b className="fl-hot">Needs you.</b> orch handed off the finished work. Only you can land it.
              </p>
              <div className="acts">
                <button type="button" className="fl-ctl primary" onClick={needs.onOpenIntegration}>
                  Open Integration
                </button>
              </div>
            </>
          ) : moment ? (
            <p className="fl-say">
              <b>{moment.name}.</b> {moment.say}
            </p>
          ) : (
            <p className="fl-say fl-mute">Nothing has happened yet.</p>
          )}
          <span className="count">
            {st.workers.length} {st.workers.length === 1 ? "worker" : "workers"}, {st.merged} of {st.total} tasks merged
          </span>
        </>
      )}
      {zoom}
    </div>
  );
}
