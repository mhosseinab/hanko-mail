import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Text } from "../../ui/Text";
import { BulletList } from "../../ui/BulletList";
import { Surface } from "../../ui/Surface";
import { TextButton } from "../../ui/TextButton";
import { REPOSITORY } from "../../lib/links";

// What's new: once after an update (seen_version), and from About.
export function WhatsNewDialog() {
  const s = useApp();
  const w = s.whatsNew;
  if (!w) return null;
  // A narrow window shows it as a sheet from the bottom.
  const narrow = s.narrow;
  return (
    <Dialog open onClose={s.dismissWhatsNew} label="What’s new" width={520} sheet={narrow}>
      <div className="flex flex-col gap-1 px-6 pt-6">
        <Text variant="subject" as="h2">{`What’s new in HankoMail ${w.version}`}</Text>
        <Text tone="secondary">HankoMail was updated. Here is what changed.</Text>
      </div>
      <BulletList items={w.changes} tight={narrow} />
      {narrow ? (
        <div className="flex h-[81px] items-center justify-between px-6 pb-6 pt-3">
          <TextButton link label="See all changes" onClick={() => s.openLink(`${REPOSITORY}/blob/main/CHANGELOG.md`)} />
          <Button variant="primary" size={44} onClick={s.dismissWhatsNew}>Got it</Button>
        </div>
      ) : (
        <div className="h-[65px]">
          <Surface tone="surface" line="top" direction="row">
            <div className="flex size-full items-center justify-between px-6">
              <TextButton link label="See all changes" onClick={() => s.openLink(`${REPOSITORY}/blob/main/CHANGELOG.md`)} />
              <Button variant="primary" size={40} onClick={s.dismissWhatsNew}>Got it</Button>
            </div>
          </Surface>
        </div>
      )}
    </Dialog>
  );
}
