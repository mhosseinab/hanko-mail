import { useRef } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { MaskedText } from "../../ui/MaskedText";
import { Tag } from "../../ui/Tag";
import { Well } from "../../ui/Well";
import { Text } from "../../ui/Text";

// Review an AI request (plan D11, Figma 14:1891): exactly what leaves this computer, editable,
// placeholders marked. Cancel sends nothing; the primary action is named after the request.

const N = { title: "14:1892", lead: "14:1904", scope: "14:1905", count: "14:1906", attachments: "14:1908", masked: "14:1910", box: "14:1912", text: "14:1914", controls: "14:1916", cancel: "14:1924", go: "14:1930" };
const ACTION: Record<string, string> = { summary: "Generate summary", reply: "Draft reply", draft: "Write draft", rewrite: "Rewrite", ask: "Ask", search: "Search" };
const CAPTION: Record<string, string> = { summary: "Conversation content", reply: "Conversation content", draft: "Your note", rewrite: "Your draft", ask: "Your question and the mail it draws on", search: "Your question" };

export function RequestReview({ nodes = false }: { nodes?: boolean }) {
  const p = useApp((s) => s.sendPreview);
  const text = useRef<HTMLPreElement>(null);
  const n = nodes ? N : undefined;
  if (!p) return null;
  const cancel = () => p.answer(null);
  return (
    <Dialog open onClose={cancel} label="Review AI request" width={640}>
      <div className="flex flex-col gap-5 px-[27px] pb-[43px] pt-[27px]">
        <div data-node={n?.title} className="flex h-8 items-center gap-3">
          <Icon name="shield-check" size={20} tone="success" />
          <span className="flex-1"><Text variant="subject" as="h2">Review AI request</Text></span>
          <IconButton icon="x" label="Close" onClick={cancel} />
        </div>
        <Text tone="secondary" variant="body" node={n?.lead}>Choose what leaves your device before continuing.</Text>
        <div data-node={n?.scope} className="flex h-[30px] items-center gap-2">
          <Tag node={n?.count}>{p.scope}</Tag>
          <Tag node={n?.attachments}>Attachments excluded</Tag>
          {p.hidden.length > 0 && <Tag tone="success" node={n?.masked}>Masked locally</Tag>}
        </div>
        <Well tone="subtle" height={274} roomy node={n?.box}>
          <Text variant="caption" tone="muted">{(CAPTION[p.kind] ?? "Request").toUpperCase()}</Text>
          <MaskedText ref={text} text={p.text} hidden={p.hidden} editable label="The text to send" node={n?.text} />
          {p.hidden.length > 0 && <Text variant="small" tone="muted">Email addresses and personal details have been masked. Point at one to see what it stands for.</Text>}
        </Well>
        <div data-node={n?.controls} className="flex h-7 items-center gap-2">
          <Icon name="pencil" size={18} />
          <Text variant="small" tone="secondary">{`You can edit or remove text before continuing. It goes to ${p.host}.`}</Text>
        </div>
        <div className="flex justify-end gap-3">
          <Button size={40} width={90} onClick={cancel} node={n?.cancel}>Cancel</Button>
          <Button variant="primary" size={40} iconStart="sparkles" width={200} onClick={() => p.answer(text.current?.innerText ?? p.text)} node={n?.go}>{ACTION[p.kind] ?? "Send"}</Button>
        </div>
      </div>
    </Dialog>
  );
}
