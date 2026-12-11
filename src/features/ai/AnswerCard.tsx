import { useRef, useState } from "react";
import { longTime } from "../../lib/dates";
import { AiSurface } from "../../patterns/AiSurface";
import { EmptyState } from "../../patterns/EmptyState";
import { card, STATES } from "../states/states";
import { useApp } from "../../state";
import { CitedText } from "../../ui/CitedText";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import { SourceCard } from "../../ui/SourceCard";
import { Text } from "../../ui/Text";
import { cited, shape } from "./answer";

// The answer over the search results: shown only for a question with "Ask in
// search" on; it appears when ready and never holds back the results under it.

const firstName = (name: string) => name.split(/\s+/)[0] ?? name;

export function AnswerCard() {
  const s = useApp();
  const a = s.answer;
  const dots = useRef<HTMLSpanElement>(null);
  const [menu, setMenu] = useState(false);
  if (!a || a.question !== s.query.trim()) return null;
  const now = new Date();
  if (a.busy)
    return (
      <div className="mt-6">
        <AiSurface icon="sparkles" title="Finding an answer in your mail…" radius={12} roomy="answer" action={{ label: "Stop", onClick: s.closeAnswer }}>
          <Text tone="secondary">The results below are already here; the answer joins them when it is ready.</Text>
        </AiSurface>
      </div>
    );
  if (a.failed)
    return (
      <div className="mt-6 flex justify-center">
        <EmptyState {...card(STATES.aiUnavailable(`No answer this time: ${a.failed}`), () => void s.ask(a.question))} />
      </div>
    );
  const r = a.result;
  if (!r) return null;
  const numbers = cited(r.text).filter((k) => r.sources[k - 1]);
  if (r.held || numbers.length === 0)
    return (
      <div className="mt-6 flex justify-center">
        <EmptyState {...card(STATES.noAnswer(r.held ?? undefined))} />
      </div>
    );
  const open = (k: number) => {
    const src = r.sources[k - 1];
    if (src) void s.selectMessage(src.id);
  };
  const { paragraphs } = shape(r.text);
  return (
    <div className="mt-6">
      <AiSurface
        icon="sparkles"
        title="Answer from your mail"
        radius={12}
        roomy="answer"
        trailing={
          <>
            <Text variant="small" tone="secondary">{numbers.length === 1 ? "1 source" : `${numbers.length} sources`}</Text>
            <span ref={dots} className="flex">
              <IconButton icon="dots" size={24} label="Answer actions" onClick={() => setMenu(true)} />
            </span>
          </>
        }
      >
        {paragraphs.map((p, i) => (
          <CitedText key={i} parts={p} variant={i === 0 ? "heading" : "ui"} tone={i === 0 ? "primary" : "secondary"} onCite={open} />
        ))}
        <div className="flex gap-3">
          {numbers.map((k) => {
            const m = r.sources[k - 1];
            return (
              <div key={k} className="w-[400px] min-w-0">
                <SourceCard index={k} title={m.subject || "(no subject)"} metadata={`${firstName(m.fromName || m.fromAddress)} · ${longTime(new Date(m.date * 1000), now)}`} onOpen={() => open(k)} />
              </div>
            );
          })}
        </div>
      </AiSurface>
      <Menu anchor={dots} open={menu} onClose={() => setMenu(false)} label="Answer actions" width={240}>
        <MenuItem icon="copy" label="Copy the answer" onSelect={() => (setMenu(false), void navigator.clipboard.writeText(r.text).then(() => s.showToast("Copied")))} />
        <MenuItem icon="x" label="Hide the answer" onSelect={() => (setMenu(false), s.closeAnswer())} />
      </Menu>
    </div>
  );
}
