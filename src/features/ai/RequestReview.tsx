import { useRef } from "react";
import { ScanReview } from "./ScanReview";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { MaskedText } from "../../ui/MaskedText";
import { Tag } from "../../ui/Tag";
import { Well } from "../../ui/Well";
import { Text } from "../../ui/Text";

// Review an AI request: exactly what leaves this computer, placeholders marked. It can be edited,
// except where the model goes on from what it was sent: in a question, and once a reply looks facts up. Cancel sends nothing.

const ACTION: Record<string, string> = { summary: "Generate summary", reply: "Draft reply", draft: "Write draft", rewrite: "Rewrite" };
const CAPTION: Record<string, string> = { summary: "Conversation content", reply: "Conversation content", draft: "Your note", rewrite: "Your draft", ask: "Your question and the mail it draws on" };

export function RequestReview() {
  const p = useApp((s) => s.sendPreview);
  const text = useRef<HTMLPreElement>(null);
  if (!p) return null;
  if (p.scan) return <ScanReview scan={p.scan} host={p.host} text={p.text} answer={p.answer} />;
  const cancel = () => p.answer(null);
  const editable = p.kind !== "ask" && !p.allowRest;
  return (
    <Dialog open onClose={cancel} label="Review AI request" width={640}>
      <div className="flex flex-col gap-5 px-[27px] pb-[43px] pt-[27px]">
        <div className="flex h-8 items-center gap-3">
          <Icon name="shield-check" size={20} tone="success" />
          <span className="flex-1"><Text variant="subject" as="h2">Review AI request</Text></span>
          <IconButton icon="x" label="Close" onClick={cancel} />
        </div>
        <Text tone="secondary" variant="body">Choose what leaves your device before continuing.</Text>
        <div className="flex h-[30px] items-center gap-2">
          <Tag>{p.scope}</Tag>
          {editable && <Tag>Attachments excluded</Tag>}
          {p.hidden.length > 0 && <Tag tone="success">Masked locally</Tag>}
        </div>
        <Well tone="subtle" height={274} roomy>
          <Text variant="caption" tone="muted">{(p.kind === "reply" && p.allowRest ? "Your note and the mail it draws on" : (CAPTION[p.kind] ?? "Request")).toUpperCase()}</Text>
          <MaskedText ref={text} text={p.text} hidden={p.hidden} editable={editable} label="The text to send" />
          {p.hidden.length > 0 && <Text variant="small" tone="muted">Email addresses and personal details have been masked. Point at one to see what it stands for.</Text>}
        </Well>
        <div className="flex h-7 items-center gap-2">
          <Icon name={editable ? "pencil" : "info-circle"} size={18} />
          <Text variant="small" tone="secondary">{`${editable ? "You can edit or remove text before continuing. " : ""}It goes to ${p.host}.`}</Text>
        </div>
        <div className="flex justify-end gap-3">
          <Button size={40} width={90} onClick={cancel}>Cancel</Button>
          {p.allowRest && <Button size={40} onClick={p.allowRest}>{`Allow the rest of this ${p.kind === "ask" ? "question" : "reply"}`}</Button>}
          <Button variant="primary" size={40} iconStart="sparkles" width={200} onClick={() => p.answer(text.current?.innerText ?? p.text)}>{(!p.allowRest && ACTION[p.kind]) || "Send"}</Button>
        </div>
      </div>
    </Dialog>
  );
}
