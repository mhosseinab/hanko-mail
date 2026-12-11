import { AccountRow } from "../../ui/AccountRow";
import { AiPrompt } from "../../ui/AiPrompt";
import { AttachmentCard } from "../../ui/AttachmentCard";
import { ExpandBar } from "../../ui/ExpandBar";
import { Well } from "../../ui/Well";
import { Banner } from "../../ui/Banner";
import { InfoLine } from "../../ui/InfoLine";
import { TextButton } from "../../ui/TextButton";
import { MailRow, type MailRowProps } from "../../ui/MailRow";
import { NavItem } from "../../ui/NavItem";
import { SettingRow } from "../../ui/SettingRow";
import { SourceCard } from "../../ui/SourceCard";
import { Stack } from "../../ui/Stack";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import { WindowControls } from "../../ui/WindowControls";

// The mail parts where page 3:3 draws them, then every density and width below.
const noop = () => {};
const row: Omit<MailRowProps, "state"> = {
  sender: "Lena Meyer", initials: "LM", time: "10:24", subject: "Launch checklist — final review", snippet: "Could you review the three open items?", attachment: true, onClick: noop,
};
const LONG = "A very long line ".repeat(12).slice(0, 200);
const quick = { archive: noop, remove: noop, snooze: noop, flag: noop };
const at = (x: number, y: number, w?: number) => ({ left: x, top: y, width: w });

export function Mail() {
  return (
    <>
      <div className="absolute" style={at(224, 780, 188)}><NavItem icon="inbox" label="Inbox" count={12} onClick={noop} node="5:131" parts={{ label: "5:136", count: "5:137" }} /></div>
      <div className="absolute" style={at(428, 780, 188)}><NavItem icon="inbox" label="Inbox" count={12} selected onClick={noop} node="5:138" parts={{ label: "5:140", count: "5:141" }} /></div>
      <div className="absolute" style={at(224, 1030, 340)}><MailRow {...row} state="read" quick={quick} node="5:143" /></div>
      <div className="absolute" style={at(588, 1030, 340)}><MailRow {...row} state="unread" quick={quick} node="5:155" /></div>
      <div className="absolute" style={at(952, 1030, 340)}><MailRow {...row} state="read" selected quick={quick} node="5:163" /></div>
      <div className="absolute" style={at(1316, 1030, 340)}><MailRow {...row} state="read" hover quick={quick} node="45:4083" /></div>
      <div className="absolute" style={at(200, 1230)}><AttachmentCard filename="launch-checklist-v3.pdf" detail="248 KB · Download" kind="pdf" onOpen={noop} node="5:172" /></div>
      <div className="absolute" style={at(580, 1230, 292)}><SourceCard index={1} metadata="Lena Meyer · Today, 10:24" title="Launch checklist — final review" onOpen={noop} node="5:180" /></div>
      <div className="absolute" style={at(200, 1420, 500)}><AiPrompt placeholder="Describe your change…" preset="Polish" onSubmit={noop} node="5:186" /></div>
      <div className="absolute" style={at(640, 1700, 1076)}>
        <SettingRow title="Setting" description="What this setting does." node="25:1973"><Switch checked onChange={noop} label="Setting" /></SettingRow>
      </div>
      <div className="absolute" style={at(220, 1900, 816)}>
        <Stack gap={4}>
          <Banner tone="warning" title="Title" text="Explanation" action={{ label: "Action", onClick: noop }} node="25:1979" />
          <Banner tone="danger" title="Title" text="Explanation" action={{ label: "Action", onClick: noop }} node="25:1997" />
          <Banner tone="info" title="Title" text="Explanation" action={{ label: "Action", onClick: noop }} node="25:2014" />
          <InfoLine>
            <span>Privacy: 2 tracking images removed.</span>
            <span>Images from the internet are hidden.</span>
            <TextButton label="Show images" link onClick={noop} />
          </InfoLine>
        </Stack>
      </div>
      <div className="absolute" style={at(220, 2506)}><WindowControls platform="macos" onMinimise={noop} onMaximise={noop} onClose={noop} node="32:3107" parts={{ close: "32:3108" }} /></div>
      <div className="absolute" style={at(328, 2480)}><WindowControls platform="windows" onMinimise={noop} onMaximise={noop} onClose={noop} node="32:3111" /></div>
      <div className="absolute" style={at(498, 2500)}><WindowControls platform="linux" onMinimise={noop} onMaximise={noop} onClose={noop} node="32:3121" /></div>
      <div className="absolute" style={at(1500, 3100, 1148)}>
        <Stack gap={4}>
          <div className="w-[188px]"><AccountRow initials="G" name="Personal" provider="Gmail" expanded tone="soft" onToggle={noop} /></div>
          <Well><div className="h-16" /></Well>
          <ExpandBar label="2 earlier messages" detail="Alex, Theo" expanded={false} onToggle={noop} />
          <Text variant="heading">Mail rows: densities and widths</Text>
          {(["roomy", "cozy", "compact"] as const).map((d) => (
            <div key={d} className="w-[390px]"><MailRow {...row} state="unread" threadCount={3} flagged density={d} /></div>
          ))}
          <MailRow {...row} state="read" threadCount={3} />
          <div className="w-[300px]"><MailRow {...row} state="read" selected /></div>
          <div className="w-[340px]" data-testid="long-row"><MailRow {...row} state="read" sender={LONG} subject={LONG} /></div>
        </Stack>
      </div>
    </>
  );
}
