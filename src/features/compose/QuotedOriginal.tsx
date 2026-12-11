import { useMemo, useState } from "react";
import { Icon } from "../../ui/Icon";
import { Quote } from "../../ui/Quote";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";

// The message answered, under the reply (49:4336): read-only, folded away with "Hide original",
// and moved into the text with "Edit quoted text".
/** `folded`: starts folded, as the narrow composer draws it (R04, 49:7410). */
export function QuotedOriginal({ from, html, onEdit, node, folded }: { from: string; html: string; onEdit: () => void; node?: string; folded?: boolean }) {
  const [shown, setShown] = useState(!folded);
  // Only its text is shown here: the quote is HTML this app wrote from the original's text.
  const paragraphs = useMemo(() => withoutSignOff([...new DOMParser().parseFromString(html.replace(/<br\s*\/?>/gi, "\n"), "text/html").querySelectorAll("p")].map((p) => p.textContent ?? ""), from), [html, from]);
  return (
    <section data-node={node} aria-label="Quoted original" className="flex flex-col gap-4">
      <div className="flex h-6 items-center gap-3">
        <span className="flex min-w-0 flex-1 items-center gap-2">
          <Icon name={shown ? "chevron-down" : "chevron-right"} size={14} />
          <Text variant="small" tone="secondary" truncate>{from}</Text>
        </span>
        {shown && <TextButton label="Edit quoted text" onClick={onEdit} />}
        <TextButton link label={shown ? "Hide original" : "Show original"} onClick={() => setShown(!shown)} />
      </div>
      {shown && <Quote paragraphs={paragraphs} />}
    </section>
  );
}

/** The preview leaves out the sender's sign-off ("Thanks,\nLena"); what is sent keeps it. */
function withoutSignOff(paragraphs: string[], from: string): string[] {
  const last = paragraphs.at(-1)?.trim() ?? "";
  const first = /, (\S+)[^,]* wrote:$/.exec(from)?.[1] ?? "";
  const signOff = paragraphs.length > 1 && last.length <= 40 && last.split("\n").length <= 2 && !!first && last.endsWith(first);
  return signOff ? paragraphs.slice(0, -1) : paragraphs;
}
