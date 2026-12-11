import { useState } from "react";
import { neverSendList } from "../../../lib/ai";
import { Card } from "../../../patterns/Card";
import { useApp } from "../../../state";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { Icon, type IconName } from "../../../ui/Icon";
import { SettingRow } from "../../../ui/SettingRow";
import { Switch } from "../../../ui/Switch";
import { Tag } from "../../../ui/Tag";
import { Text } from "../../../ui/Text";
import { Well } from "../../../ui/Well";
import type { NeverSend } from "../../../types";
import { NeverSendAdd } from "./NeverSendAdd";

// What may be sent (plan D08, Figma 13:1537): preview before sharing, what is always left out
// (guard.rs), the never-send list (setting ai_never_send), a sample preview and the history.

const KIND: Record<NeverSend["kind"], [string, IconName]> = { account: ["Account", "mail"], folder: ["Folder", "folder"], sender: ["Sender", "mail"], domain: ["Domain", "inbox"] };
const ROWS = ["13:1743", "13:1757", "13:1770"];

export function AiPrivacy({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  const [adding, setAdding] = useState(false);
  const [history, setHistory] = useState(false);
  const list = neverSendList(s.settings.ai_never_send);
  const write = (next: NeverSend[]) => void s.setSetting("ai_never_send", JSON.stringify(next));
  const name = (e: NeverSend) => {
    if (e.kind === "account") {
      const a = s.accounts.find((x) => x.id === e.value);
      return a ? `${a.displayName} · ${a.kind === "gmail" ? "Gmail" : a.kind === "outlook" ? "Microsoft" : a.address}` : "An account no longer here";
    }
    if (e.kind === "folder") return s.folders.find((f) => f.id === e.value)?.name ?? "A folder no longer here";
    return e.value;
  };
  return (
    <>
      <Well tone="ai" node={n("13:1709")}>
      <div className="flex h-[104px] items-center gap-4 px-6">
        <Icon name="shield-check" size={20} tone="ai" />
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <Text variant="strong">Preview before sharing</Text>
          <Text tone="secondary">Review and edit a request before it leaves this device.</Text>
        </span>
        <Switch label="Preview before sharing" checked={s.settings.ai_preview !== "off"} onChange={(v) => void s.setSetting("ai_preview", v ? "on" : "off")} node={n("13:1717")} />
        <span className="w-[18px] shrink-0" />
      </div>
      </Well>
      <div data-node={n("13:1719")} className="flex flex-col gap-3">
        <Text variant="heading" as="h2">Excluded by default</Text>
        <div data-node={n("13:1721")} className="flex h-[30px] items-center gap-2">
          {["Attachments", "Sign-in codes", "Encrypted mail", "Warned mail"].map((t) => <Tag key={t}>{t}</Tag>)}
        </div>
      </div>
      <Card form node={n("13:1730")}>
        <div data-node={n("13:1731")} className="flex h-10 items-center">
          <span className="flex-1"><Text variant="heading" as="h3">Never send</Text></span>
          <Button iconStart="plus" onClick={() => setAdding(true)}>Add exclusion</Button>
        </div>
        <div className="-mt-4 flex flex-col">
          {list.length === 0 && <div className="flex h-[60px] items-center"><Text tone="muted">Nothing is excluded yet.</Text></div>}
          {list.map((e, i) => (
            <div key={`${e.kind}-${e.value}`} data-node={n(ROWS[i] ?? "")} className="flex h-[60px] items-center gap-3">
              <Icon name={KIND[e.kind][1]} size={18} />
              <span className="w-[120px] shrink-0"><Text variant="small" tone="secondary">{KIND[e.kind][0]}</Text></span>
              <span className="min-w-0 flex-1"><Text truncate>{name(e)}</Text></span>
              <Button variant="subtle" onClick={() => write(list.filter((x) => x !== e))}>Remove</Button>
            </div>
          ))}
        </div>
      </Card>
      <div className="flex gap-3">
        <Button size={40} width={200} iconStart="shield-check" onClick={() => void s.aiPreviewSample()} node={n("13:1785")}>Preview a request</Button>
        <Button variant="subtle" size={40} onClick={() => (void s.loadAiHistory(), setHistory(true))} node={n("13:1794")}>Request history</Button>
      </div>
      <Text variant="small" tone="secondary">Personal details are masked locally. Excluded mail stays out of AI requests.</Text>
      <NeverSendAdd open={adding} onClose={() => setAdding(false)} onAdd={(e) => write([...list.filter((x) => !(x.kind === e.kind && x.value === e.value)), e])} />
      <Dialog open={history} onClose={() => setHistory(false)} label="Request history" width={640}>
        <div className="flex max-h-[70vh] flex-col gap-3 overflow-y-auto p-6">
          <Text variant="heading" as="h2">Requests in the last 30 days</Text>
          {s.aiHistory && <Text tone="secondary">{`${s.aiHistory.sent} sent · ${s.aiHistory.held} held back`}</Text>}
          {s.aiHistory?.list.map((r) => (
            <SettingRow key={r.id} title={r.subject || r.kind} description={`${r.kind} · ${new Date(r.at * 1000).toLocaleString()} · ${r.result === "held" ? `held back: ${r.reason}` : `sent to ${r.host}`}`}>
              {r.result === "sent" && <Button size={32} onClick={() => void s.showSent(r.id)}>See what was sent</Button>}
            </SettingRow>
          ))}
          <div className="flex justify-end"><Button variant="primary" onClick={() => setHistory(false)}>Done</Button></div>
        </div>
      </Dialog>
    </>
  );
}
