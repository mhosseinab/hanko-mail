import { useEffect, useState } from "react";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Field } from "../../ui/Field";
import { Text } from "../../ui/Text";

/** Add a link to the selected text: a web address or mailto: only. */
export function LinkDialog({ open, onClose, onLink }: { open: boolean; onClose: () => void; onLink: (href: string) => void }) {
  const [href, setHref] = useState("https://");
  useEffect(() => {
    if (open) setHref("https://");
  }, [open]);
  const ok = /^(https?:\/\/\S+|mailto:\S+@\S+)$/i.test(href.trim());
  return (
    <Dialog open={open} onClose={onClose} label="Link" width={440}>
      <div className="flex flex-col gap-4 p-6">
        <Text variant="heading">Link</Text>
        <Field label="Address" value={href} onChange={setHref} autoFocus error={href !== "https://" && !ok ? "A web address (https://…) or mailto:." : undefined} />
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>Cancel</Button>
          <Button variant="primary" disabled={!ok} onClick={() => (onLink(href.trim()), onClose())}>Add link</Button>
        </div>
      </div>
    </Dialog>
  );
}
