import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Text } from "../../ui/Text";
import { BulletList } from "../../ui/BulletList";
import { Surface } from "../../ui/Surface";
import { TextButton } from "../../ui/TextButton";
import { REPOSITORY } from "../../lib/links";

// What's new (plan D30, Figma 41:4201): once after an update (seen_version), and from About.
export function WhatsNewDialog({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const w = s.whatsNew;
  const n = (id: string) => (nodes ? id : undefined);
  if (!w) return null;
  // A narrow window shows it as a sheet from the bottom (R11, 43:4747).
  const narrow = s.narrow;
  return (
    <Dialog open onClose={s.dismissWhatsNew} label="What’s new" width={520} sheet={narrow} node={narrow ? n("43:4747") : undefined}>
      <div data-node={n("41:4202")} className="flex flex-col gap-1 px-6 pt-6">
        <Text variant="subject" as="h2">{`What’s new in HankoMail ${w.version}`}</Text>
        <Text tone="secondary">HankoMail was updated. Here is what changed.</Text>
      </div>
      <BulletList items={w.changes} tight={narrow} node={narrow ? undefined : n("41:4205")} />
      {narrow ? (
        <div className="flex h-[81px] items-center justify-between px-6 pb-6 pt-3">
          <TextButton link label="See all changes" onClick={() => s.openLink(`${REPOSITORY}/blob/main/CHANGELOG.md`)} />
          <Button variant="primary" size={44} onClick={s.dismissWhatsNew}>Got it</Button>
        </div>
      ) : (
        <div className="h-[65px]">
          <Surface tone="surface" line="top" direction="row" node={n("41:4230")}>
            <div className="flex size-full items-center justify-between px-6">
              <TextButton link label="See all changes" onClick={() => s.openLink(`${REPOSITORY}/blob/main/CHANGELOG.md`)} />
              <Button variant="primary" size={40} onClick={s.dismissWhatsNew} node={n("41:4233")}>Got it</Button>
            </div>
          </Surface>
        </div>
      )}
    </Dialog>
  );
}
