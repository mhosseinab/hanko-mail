import { useApp } from "../../../state";
import { BackButton } from "../../../ui/BackButton";
import { Button } from "../../../ui/Button";
import { Facts, Panel } from "../../../ui/Facts";
import { Icon, type IconName } from "../../../ui/Icon";
import { MaskedText } from "../../../ui/MaskedText";
import { Text } from "../../../ui/Text";
import { tookText } from "../../../lib/ai";
import type { AiSent } from "../../../types";

// AI & privacy · History · one sent request (frame 08d): where it went and exactly what left this
// computer, placeholders set off. Held requests are not kept, so only sent ones open here.

const DAY = 86400;
const when = (at: number) => new Date(at * 1000).toLocaleString(undefined, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

export function AiRequestDetails({ sent, label, icon }: { sent: AiSent; label: string; icon: IconName }) {
  const s = useApp();
  const r = sent.request;
  const passages = r.kind === "meaning"; // a day of passages for search by meaning: only their number is kept
  const copy = () => void navigator.clipboard.writeText(sent.text).then(() => s.showToast("Copied"), () => s.showToast("Could not copy. Select the text and copy it."));
  const kept = new Date((r.at + 30 * DAY) * 1000).toLocaleDateString(undefined, { day: "numeric", month: "long" });
  const facts: [string, string][] = [["When", when(r.at)], ["Sent to", r.host], ["Model", r.model], ["Took", r.tookMs == null ? "—" : tookText(r.tookMs)]];
  return (
    <section aria-label="Request details" className="flex flex-col gap-5">
      <BackButton label="History" onClick={s.closeSent} />
      <div className="flex flex-col gap-1.5">
        <span className="flex items-center gap-1.5"><Icon name={icon} size={16} /><Text variant="small" tone="secondary">{label}</Text></span>
        <Text variant="heading" as="h2">{r.subject || label}</Text>
      </div>
      <Facts facts={facts} />
      {passages ? <Text tone="secondary">{sent.text}</Text> : <Panel bar={<><Text variant="strong">Exactly what was sent</Text><Button size={32} iconStart="copy" onClick={copy}>Copy</Button></>}>
        <MaskedText text={sent.text} label="Exactly what was sent" />
      </Panel>}
      <div className="flex flex-col gap-1">
        {!passages && <Text variant="small" tone="secondary">Underlined placeholders were masked on this computer: the AI never saw what is behind them.</Text>}
        <Text variant="small" tone="secondary">{`Kept until ${kept}, then deleted with the rest of the history.`}</Text>
      </div>
    </section>
  );
}
