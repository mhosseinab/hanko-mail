import { useRef, useState } from "react";
import { AiSurface } from "../../patterns/AiSurface";
import { EmptyState } from "../../patterns/EmptyState";
import { card, STATES } from "../states/states";
import { useApp } from "../../state";
import { isLocal } from "../../state/question";
import { IconButton } from "../../ui/IconButton";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";
import { AnswerBody } from "./AnswerBody";
import { answerText, coverage, dropped, isEmpty, leftOut, sourcesOf, unsearched } from "./found";

// The answer over the search results: shown only for a question with "Ask in
// search" on; it appears when ready and never holds back the results under it.

export function AnswerCard() {
  const s = useApp();
  const a = s.answer;
  const dots = useRef<HTMLSpanElement>(null);
  const [menu, setMenu] = useState(false);
  if (!a || a.question !== s.query.trim()) return null;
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
  const { result: r, found } = a;
  const tried = found ? [dropped(found), unsearched(found.withoutText)].filter(Boolean).join(" ") : "";
  // A search alone answers it: how many there are, and the messages are the results below.
  if (!r)
    return found && a.plan && isLocal(a.plan) ? (
      <div className="mt-6 flex flex-col gap-1">
        <span className="flex items-baseline gap-2">
          <Text variant="title">{found.total.toLocaleString("en-US")}</Text>
          <Text variant="body">{found.total === 1 ? "message matches" : "messages match"}</Text>
        </span>
        {tried && <Text variant="small" tone="secondary" as="p">{tried}</Text>}
      </div>
    ) : null;
  if (r.held || isEmpty(r))
    return (
      <div className="mt-6 flex justify-center">
        <EmptyState {...card(STATES.noAnswer([r.held, tried].filter(Boolean).join(" ") || undefined))} />
      </div>
    );
  const sources = sourcesOf(r).length;
  const rest = leftOut(r, found ?? null);
  return (
    <div className="mt-6">
      <AiSurface
        icon="sparkles"
        title="Answer from your mail"
        radius={12}
        roomy="answer"
        trailing={
          <>
            {sources > 0 && <Text variant="small" tone="secondary">{sources === 1 ? "1 source" : `${sources} sources`}</Text>}
            <span ref={dots} className="flex">
              <IconButton icon="dots" size={24} label="Answer actions" onClick={() => setMenu(true)} />
            </span>
          </>
        }
      >
        <AnswerBody result={r} lead>
          {r.matching > 0 && <Text variant="small" tone="secondary" as="p">{[`${coverage(r)}.`, rest && `${rest}.`, tried].filter(Boolean).join(" ")}</Text>}
        </AnswerBody>
      </AiSurface>
      <Menu anchor={dots} open={menu} onClose={() => setMenu(false)} label="Answer actions" width={240}>
        <MenuItem icon="copy" label="Copy the answer" onSelect={() => (setMenu(false), void navigator.clipboard.writeText(answerText(r)).then(() => s.showToast("Copied")))} />
        <MenuItem icon="x" label="Hide the answer" onSelect={() => (setMenu(false), s.closeAnswer())} />
      </Menu>
    </div>
  );
}
