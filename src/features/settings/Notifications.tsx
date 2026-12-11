import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { SettingRow } from "../../ui/SettingRow";
import { Switch } from "../../ui/Switch";

// Settings · Notifications (plan D17, Figma 29:2708). E5: "notifications", "notify_details" and the
// muted accounts ("notify_muted") decide what the engine announces (db::announcement).

const ids = (json: string | undefined): number[] => {
  try {
    const v: unknown = JSON.parse(json ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is number => typeof x === "number") : [];
  } catch {
    return [];
  }
};

export function Notifications({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  const on = (key: string) => s.settings[key] !== "off";
  const flip = (key: string) => (v: boolean) => void s.setSetting(key, v ? "on" : "off");
  const muted = ids(s.settings.notify_muted);
  const all = on("notifications");
  return (
    <SettingsPage title="Notifications" subtitle="When HankoMail tells you about new mail, and what it does in the background.">
      <Card caption="New mail" node={n("29:2884")}>
        <SettingRow title="Tell me about new mail" description="A notice from your system when mail arrives in an inbox." node={n("29:2887")}>
          <Switch label="Tell me about new mail" checked={all} onChange={flip("notifications")} />
        </SettingRow>
        <SettingRow title="Show the sender and subject" description="Off: the notice only says that mail arrived, and in which account." node={n("29:2894")}>
          <Switch label="Show the sender and subject" checked={on("notify_details")} disabled={!all} onChange={flip("notify_details")} />
        </SettingRow>
        {s.accounts.map((a, i) => (
          <SettingRow key={a.id} title={a.displayName} description={a.address} node={n(["29:2903", "29:2910"][i] ?? "")}>
            <Switch
              label={`New mail in ${a.displayName}`}
              checked={!muted.includes(a.id)}
              disabled={!all}
              onChange={(v) => void s.setSetting("notify_muted", JSON.stringify(v ? muted.filter((x) => x !== a.id) : [...muted, a.id]))}
            />
          </SettingRow>
        ))}
      </Card>
      <Card caption="In the background" node={n("29:2914")}>
        <SettingRow title="Keep running when the window is closed" description="HankoMail stays in the tray and keeps your mail in sync." node={n("29:2917")}>
          <Switch label="Keep running when the window is closed" checked={s.settings.close_to_tray === "on"} onChange={flip("close_to_tray")} />
        </SettingRow>
        <SettingRow title="Start HankoMail when I sign in" description="It opens in the tray, without a window." node={n("29:2924")}>
          <Switch label="Start HankoMail when I sign in" checked={s.settings.start_at_login === "on"} onChange={flip("start_at_login")} />
        </SettingRow>
      </Card>
    </SettingsPage>
  );
}
