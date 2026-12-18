import { useState } from "react";
import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Select } from "../../ui/Select";
import { SettingRow } from "../../ui/SettingRow";
import { Switch } from "../../ui/Switch";
import { ManageList } from "./ManageList";
import { SendToPlaces } from "./SendToPlaces";
import { placeList } from "../../lib/places";
import { SenderNames } from "./SenderNames";

// Settings · Mail: the inbox, what a message may load, sending. Each
// change is saved and applies at once.

const list = (json: string | undefined): string[] => {
  try {
    const v: unknown = JSON.parse(json ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
};
const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const MARK_READ = [
  { value: "open", label: "When opened" },
  { value: "delay", label: "After a few seconds" },
  { value: "manual", label: "Only when I mark it" },
];
const UNDO = ["0", "5", "10", "20", "30"].map((v) => ({ value: v, label: v === "0" ? "Off" : `${v} seconds` }));

export function MailSettings() {
  const s = useApp();
  const [manage, setManage] = useState<"images" | "blocked" | "priority" | "sendto" | null>(null);
  const on = (key: string, dflt: boolean) => (s.settings[key] ?? (dflt ? "on" : "off")) !== "off";
  const flip = (key: string) => (v: boolean) => void s.setSetting(key, v ? "on" : "off");
  const images = list(s.settings.image_senders);
  const blocked = list(s.settings.blocked_senders);
  const priority = list(s.settings.priority_senders);
  // Names mail gave the senders on a list, for its rows (2b).
  const names = Object.fromEntries(s.items.map((m) => [m.fromAddress.toLowerCase(), m.fromName]));
  const domains = blocked.filter((b) => !b.includes("@") || b.startsWith("@")).length;
  const people = blocked.length - domains;
  return (
    <SettingsPage title="Mail" subtitle="How the inbox is arranged, what a message may load, and how mail is sent.">
      <Card caption="Inbox">
        <SettingRow title="Split the inbox into Focused and Other" description="Adds Focused and Other to the inbox filters. Mail from people you write to goes to Focused.">
          <Switch label="Split the inbox into Focused and Other" checked={on("focused_inbox", false)} onChange={flip("focused_inbox")} />
        </SettingRow>
        <SettingRow title="Screen people who write to you for the first time" description="Their first mail waits in Screener, without a notice, until you allow or block them. Everyone you have written to or who is in your inbox now is allowed. Works while HankoMail runs; your phone still shows the mail.">
          <Switch label="Screen people who write to you for the first time" checked={s.settings.screen_new_senders === "on"} onChange={(v) => void s.setScreening(v)} />
        </SettingRow>
        <SettingRow title="Give Newsletters and Notifications their own views" description="Each gets a view with its own unread count. With Focused and Other on, messages also stay in their usual tab. With the split off, they leave All inboxes.">
          <Switch label="Give Newsletters and Notifications their own views" checked={on("kind_views", true)} onChange={flip("kind_views")} />
        </SettingRow>
        <SettingRow title="Sort Other into Newsletters and Notifications" description="With the split on, Other lists bulk mail under Newsletters and Notifications headings, each of which you can close. Off, Other is one list by date.">
          <Switch label="Sort Other into Newsletters and Notifications" checked={on("other_kinds", true)} onChange={flip("other_kinds")} />
        </SettingRow>
        <SettingRow title="Group mail from the same sender" description="A sender's mail of one kind shows as one row with a count, which opens to list it.">
          <Switch label="Group mail from the same sender" checked={on("group_by_sender", true)} onChange={flip("group_by_sender")} />
        </SettingRow>
        <SettingRow title="Keep pinned messages at the top" description="Pinned mail stays above the rest of its folder until you unpin it.">
          <Switch label="Keep pinned messages at the top" checked={on("pinned_top", true)} onChange={flip("pinned_top")} />
        </SettingRow>
        <SettingRow title="Show messages as conversations" description="Replies are kept together with the mail they answer.">
          <Switch label="Show messages as conversations" checked={on("conversations", true)} onChange={flip("conversations")} />
        </SettingRow>
        <SettingRow title="Priority senders" description={priority.length ? `${plural(priority.length, "entry", "entries")}: always Focused, always announced, marked before the name.` : "Nobody yet. Mark a sender from a message's menu."}>
          <Button label="Manage priority senders" onClick={() => setManage("priority")}>Manage</Button>
        </SettingRow>
        <SettingRow title="Send to" description={placeList(s.settings.send_to_places).length ? `${plural(placeList(s.settings.send_to_places).length, "place")} in a message's menu.` : "Post a message's details to a web address, such as a Slack or n8n webhook."}>
          <Button label="Manage Send to places" onClick={() => setManage("sendto")}>Manage</Button>
        </SettingRow>
        <SettingRow title="Mark messages as read" description="When an unread message you open counts as read.">
          <div className="w-48"><Select label="Mark messages as read" hideLabel value={s.settings.mark_read ?? "open"} options={MARK_READ} onChange={(v) => void s.setSetting("mark_read", v)} /></div>
        </SettingRow>
      </Card>
      <Card caption="Privacy">
        <SettingRow title="Hide images from the internet" description="Images load only when you ask, or always for senders you choose. When off, they load in every message except in Junk and from senders that may be forged.">
          <Switch label="Hide images from the internet" checked={s.settings.remote_images !== "on"} onChange={(hide) => void s.setSetting("remote_images", hide ? "off" : "on")} />
        </SettingRow>
        <SettingRow title="Senders whose images always load" description={images.length ? plural(images.length, "sender") : "None yet"}>
          <Button onClick={() => setManage("images")}>Manage</Button>
        </SettingRow>
      </Card>
      <Card caption="Sending">
        <SettingRow title="Undo send" description="A sent message waits this long before it leaves.">
          <div className="w-40"><Select label="Undo send" hideLabel value={s.settings.undo_seconds ?? "10"} options={UNDO} onChange={(v) => void s.setSetting("undo_seconds", v)} /></div>
        </SettingRow>
        <SettingRow title="Blocked senders" description={blocked.length ? `${[people && plural(people, "sender"), domains && plural(domains, "domain")].filter(Boolean).join(" and ")} go straight to Junk.` : "Nobody is blocked."}>
          <Button onClick={() => setManage("blocked")}>Manage</Button>
        </SettingRow>
      </Card>
      <SenderNames />
      <ManageList open={manage === "images"} onClose={() => setManage(null)} title="Senders whose images always load" text="Their messages show pictures from the internet without asking. Only senders your server confirmed can be added from a message." entries={images} onChange={(e) => void s.setSetting("image_senders", JSON.stringify(e))} adding="Add a sender" addressesOnly />
      <SendToPlaces open={manage === "sendto"} onClose={() => setManage(null)} />
      <ManageList open={manage === "priority"} onClose={() => setManage(null)} title="Priority senders" icon="user-star" iconTone="warning" names={names} text="Their mail is always Focused, always announced unless the account is muted, and marked with this icon before their name. Start an entry with @ for a whole domain." entries={priority} onChange={(e) => void s.setSetting("priority_senders", JSON.stringify(e))} adding="Add an address or domain" />
      <ManageList open={manage === "blocked"} onClose={() => setManage(null)} title="Blocked senders" text="Mail from these addresses and domains goes to Junk as it arrives." entries={blocked} onChange={(e) => void s.setSetting("blocked_senders", JSON.stringify(e))} adding="Block an address or domain" />
    </SettingsPage>
  );
}
