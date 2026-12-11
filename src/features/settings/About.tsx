import { useEffect, useState } from "react";
import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Text } from "../../ui/Text";
import { SettingRow } from "../../ui/SettingRow";
import type { AppInfo } from "../../types";
import { PRIVACY_PAGE, REPOSITORY } from "../../lib/links";

// Settings · About HankoMail (plan D19, Figma 29:3168): the update, this copy, the project.
export function About({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => void s.appInfo().then(setInfo), []);
  return (
    <SettingsPage title="About HankoMail" subtitle="Free and open source, under the GPL-3.0-or-later licence.">
      {s.update && (
        <Banner tone="info" title={`HankoMail ${s.update.version} is available`} text="It installs in the background and starts the next time you open HankoMail." action={{ label: "Install update", onClick: () => void s.installUpdate() }} node={n("29:3344")} />
      )}
      <Card caption="This copy" node={n("29:3372")}>
        <SettingRow title="Version" description={info ? info.version : "The browser preview with sample mail"} node={n("29:3381")}>
          {/* The automatic check is one of the two requests HankoMail makes for itself: it can be switched off. */}
          <span className="flex items-center gap-2">
            <Checkbox label="Check automatically" checked={s.settings.update_check !== "off"} onChange={(on) => void s.setSetting("update_check", on ? "on" : "off")} />
            <Text variant="small" tone="secondary">Automatically</Text>
          </span>
          <Button onClick={() => void s.checkUpdate()}>Check for updates</Button>
        </SettingRow>
        <SettingRow title="Database" description={info ? `Schema ${info.schemaVersion}${info.cipher ? ` · ${info.cipher}` : ""}` : "Shown in the desktop app."} node={n("29:3386")} />
        <SettingRow title="What’s new" description="See what changed in this version." node={n("29:3397")}>
          <Button onClick={() => void s.showWhatsNew()}>Show</Button>
        </SettingRow>
      </Card>
      <Card caption="The project" node={n("29:3401")}>
        <SettingRow title="Source code and issues" description="Read the code, report a problem or suggest a change.">
          <Button onClick={() => s.openLink(REPOSITORY)}>Open GitHub</Button>
        </SettingRow>
        <SettingRow title="Privacy" description="What HankoMail stores, what it sends, and to whom.">
          <Button onClick={() => s.openLink(PRIVACY_PAGE)}>Read</Button>
        </SettingRow>
        <SettingRow title="Third-party notices" description="The open-source software HankoMail is built with.">
          <Button onClick={() => s.openLink(`${REPOSITORY}/blob/main/NOTICE`)}>Read</Button>
        </SettingRow>
      </Card>
    </SettingsPage>
  );
}
