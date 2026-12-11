import { useEffect, useState } from "react";
import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { SettingRow } from "../../ui/SettingRow";
import { Switch } from "../../ui/Switch";
import { Tag } from "../../ui/Tag";
import type { AppInfo } from "../../types";
import { statusOf } from "./AccountList";

// Settings · Storage & sync (plan D18, Figma 29:2930). The engine has no command to open the data
// folder or to empty the opened attachments now (it empties them itself), so those rows say so.

export function Storage({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => void s.appInfo().then(setInfo), []);
  const copy = () => info && void navigator.clipboard.writeText(info.dataDir).then(() => s.showToast("Folder copied"));
  return (
    <SettingsPage title="Storage & sync" subtitle="Your mail is kept encrypted on this computer and kept in step with your mail servers.">
      <Card caption="On this computer" node={n("29:3107")}>
        <SettingRow title="Mail database" description={info ? `${info.cipher ? "encrypted" : "not encrypted"} · ${info.dataDir}` : "Shown in the desktop app."} node={n("29:3116")}>
          {info && <Button onClick={copy}>Copy folder</Button>}
        </SettingRow>
        <SettingRow title="Opened attachments" description="Copies made when you open an attachment are removed when HankoMail starts, and after a day." node={n("29:3127")} />
      </Card>
      <Card caption="Sync" node={n("29:3131")}>
        {s.accounts.map((a, i) => {
          const st = statusOf(s, a);
          const p = s.progress[a.id];
          return (
            <SettingRow key={a.id} title={a.displayName} description={st.attention ? `${p?.message ?? "It needs attention."} Saved mail remains available.` : a.address} node={n(["29:3142", "29:3155"][i] ?? "")}>
              <Tag tone={st.attention ? "warning" : st.tone}>{st.attention ? "Needs attention" : st.text}</Tag>
              {st.attention ? <Button onClick={() => (a.oauth ? void s.reconnectAccount(a.id) : s.setDialog("settings", "accounts"))}>Reconnect</Button> : <Button onClick={() => void s.retryAccount(a.id)}>Sync now</Button>}
            </SettingRow>
          );
        })}
      </Card>
      <Card caption="Usage count" node={n("29:3159")}>
        <SettingRow title="Count this installation" description="One anonymous request a day, so the project knows how many people use it. No identifier and nothing about your mail." node={n("29:3162")}>
          <Switch label="Count this installation" checked={s.settings.usage_stats === "on"} onChange={(v) => void s.setSetting("usage_stats", v ? "on" : "off")} />
        </SettingRow>
      </Card>
    </SettingsPage>
  );
}
