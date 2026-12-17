import { useEffect } from "react";
import { senderList } from "../../lib/senders";
import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { SettingRow } from "../../ui/SettingRow";
import { type IconName } from "../../ui/Icon";
import { Select } from "../../ui/Select";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";

// Settings · Notifications. "notifications", "notify_details" and the
// muted accounts ("notify_muted") decide what the engine announces (db::announcement).
// Calendar reminders switch per account whose Calendar is on; their title follows "notify_details",
// which the card's "Show the event title" also switches (R-36).

const NOTIFY_FOR: { value: string; label: string; icon: IconName; description: string }[] = [
  { value: "all", label: "All new mail", icon: "mail", description: "Every message that arrives in an inbox" },
  { value: "focused", label: "Focused mail only", icon: "inbox", description: "People, not newsletters or notices" },
  { value: "priority", label: "Priority senders only", icon: "user-star", description: "Only the people on your priority list" },
];

const ids = (json: string | undefined): number[] => {
  try {
    const v: unknown = JSON.parse(json ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is number => typeof x === "number") : [];
  } catch {
    return [];
  }
};

export function Notifications() {
  const s = useApp();
  const on = (key: string) => s.settings[key] !== "off";
  const flip = (key: string) => (v: boolean) => void s.setSetting(key, v ? "on" : "off");
  const muted = ids(s.settings.notify_muted);
  const all = on("notifications");
  const notifyFor = s.settings.notify_for ?? (s.settings.focused_inbox === "off" ? "all" : "focused");
  // "Priority senders only" with nobody on the list announces nothing: say so.
  const nobody = notifyFor === "priority" && senderList(s.settings.priority_senders).length === 0 ? " Nobody is on your priority list yet, so no new mail is announced." : "";
  const calendars = (s.calendarAccounts ?? []).flatMap((c) => s.accounts.filter((a) => a.id === c.accountId).map((a) => ({ account: a, on: c.reminders })));
  useEffect(() => void useApp.getState().loadCalendarAccounts(), []);
  return (
    <SettingsPage title="Notifications" subtitle="When HankoMail tells you about new mail and calendar reminders, and what it does in the background.">
      <Card caption="New mail">
        <SettingRow title="Tell me about new mail" description="A notice from your system when mail arrives in an inbox.">
          <Switch label="Tell me about new mail" checked={all} onChange={flip("notifications")} />
        </SettingRow>
        <SettingRow title="Notify me about" description={`Muting an account below still wins. “Focused mail only” needs the Focused inbox.${nobody}`}>
          <div className="w-48"><Select label="Notify me about" hideLabel disabled={!all} value={notifyFor} options={NOTIFY_FOR} onChange={(v) => void s.setSetting("notify_for", v)} /></div>
        </SettingRow>
        <SettingRow title="Show the sender and subject" description="Off: the notice only says that mail arrived, and in which account. Calendar reminders then hide the event title too.">
          <Switch label="Show the sender and subject" checked={on("notify_details")} disabled={!all} onChange={flip("notify_details")} />
        </SettingRow>
        {s.accounts.map((a) => (
          <SettingRow key={a.id} title={a.name} description={a.address}>
            <Switch
              label={`New mail in ${a.name}`}
              checked={!muted.includes(a.id)}
              disabled={!all}
              onChange={(v) => void s.setSetting("notify_muted", JSON.stringify(v ? muted.filter((x) => x !== a.id) : [...muted, a.id]))}
            />
          </SettingRow>
        ))}
      </Card>
      {calendars.length > 0 && (
        <Card caption="Calendar reminders">
          <div className="py-3">
            <Text tone="secondary">Reminders appear as a notice from your system before an event that has one. The event title shows only when “Show the event title” is on, the same setting as “Show the sender and subject”.</Text>
          </div>
          <SettingRow title="Show the event title" description="Off: the notice only says that an event is starting.">
            <Switch label="Show the event title" checked={on("notify_details")} onChange={flip("notify_details")} />
          </SettingRow>
          {calendars.map(({ account: a, on: reminding }) => (
            <SettingRow key={a.id} title={a.name} description={a.address}>
              <Switch label={`Calendar reminders for ${a.name}`} checked={reminding} onChange={(v) => void s.setCalendarReminders(a.id, v)} />
            </SettingRow>
          ))}
        </Card>
      )}
      <Card caption="In the background">
        <SettingRow title="Keep running when the window is closed" description="HankoMail stays in the tray and keeps your mail in sync.">
          <Switch label="Keep running when the window is closed" checked={s.settings.close_to_tray === "on"} onChange={flip("close_to_tray")} />
        </SettingRow>
        <SettingRow title="Start HankoMail when I sign in" description="It opens in the tray, without a window.">
          <Switch label="Start HankoMail when I sign in" checked={s.settings.start_at_login === "on"} onChange={flip("start_at_login")} />
        </SettingRow>
      </Card>
    </SettingsPage>
  );
}
