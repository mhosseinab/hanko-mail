import { useEffect, useState } from "react";
import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { SettingRow } from "../../ui/SettingRow";
import { Tag } from "../../ui/Tag";
import type { AppInfo } from "../../types";
import { statusOf } from "./AccountList";
import { OlderFiles } from "./OlderFiles";

// Settings · Storage & sync. The engine has no command to open the data
// folder or to empty the opened attachments now (it empties them itself), so those rows say so.

export function Storage() {
  const s = useApp();
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => void s.appInfo().then(setInfo), []);
  const files = s.filesProgress;
  const touch = s.narrow ? { size: 44, wide: true } as const : {};
  const copy = () => info && void navigator.clipboard.writeText(info.dataDir).then(() => s.showToast("Folder copied"));
  return (
    <SettingsPage title="Storage & sync" subtitle="Your mail is kept encrypted on this computer and kept in step with your mail servers.">
      <Card caption="On this computer">
        <SettingRow title="Mail database" description={info ? `${info.cipher ? "encrypted" : "not encrypted"} · ${info.dataDir}` : "Shown in the desktop app."}>
          {info && <Button onClick={copy}>Copy folder</Button>}
        </SettingRow>
        <SettingRow title="Opened attachments" description="Copies made when you open an attachment are removed when HankoMail starts, and after a day." />
      </Card>
      <Card caption="Sync">
        {s.accounts.map((a) => {
          const st = statusOf(s, a);
          const p = s.progress[a.id];
          return (
            <SettingRow key={a.id} stack={s.narrow} title={a.name} description={st.attention ? `${p?.message ?? "It needs attention."} Saved mail remains available.` : a.address}>
              <div className={`flex ${s.narrow ? "flex-col items-start gap-3" : "items-center gap-6"}`}>
                <Tag tone={st.attention ? "warning" : st.tone} busy={st.busy}>{st.attention ? "Needs attention" : st.text}</Tag>
                {st.attention ? <Button {...touch} onClick={() => (a.oauth ? void s.reconnectAccount(a.id) : s.setDialog("settings", "accounts"))}>Reconnect</Button> : <Button {...touch} disabled={s.removing.includes(a.id)} onClick={() => void s.retryAccount(a.id)}>Sync now</Button>}
              </div>
            </SettingRow>
          );
        })}
        <OlderFiles />
        {files && files.state !== "idle" && (
          <SettingRow stack={s.narrow} title="Reading attached files" progress={{ value: files.read, max: files.total, quiet: files.state === "paused" }}
            description={`${files.read.toLocaleString("en-US")} of ${files.total.toLocaleString("en-US")} messages. ${files.state === "paused" ? (files.reason ?? "") : "When it is finished, mail is found by the text of its files too."}`.trim()}>
            <div className="flex"><Tag tone="neutral">{files.state === "paused" ? "Paused" : "Reading"}</Tag></div>
          </SettingRow>
        )}
      </Card>
    </SettingsPage>
  );
}
