import { useEffect, useState } from "react";
import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { UpdateNotice } from "./UpdateNotice";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Text } from "../../ui/Text";
import { SettingRow } from "../../ui/SettingRow";
import type { AppInfo } from "../../types";
import { PRIVACY_PAGE, REPOSITORY } from "../../lib/links";

// Settings · About HankoMail: the update, this copy, the project.
export function About() {
  const s = useApp();
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => void s.appInfo().then(setInfo), []);
  const method = info?.updateMethod ?? s.update?.how;
  return (
    <SettingsPage title="About HankoMail" subtitle="Free and open source, under the GPL-3.0-or-later licence.">
      <UpdateNotice about />
      <Card caption="This copy">
        <SettingRow title="Version" description={info ? info.version : "The browser preview with sample mail"}>
          {method === "store" ? <Text tone="secondary">Updated by Microsoft Store</Text> : <>
            <span className="flex items-center gap-2">
              <Checkbox label="Check automatically" checked={s.settings.update_check !== "off"} onChange={(on) => void s.setSetting("update_check", on ? "on" : "off")} />
              <Text variant="small" tone="secondary">Automatically</Text>
            </span>
            <Button onClick={() => void s.checkUpdate()}>Check for updates</Button>
          </>}
        </SettingRow>
        {method === "install" && s.settings.update_check !== "off" && (
          <SettingRow title="Download updates automatically" description="Keep the signed update ready until you quit. You choose when to restart.">
            <Checkbox label="Download updates automatically" checked={s.settings.update_download === "on"} onChange={(on) => void s.setSetting("update_download", on ? "on" : "off")} />
          </SettingRow>
        )}
        <SettingRow title="Database" description={info ? `Schema ${info.schemaVersion}${info.cipher ? ` · ${info.cipher}` : ""}` : "Shown in the desktop app."} />
        <SettingRow title="What’s new" description="See what changed in this version.">
          <Button onClick={() => void s.showWhatsNew()}>Show</Button>
        </SettingRow>
      </Card>
      <Card caption="The project">
        <SettingRow title="Source code and issues" description="Read the code, report a problem or suggest a change.">
          <Button onClick={() => s.openLink(REPOSITORY)}>Open GitHub</Button>
        </SettingRow>
        <SettingRow title="Privacy" description="What HankoMail stores, what it sends, and to whom.">
          <Button onClick={() => s.openLink(PRIVACY_PAGE)}>Read</Button>
        </SettingRow>
        <SettingRow title="Third-party notices" description="The open-source software HankoMail is built with.">
          <Button onClick={() => s.openLink(`${REPOSITORY}/blob/main/THIRD-PARTY-NOTICES.md`)}>Read</Button>
        </SettingRow>
      </Card>
    </SettingsPage>
  );
}
