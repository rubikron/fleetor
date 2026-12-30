// The Fleet view's side column (D-499): the messages or what is selected, and the composer.

import { useRef, useState } from "react";
import { sendAsOperator } from "../../fleet/api";
import { involves, who, type Receipt, type Select, type ViewMsg, type ViewState } from "../../fleet/view/model";
import { ORCH, type PaneId } from "../../fleet/types";
import { clock, type ViewProps } from "./shared";
import { MessageBox } from "../../ui/MessageBox";
import { useMotion } from "./useMotion";

/// A thread this long is read in the Feed.
const MAX_THREAD = 100;

function Thread({ st, msgs, reduced, onPick }: { st: ViewState; msgs: ViewMsg[]; reduced: boolean; onPick: ViewProps["onPick"] }) {
  const list = useRef<HTMLDivElement>(null);
  useMotion(list, reduced);
  if (msgs.length === 0) return <p className="fl-mute">No messages yet.</p>;
  return (
    <div className="fl-thread" ref={list}>
      {msgs.map((m) => (
        <button key={m.id} type="button" className="fl-mrow" data-flip={m.id} onClick={() => onPick("thread", m.thread)}>
          <span className="mh">
            {who(m.from)} to {who(m.to)}
            {m.refused && ", not delivered"}
            <span>{clock(m.t - st.start)}</span>
          </span>
          <span>{m.body}</span>
        </button>
      ))}
      {msgs.length === MAX_THREAD && <p className="fl-mute">The last {MAX_THREAD}. The Feed has the rest.</p>}
    </div>
  );
}

const passed = (r: Receipt) => r.status === "exit 0";

function ReceiptRow({ r }: { r: Receipt }) {
  return (
    <div className="fl-rcpt">
      <code>{r.check}</code>
      <span className={passed(r) ? "" : "fl-hot"}>
        {passed(r) ? "Check passed" : "Check failed"}, {r.status}
        {r.commit ? `, commit ${r.commit.slice(0, 7)}` : ""}
      </span>
    </div>
  );
}

const STATE_WORD = { open: "open", doing: "being built", failed: "check failed", passed: "check passed", merged: "merged", dropped: "dropped" };

/// Kept while views switch.
const composer = { to: ORCH as PaneId, text: "" };

export function useComposer() {
  const [to, setTo] = useState(composer.to);
  const [text, setText] = useState(composer.text);
  return {
    to,
    text,
    setTo: (v: PaneId) => setTo((composer.to = v)),
    setText: (v: string) => setText((composer.text = v)),
  };
}

export function SidePane({ st, select, reduced, onPick, onClose, draft }: {
  st: ViewState;
  select: Select;
  reduced: boolean;
  onPick: ViewProps["onPick"];
  onClose: () => void;
  draft: ReturnType<typeof useComposer>;
}) {
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const to = st.seats[draft.to] ? draft.to : ORCH;

  const send = async () => {
    const body = draft.text.trim();
    if (!body || busy) return;
    setBusy(true);
    setFailed(null);
    try {
      const sent = await sendAsOperator(to, draft.text);
      if (sent.outcome === "accepted") draft.setText("");
      else setFailed(`${sent.outcome}: ${sent.detail ?? "the pane refused"}`);
    } catch (e) {
      setFailed(String(e));
    } finally {
      setBusy(false);
    }
  };

  const threadOf = (test: (m: ViewMsg) => boolean) => <Thread st={st} msgs={st.msgs.filter(test).slice(-MAX_THREAD)} reduced={reduced} onPick={onPick} />;
  let head = "Messages";
  let body: React.ReactNode = <Thread st={st} msgs={st.msgs.slice(-12).reverse()} reduced={reduced} onPick={onPick} />;
  let open = false;
  if (select?.type === "seat" && st.seats[select.id]) {
    const seat = st.seats[select.id];
    const part = seat.task && st.parts.find((p) => p.id === seat.task!.part);
    open = true;
    head = seat.name;
    body = (
      <>
        <dl>
          <dt>Harness</dt>
          <dd>{seat.harness || "unknown"}</dd>
          <dt>Now</dt>
          <dd className={seat.urgent ? "fl-hot" : ""}>{seat.word}</dd>
          <dt>Task</dt>
          <dd>{seat.task ? seat.task.full : seat.name === ORCH ? "Keeps your goal in view" : "None claimed yet"}</dd>
          <dt>Why</dt>
          <dd>{part ? `${part.name}: ${part.end}` : (st.goal?.full ?? "No goal yet")}</dd>
          <dt>Files</dt>
          <dd>{seat.task?.files.length ? seat.task.files.map((f) => <code key={f}>{f} </code>) : "None"}</dd>
        </dl>
        {st.receipts
          .filter((r) => r.who === seat.name)
          .map((r, i) => (
            <ReceiptRow key={i} r={r} />
          ))}
        <h4>Conversation</h4>
        {threadOf((m) => involves(m, seat.name))}
      </>
    );
  } else if (select?.type === "part" && st.parts.some((p) => p.id === select.id)) {
    const part = st.parts.find((p) => p.id === select.id)!;
    const on = st.workers.filter((n) => st.seats[n].task?.part === part.id);
    const receipts = st.receipts.filter((r) => r.part === part.id);
    open = true;
    head = part.name;
    body = (
      <>
        <p>{part.end}</p>
        <h4>On it now</h4>
        <div className="fl-chips">
          {on.length > 0 ? (
            on.map((n) => (
              <button key={n} type="button" className="fl-ctl" onClick={() => onPick("seat", n)}>
                {n}
              </button>
            ))
          ) : (
            <span className="fl-mute">Nobody</span>
          )}
        </div>
        <h4>Tasks</h4>
        {part.tasks.map((k) => (
          <div className="fl-tline" key={k.number}>
            <span className={k.state === "dropped" ? "struck" : ""}>{k.full}</span>
            <span className={k.state === "failed" ? "fl-hot" : "fl-mute"}>{STATE_WORD[k.state]}</span>
          </div>
        ))}
        <h4>Receipts</h4>
        {receipts.length > 0 ? receipts.map((r, i) => <ReceiptRow key={i} r={r} />) : <p className="fl-mute">None yet.</p>}
        <h4>Conversation</h4>
        {threadOf((m) => m.part === part.id)}
      </>
    );
  } else if (select?.type === "thread") {
    open = true;
    head = "Thread";
    body = threadOf((m) => m.thread === select.id);
  }

  return (
    <aside className="fl-insp" aria-label="Details">
      <div className="ihead">
        <h3>{head}</h3>
        {open ? (
          <button type="button" className="fl-ctl" onClick={onClose}>
            Close
          </button>
        ) : (
          <span className="fl-mute">newest first</span>
        )}
      </div>
      <div className="ibody" key={select ? select.type + select.id : "log"}>
        {body}
      </div>
      <form
        className="fl-compose"
        onSubmit={(e) => {
          e.preventDefault();
          void send();
        }}
      >
        <label htmlFor="fl-to">You, to</label>
        <select id="fl-to" className="fl-ctl" value={to} onChange={(e) => draft.setTo(e.target.value)}>
          {[ORCH, ...st.workers].map((n) => (
            <option key={n} value={n}>
              {n}
            </option>
          ))}
        </select>
        <MessageBox
          className="fl-ctl"
          aria-label="Your message"
          placeholder={`Message ${to}`}
          value={draft.text}
          onText={draft.setText}
          onSend={() => void send()}
        />
        <button type="submit" className="fl-ctl" disabled={busy}>
          {busy ? "Sending…" : "Send"}
        </button>
        {failed && (
          <span className="act-result act-result--bad" role="alert">
            {failed}
          </span>
        )}
      </form>
    </aside>
  );
}
