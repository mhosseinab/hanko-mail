import { useEffect } from "react";
import { FactsDialog, type Fact } from "../../../patterns/FactsDialog";
import { useApp } from "../../../state";

// May the text of attached files be sent to the AI that answers?
export function ReadFilesDialog() {
  const s = useApp();
  useEffect(() => s.declineReadFiles, []);
  const facts: Fact[] = [
    { icon: "paperclip", text: `Only the parts of a file that fit your question go to ${s.aiStatus?.host || "the AI you connect"}. A document you ask for can go whole.` },
    { icon: "shield-check", text: "Personal details in text are masked first. Files of mail you hold back are never sent." },
    { icon: "search", text: "You can review sent text in History. For financial reports, sending unmasked scans always requires a separate preview and approval." },
  ];
  return (
    <FactsDialog
      open={s.readFilesAsked}
      title="Let the AI read attached files?"
      intro="So far, attached files are found here but never sent. With this on, Ask Hanko can also answer from them."
      facts={facts}
      confirm="Turn on"
      cancel="Not now"
      narrow={s.narrow}
      onConfirm={() => void s.agreeReadFiles()}
      onClose={s.declineReadFiles}
    />
  );
}
