import type { ReactNode } from "react";
import { citations } from "../../lib/question";
import { Notice } from "../../patterns/Notice";
import { useApp } from "../../state";
import type { AiAnswer } from "../../types";
import { CitedText } from "../../ui/CitedText";
import { FormattedText } from "../../ui/FormattedText";
import { SourceList } from "../../ui/SourceList";
import { Text } from "../../ui/Text";
import { inFile } from "../mail-list/rows";
import { shape } from "./answer";
import { isUncited, messageRow, sourcesOf } from "./found";

// An answer with what it rests on, for Ask Hanko and the search results alike: its text,
// then (after `children`, what was left out) the messages it cites.

interface AnswerBodyProps {
  result: AiAnswer;
  /** The first paragraph as a heading, the rest quieter (over the search results). */
  lead?: boolean;
  onOpen?: (id: number) => void;
  children?: ReactNode;
}

export function AnswerBody({ result: r, lead, children, onOpen }: AnswerBodyProps) {
  const select = useApp((s) => s.selectMessage);
  const open = onOpen ?? select;
  const cite = (k: number) => {
    const m = r.sources[k - 1];
    if (m) void open(m.id);
  };
  const { heading, paragraphs } = shape(r.text);
  const numbers = sourcesOf(r);
  return (
    <>
      {isUncited(r) && <Notice tone="warning" icon="alert-triangle" title="No source for this answer" text="The model did not say which message it used. Check it before you rely on it." />}
      {r.unproven.length > 0 && <Notice tone="warning" icon="alert-triangle" title="Check the figures" text={`Not found in what the model read: ${r.unproven.join(", ")}.`} />}
      {r.html ? <div className="select-text"><FormattedText html={r.html} variant={lead ? "ui" : "body"} split={citations} onCite={cite} /></div> : paragraphs.length > 0 && (
        <div className="flex flex-col gap-3 select-text">
          {heading && <Text variant="heading" as="h4">{heading}</Text>}
          {paragraphs.map((p, i) => <CitedText key={i} parts={p} variant={!lead ? "body" : i === 0 ? "heading" : "ui"} tone={lead && i > 0 ? "secondary" : "primary"} onCite={cite} />)}
        </div>
      )}
      {children}
      {numbers.length > 0 && (
        <SourceList label="Sources" items={numbers.map((k) => ({
          ...messageRow(r.sources[k - 1], (id) => void open(id)),
          file: inFile(r.sources[k - 1].file ? { name: r.sources[k - 1].file!, page: r.sources[k - 1].page ?? null } : null),
          index: k,
        }))} />
      )}
    </>
  );
}
