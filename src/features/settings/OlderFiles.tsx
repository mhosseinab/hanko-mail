import { useEffect, useRef, useState } from "react";
import { useApp } from "../../state";
import { Field } from "../../ui/Field";
import { SettingRow } from "../../ui/SettingRow";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import { useOlderDays, type End } from "./useOlderDays";

// Storage & sync: downloading older mail again to read its attached files, and for which days.

export function OlderFiles() {
  const s = useApp();
  const days = useOlderDays();
  const [left, setLeft] = useState(false);
  /** Pressed, and waiting for the dates to be stored: a second press then changes nothing. */
  const waiting = useRef(false);
  useEffect(() => days.flush, []);

  const title = "Read files attached to older mail";
  const turn = async (on: boolean) => {
    if (!on) return void s.setSetting("files_older", "off");
    if (waiting.current) return;
    waiting.current = true;
    setLeft(true);
    const stored = await days.settled();
    waiting.current = false;
    if (stored) await s.setSetting("files_older", "on");
  };
  const field = (end: End, label: string) => (
    <div className={s.narrow ? "w-full" : "w-[280px]"}>
      <Field label={label} type="date" value={days.text(end)} error={days.error(end, left)} onChange={(text, unfinished) => (setLeft(false), days.change(end, text, unfinished))} onBlur={() => (setLeft(true), days.flush())} />
    </div>
  );
  return (
    <>
      <SettingRow title={title} description="Downloads older mail again from your mail server, at most 500 MB a day for each account, so that search finds the text of its files. Files in new mail are always read.">
        <Switch label={title} checked={s.settings.files_older === "on"} onChange={(v) => void turn(v)} />
      </SettingRow>
      <div className="flex flex-col gap-2 pb-4">
        <div className={s.narrow ? "flex flex-col gap-3" : "flex gap-4"}>{field("from", "From")}{field("to", "To")}</div>
        <Text tone="secondary">Leave empty for no limit. Both days are included.</Text>
      </div>
    </>
  );
}
