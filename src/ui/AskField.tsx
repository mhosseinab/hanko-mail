import { useState } from "react";
import { FOCUS } from "./Button";
import { Icon } from "./Icon";

// The question box at the bottom of Ask Hanko (Figma 7:1012): the question, "Allowed mail only" with
// the shield (only mail the AI settings allow is read), and send. Enter sends; shift-Enter breaks the line.
export function AskField({ placeholder, onAsk, disabled, node }: { placeholder: string; onAsk: (q: string) => void; disabled?: boolean; node?: string }) {
  const [text, setText] = useState("");
  const send = () => {
    if (!text.trim() || disabled) return;
    onAsk(text.trim());
    setText("");
  };
  return (
    <div data-node={node} className="flex h-[100px] w-full flex-col justify-between rounded-4 border border-border bg-surface px-3 pb-3 pt-3">
      <textarea
        aria-label={placeholder}
        placeholder={placeholder}
        value={text}
        rows={1}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            send();
          }
        }}
        className="min-h-0 flex-1 resize-none bg-transparent text-ui text-primary outline-none placeholder:text-secondary"
      />
      <div className="flex items-center gap-1">
        <Icon name="shield-check" size={18} tone="success" />
        <span className="flex-1 text-small text-secondary">Allowed mail only</span>
        <button type="button" aria-label="Ask" disabled={disabled || !text.trim()} onClick={send} className={`inline-flex size-7 cursor-pointer items-center justify-center rounded-3 bg-soft disabled:cursor-not-allowed ${FOCUS}`}>
          <Icon name="send" size={18} tone="brand" />
        </button>
      </div>
    </div>
  );
}
