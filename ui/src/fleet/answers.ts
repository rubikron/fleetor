// A typed answer to orch's ask (D-516) or a worker's question (D-499): one draft per question, kept while
// views switch and events arrive, and sent only when the operator sends it (D-110).

import { useSyncExternalStore } from "react";
import { answerAsk, resolveNeedsYou, sendAsOperator } from "./api";
import { askNumber, type NeedsYouItem } from "./needsYou";

export interface Answering {
  text: string;
  busy: boolean;
  error: string | null;
}

const EMPTY: Answering = { text: "", busy: false, error: null };
const entries = new Map<string, Answering>();
const listeners = new Set<() => void>();

function put(key: string, patch: Partial<Answering>): void {
  entries.set(key, { ...(entries.get(key) ?? EMPTY), ...patch });
  for (const listener of listeners) listener();
}

export const answerDraft = (key: string): Answering => entries.get(key) ?? EMPTY;
export const setAnswerText = (key: string, text: string) => put(key, { text, error: null });

export function useAnswering(key: string): Answering {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => answerDraft(key),
    () => answerDraft(key),
  );
}

/// A question put to the operator, the only item a sentence can answer.
export const isQuestion = (item: NeedsYouItem): boolean =>
  askNumber(item) !== null || !!item.seat?.startsWith("worker-") && (item.kind === "prompt" || item.key.startsWith("assumption:"));

/// A seat's next question keeps what was being typed to it.
export const draftKey = (item: NeedsYouItem): string => (item.kind === "prompt" && askNumber(item) === null ? `seat:${item.seat}` : item.key);

/// Send the typed words to the seat that asked; `true` once they are on their way.
export async function sendAnswer(item: NeedsYouItem): Promise<string | null> {
  const key = draftKey(item);
  const { text, busy } = answerDraft(key);
  if (!text.trim() || busy || !item.seat) return null;
  put(key, { busy: true, error: null });
  const ask = askNumber(item);
  if (ask !== null) {
    try {
      await answerAsk(ask, text);
    } catch (e) {
      put(key, { busy: false, error: `Not sent: ${String(e)}` });
      return null;
    }
    put(key, { text: "", busy: false });
    return text;
  }
  try {
    const sent = await sendAsOperator(item.seat, text);
    if (sent.outcome !== "accepted") {
      put(key, { busy: false, error: `Not sent: ${sent.outcome}. ${sent.detail ?? "The pane refused it."}` });
      return null;
    }
  } catch (e) {
    put(key, { busy: false, error: `Not sent: ${String(e)}` });
    return null;
  }
  put(key, { text: "", busy: false });
  // A logged question also needs its item closed; the words are the note.
  if (item.kind !== "prompt") {
    try {
      await resolveNeedsYou(item.key, "answer", text);
    } catch (e) {
      put(key, { error: `Sent, but the item stayed open: ${String(e)}` });
    }
  }
  return text;
}
