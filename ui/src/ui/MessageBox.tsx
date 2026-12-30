// A message field: Enter sends, Shift+Enter adds a line, and it grows to five lines (D-517).

import type { TextareaHTMLAttributes } from "react";

interface Props extends Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "onChange" | "value"> {
  value: string;
  onText: (text: string) => void;
  onSend: () => void;
}

export function MessageBox({ value, onText, onSend, ...rest }: Props) {
  return (
    <textarea
      {...rest}
      rows={Math.min(5, value.split("\n").length)}
      value={value}
      onChange={(e) => onText(e.target.value)}
      onKeyDown={(e) => {
        if (e.key !== "Enter" || e.shiftKey || e.nativeEvent.isComposing) return;
        e.preventDefault();
        onSend();
      }}
    />
  );
}
