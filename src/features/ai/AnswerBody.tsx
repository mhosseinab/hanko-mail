import type { ReactNode } from "react";
import { Notice } from "../../patterns/Notice";
import { useApp } from "../../state";
import type { AiAnswer } from "../../types";
import { AmountTable } from "../../ui/AmountTable";
import { CitedText } from "../../ui/CitedText";
import { SourceList } from "../../ui/SourceList";
import { Text } from "../../ui/Text";
import { inFile } from "../mail-list/rows";
import { shape } from "./answer";
import { dayText, isPartial, isUncited, messageRow, money, readable, sourcesOf } from "./found";

// An answer with what it rests on, for Ask Hanko and the search results alike: its text or its
// table, then (after `children`, how much was read) the messages it cites with their quotes checked.

interface AnswerBodyProps {
  result: AiAnswer;
  /** The first paragraph as a heading, the rest quieter (over the search results). */
  lead?: boolean;
  children?: ReactNode;
}

export function AnswerBody({ result: r, lead, children }: AnswerBodyProps) {
  const open = useApp((s) => s.selectMessage);
  const cite = (k: number) => {
    const m = r.sources[k - 1];
    if (m) void open(m.id);
  };
  const { heading, paragraphs } = shape(r.text);
  const numbers = sourcesOf(r);
  return (
    <>
      {isUncited(r) && <Notice tone="warning" icon="alert-triangle" title="No source for this answer" text="The model did not say which message it used. Check it before you rely on it." />}
      {paragraphs.length > 0 && (
        <div className="flex flex-col gap-3 select-text">
          {heading && <Text variant="heading" as="h4">{heading}</Text>}
          {paragraphs.map((p, i) => <CitedText key={i} parts={p} variant={!lead ? "body" : i === 0 ? "heading" : "ui"} tone={lead && i > 0 ? "secondary" : "primary"} onCite={cite} />)}
        </div>
      )}
      {r.rows?.length > 0 && <Amounts result={r} onOpen={cite} />}
      {children}
      {!r.rows?.length && numbers.length > 0 && (
        <SourceList label="Sources" items={numbers.map((k) => ({
          ...messageRow(r.sources[k - 1], (id) => void open(id)),
          file: inFile(r.sources[k - 1].file ? { name: r.sources[k - 1].file!, page: r.sources[k - 1].page ?? null } : null),
          index: k,
          quotes: r.checks?.filter((c) => c.source === k).map((c) => ({ text: c.quote, confirmed: c.confirmed })),
        }))} />
      )}
    </>
  );
}

function Amounts({ result: r, onOpen }: { result: AiAnswer; onOpen: (k: number) => void }) {
  const touch = useApp((s) => s.narrow);
  const partial = isPartial(r);
  const left = r.rows.filter((x) => !x.confirmed).length;
  return (
    <div className="flex flex-col gap-1">
      <AmountTable label="Amounts" touch={touch} onOpen={onOpen}
        rows={r.rows.map((x) => {
          const m = r.sources[x.source - 1];
          return {
            source: m ? x.source : null,
            sourceTitle: m?.subject,
            what: x.what,
            due: x.due ? dayText(x.due) : "None",
            amount: money(x.amount, x.currency),
            warning: !m ? "No source, left out of the total" : x.confirmed ? undefined : "Not confirmed, left out of the total",
          };
        })}
        totals={r.totals.map((t) => ({ label: partial ? "Partial total" : "Total", amount: money(t.amount, t.currency) }))}
      />
      <Text variant="small" tone="secondary" as="p">
        {`From ${readable(r)}.`}
        {left > 0 && ` ${left} unconfirmed ${left === 1 ? "row is" : "rows are"} left out.`}
      </Text>
    </div>
  );
}
