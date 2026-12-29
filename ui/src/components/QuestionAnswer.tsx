// The field under a worker's question (D-499): the operator's own words, sent as a
// message to the worker who asked.

import { draftKey, sendAnswer, setAnswerText, useAnswering } from "../fleet/answers";
import type { NeedsYouItem } from "../fleet/needsYou";

export function QuestionAnswer({ item, onAnswered }: { item: NeedsYouItem; onAnswered?: (answer: string) => void }) {
  const key = draftKey(item);
  const { text, busy, error } = useAnswering(key);
  const send = () => void sendAnswer(item).then((sent) => sent !== null && onAnswered?.(sent));
  const prompt = item.choices.length > 0 ? "Or type your own answer" : "Type your answer";
  return (
    <form
      className="answer"
      onSubmit={(e) => {
        e.preventDefault();
        send();
      }}
    >
      <textarea
        className="answer__text"
        rows={Math.min(5, text.split("\n").length)}
        value={text}
        placeholder={prompt}
        aria-label={`Your answer to ${item.seat}`}
        onChange={(e) => setAnswerText(key, e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            e.currentTarget.blur();
          } else if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            send();
          }
        }}
      />
      <button type="submit" className="btn" disabled={busy || !text.trim()}>
        {busy ? "Sending…" : "Send"}
      </button>
      {error && (
        <span className="act-result act-result--bad answer__error" role="alert">
          {error}
        </span>
      )}
    </form>
  );
}
