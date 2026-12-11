import { useApp } from "../../../state";
import { Button, FOCUS } from "../../../ui/Button";
import { Icon, type IconName } from "../../../ui/Icon";
import { MaskedText } from "../../../ui/MaskedText";
import { Text } from "../../../ui/Text";
import { tookText } from "../../../lib/ai";
import type { AiSent } from "../../../backend/generated";

// AI & privacy · History · one sent request (frame 08d): where it went and exactly what left this
// computer, placeholders set off. Held requests are not kept, so only sent ones open here.

const DAY = 86400;
const when = (at: number) => new Date(at * 1000).toLocaleString(undefined, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

export function AiRequestDetails({ sent, label, icon }: { sent: AiSent; label: string; icon: IconName }) {
  const s = useApp();
  const r = sent.request;
  const copy = () => void navigator.clipboard.writeText(sent.text).then(() => s.showToast("Copied"), () => s.showToast("Could not copy. Select the text and copy it."));
  const kept = new Date((r.at + 30 * DAY) * 1000).toLocaleDateString(undefined, { day: "numeric", month: "long" });
  const facts: [string, string][] = [["When", when(r.at)], ["Sent to", r.host], ["Model", r.model], ["Took", r.tookMs == null ? "—" : tookText(r.tookMs)]];
  return (
    <section aria-label="Request details" className="flex flex-col gap-5">
      <button type="button" onClick={s.closeSent} className={`flex w-fit cursor-pointer items-center gap-1.5 rounded-2 text-ui text-secondary hover:text-primary ${FOCUS}`}>
        <Icon name="arrow-left" size={16} />History
      </button>
      <div className="flex flex-col gap-1.5">
        <span className="flex items-center gap-1.5"><Icon name={icon} size={16} /><Text variant="small" tone="secondary">{label}</Text></span>
        <h2 className="m-0 text-heading text-primary">{r.subject || label}</h2>
      </div>
      <dl className="grid grid-cols-4 rounded-4 border border-border">
        {facts.map(([k, v]) => (
          <div key={k} className="flex flex-col gap-1 border-r border-border px-4 py-3 last:border-r-0">
            <dt><Text variant="small" tone="secondary">{k}</Text></dt>
            <dd className="m-0"><Text truncate>{v}</Text></dd>
          </div>
        ))}
      </dl>
      <div className="rounded-4 border border-border">
        <div className="flex items-center justify-between border-b border-border py-2 pl-4 pr-2">
          <Text variant="strong">Exactly what was sent</Text>
          <Button size={32} iconStart="copy" onClick={copy}>Copy</Button>
        </div>
        <div className="p-4"><MaskedText text={sent.text} label="Exactly what was sent" /></div>
      </div>
      <div className="flex flex-col gap-1">
        <Text variant="small" tone="secondary">Underlined placeholders were masked on this computer: the AI never saw what is behind them.</Text>
        <Text variant="small" tone="secondary">{`Kept until ${kept}, then deleted with the rest of the history.`}</Text>
      </div>
    </section>
  );
}
