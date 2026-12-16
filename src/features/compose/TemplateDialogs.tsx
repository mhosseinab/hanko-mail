import { useState } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Field } from "../../ui/Field";
import { Text } from "../../ui/Text";
import { fillsLeft } from "../../lib/fills";
import type { Draft } from "../../types";

// The composer's template dialogs: naming the open message as a template, and the question
// before sending a message that still has fill-ins.

export function SaveTemplateDialog({ draft, open, onClose }: { draft: Draft; open: boolean; onClose: () => void }) {
  const save = useApp((s) => s.saveTemplate);
  const [name, setName] = useState("");
  const done = async () => {
    if ((await save({ id: 0, name: name.trim(), subject: draft.subject, html: draft.html })) !== null) (setName(""), onClose());
  };
  return (
    <Dialog open={open} onClose={onClose} label="Save as a template" width={440}>
      <form className="flex flex-col gap-4 p-6" onSubmit={(e) => (e.preventDefault(), void done())}>
        <Text variant="heading" as="h2">Save as a template</Text>
        <Text tone="secondary">The subject and the text are kept. To make words into fill-ins, select them in Settings, Signatures, and press Fill-in.</Text>
        <Field label="Template name" value={name} onChange={setName} autoFocus placeholder="Weekly status" />
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" type="submit" disabled={!name.trim()}>Save</Button>
        </div>
      </form>
    </Dialog>
  );
}

export function FillWarningDialog({ onBack }: { onBack: () => void }) {
  const s = useApp();
  const n = fillsLeft(s.draft?.html ?? "");
  return (
    <Dialog open={!!s.fillWarning} onClose={() => void s.answerFillWarning(false)} label="Fill-ins are still empty" width={440}>
      <div className="flex flex-col gap-4 p-6">
        <Text variant="heading" as="h2">{n === 1 ? "A fill-in is still empty" : `${n} fill-ins are still empty`}</Text>
        <Text tone="secondary">They would be sent as they are, highlighted. Tab takes you from one to the next.</Text>
        <div className="flex justify-end gap-2">
          <Button onClick={() => void s.answerFillWarning(true)}>Send anyway</Button>
          <Button variant="primary" onClick={() => (void s.answerFillWarning(false), onBack())}>Go back</Button>
        </div>
      </div>
    </Dialog>
  );
}
