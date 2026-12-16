import { useState } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { CodeText } from "../../ui/CodeText";
import { Dialog } from "../../ui/Dialog";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import { placeList } from "../../lib/places";

// The preview before "Send to": exactly the JSON that goes, and the choice to add the text.
export function SendToDialog() {
  const s = useApp();
  const [text, setText] = useState(false);
  const place = s.sendingTo ? placeList(s.settings.send_to_places)[s.sendingTo.place] : undefined;
  const close = () => (setText(false), s.closeSendTo());
  const flip = (on: boolean) => (setText(on), void s.previewSendTo(on));
  const title = `Send to ${place?.name ?? ""}`;
  return (
    <Dialog open={!!place} onClose={close} label={title} width={560}>
      <div className="flex flex-col gap-4 p-6">
        <Text variant="heading" as="h2">{title}</Text>
        <Text tone="secondary">{`This goes to ${place ? new URL(place.url).host : ""}, and nothing else of the message.`}</Text>
        <div className="flex max-h-[320px] min-h-0 flex-col"><CodeText words scroll="What is sent">{s.sendToPreview}</CodeText></div>
        <div className="flex items-center justify-between gap-4">
          <Text>Include the message text</Text>
          <Switch label="Include the message text" checked={text} onChange={flip} />
        </div>
        <div className="flex justify-end gap-2">
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" onClick={() => void s.sendTo(text).then(() => setText(false))}>Send</Button>
        </div>
      </div>
    </Dialog>
  );
}
