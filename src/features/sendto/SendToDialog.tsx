import { useState } from "react";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { CodeText } from "../../ui/CodeText";
import { Dialog } from "../../ui/Dialog";
import { Divider } from "../../ui/Divider";
import { Icon } from "../../ui/Icon";
import { SettingRow } from "../../ui/SettingRow";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import { DialogHeader } from "../../patterns/DialogHeader";
import { placeList } from "../../lib/places";

// The preview before "Send to" (frame 12b): where it posts, exactly the JSON that goes, and the
// choice to add the text.
export function SendToDialog() {
  const s = useApp();
  const [text, setText] = useState(false);
  const place = s.sendingTo ? placeList(s.settings.send_to_places)[s.sendingTo.place] : undefined;
  const close = () => (setText(false), s.closeSendTo());
  const flip = (on: boolean) => (setText(on), void s.previewSendTo(on));
  const title = `Send to ${place?.name ?? ""}`;
  return (
    <Dialog open={!!place} onClose={close} label={title} width={560}>
      <DialogHeader title={title} icon="webhook" tile onClose={close} />
      <div className="flex flex-col gap-4 px-6 pt-4 pb-6">
        <div className="flex min-w-0 items-center gap-1.5">
          <Icon name="lock" size={14} tone="success" />
          <Text variant="small" tone="secondary" truncate>{`POST to ${place?.url ?? ""} · certificate checked`}</Text>
        </div>
        <div className="flex min-h-0 flex-col gap-2">
          <Text variant="caption" tone="secondary" as="h3" caps>Exactly what leaves this computer</Text>
          <div className="flex max-h-[320px] min-h-0 flex-col"><CodeText words filled scroll="What is sent">{s.sendToPreview}</CodeText></div>
        </div>
        <div className="flex flex-col pt-1">
          <Divider />
          <SettingRow title="Include the message text" description="Off sends subject, sender and date only.">
            <Switch label="Include the message text" checked={text} onChange={flip} />
          </SettingRow>
        </div>
        <div className="flex justify-end gap-2 pt-1">
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" onClick={() => void s.sendTo(text).then(() => setText(false))}>Send</Button>
        </div>
      </div>
    </Dialog>
  );
}
