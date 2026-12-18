import type { AiReview } from "../../types";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { IconButton } from "../../ui/IconButton";
import { PageStack } from "../../ui/PageStack";
import { Text } from "../../ui/Text";

const titles = {
  probe: "Read scanned invoices and receipts?",
  send: "Review scanned pages",
  confirm: "Check the figures against the scan",
};

const actions = { probe: "Check image support", send: "Send these pages", confirm: "Confirm figures" };

interface Props {
  scan: NonNullable<AiReview["scan"]>;
  host: string;
  text: string;
  answer: (choice: string | null) => void;
}

export function ScanReview({ scan: { stage, model, pictures }, host, text, answer }: Props) {
  const skip = () => answer(null);
  const title = titles[stage];
  const explanation = {
    probe: `Some PDFs have no readable text. Check whether ${model} at ${host} can read this test image. You’ll review each document before any pages are sent. Images may cost extra.`,
    send: `Only send an invoice or receipt. ${model} at ${host} will receive all pages shown below. Images are unmasked and may include names, account details or security codes. Skip the document if any page is sensitive.`,
    confirm: "Check the dates, direction, amounts and reference. Confirm only if they match the document. This step stays on your device.",
  };
  return (
    <Dialog open onClose={skip} label={title} width={700}>
      <div className="flex flex-col gap-4 p-6">
        <div className="flex items-center justify-between gap-3">
          <Text variant="subject" as="h2">{title}</Text>
          <IconButton icon="x" label="Skip" onClick={skip} />
        </div>
        <Text tone={stage === "send" ? "primary" : "secondary"} variant="body">{explanation[stage]}</Text>
        <div className={stage === "probe" ? "flex h-44 flex-col" : "flex h-[38vh] flex-col"}>
          <PageStack pictures={pictures} total={pictures.length} onNearEnd={() => undefined} />
        </div>
        <div className="max-h-28 overflow-auto whitespace-pre-wrap">
          <Text variant={stage === "confirm" ? "strong" : "small"}>{text}</Text>
        </div>
        <div className="flex justify-end gap-3">
          <Button size={40} onClick={skip}>{stage === "probe" ? "Continue without scans" : "Skip document"}</Button>
          <Button size={40} variant="primary" onClick={() => answer("approve")}>{actions[stage]}</Button>
        </div>
      </div>
    </Dialog>
  );
}
