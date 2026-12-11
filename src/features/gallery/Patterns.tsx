import { useState } from "react";
import { AiSurface } from "../../patterns/AiSurface";
import { Card } from "../../patterns/Card";
import { ConversationHeader } from "../../patterns/ConversationHeader";
import { EmptyState } from "../../patterns/EmptyState";
import { FormRow } from "../../patterns/FormRow";
import { GroupLabel } from "../../patterns/GroupLabel";
import { ListHeader } from "../../patterns/ListHeader";
import { OverlayHeader } from "../../patterns/OverlayHeader";
import { PaneToolbar } from "../../patterns/PaneToolbar";
import { Picker } from "../../patterns/Picker";
import { SenderLine } from "../../patterns/SenderLine";
import { SettingsPage } from "../../patterns/SettingsPage";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Divider } from "../../ui/Divider";
import { Field } from "../../ui/Field";
import { IconButton } from "../../ui/IconButton";
import { LabelItem, MenuGroup, MenuItem } from "../../ui/Menu";
import { SettingRow } from "../../ui/SettingRow";
import { Switch } from "../../ui/Switch";
import { Tabs } from "../../ui/Tabs";
import { TextButton } from "../../ui/TextButton";

// The twelve patterns with the design's content, each at a fixed place below the page's own
// parts; design/figma/gallery.json holds the box of the node each was drawn from.
const noop = () => {};
const At = ({ x, y, w, h, children }: { x: number; y: number; w: number; h?: number; children: React.ReactNode }) => (
  <div className="absolute" style={{ left: x, top: y, width: w, height: h }}>
    {children}
  </div>
);

export function Patterns() {
  const [filter, setFilter] = useState<"all" | "unread" | "flagged">("all");
  const [tab, setTab] = useState<"headers" | "source">("headers");
  const [ticked, setTicked] = useState(false);
  return (
    <>
      <At x={200} y={3800} w={1124}>
        <Card caption="Inbox" node="28:2535">
          <SettingRow title="Split the inbox into Focused and Other" description="Mail from people goes to Focused; mailings go to Other."><Switch checked={false} onChange={noop} label="Focused and Other" /></SettingRow>
          <SettingRow title="Keep pinned messages at the top" description="Pinned messages stay above the rest of the folder."><Switch checked onChange={noop} label="Pinned at the top" /></SettingRow>
          <SettingRow title="Show messages as conversations" description="Replies are grouped with the message they answer."><Switch checked onChange={noop} label="Conversations" /></SettingRow>
        </Card>
      </At>
      <At x={200} y={4120} w={1124}>
        <SettingsPage title="AI & privacy" status={{ text: "AI is on", tone: "success" }} toggle={{ checked: true, onChange: noop, label: "AI" }} subtitle="A little help with your mail. Always on your terms." node="13:1454">
          {null}
        </SettingsPage>
      </At>
      <At x={200} y={4260} w={880}>
        <PaneToolbar position="1 of 24" onPrevious={noop} onNext={noop} node="7:428">
          <IconButton icon="archive" label="Archive" onClick={noop} />
          <IconButton icon="trash" label="Delete" onClick={noop} />
          <IconButton icon="clock" label="Snooze" onClick={noop} />
          <IconButton icon="folder" label="Move to" onClick={noop} />
          <IconButton icon="dots" label="More" onClick={noop} />
        </PaneToolbar>
      </At>
      <At x={1200} y={4260} w={340}>
        <ListHeader title="All inboxes" count={12} onMenu={noop} filter={filter} onFilter={setFilter} filters={[{ value: "all", label: "All" }, { value: "unread", label: "Unread" }, { value: "flagged", label: "Flagged" }]} sort={{ label: "Newest", onClick: noop }} selectAll={{ checked: ticked, onChange: setTicked }} node="7:329" />
      </At>
      <At x={1200} y={4400} w={340}>
        <GroupLabel label="Today" node="7:351" />
      </At>
      <At x={200} y={4340} w={816}>
        <ConversationHeader subject="Launch checklist — final review" tags={[{ label: "Inbox", tone: "neutral" }, { label: "Work", tone: "brand" }]} count="3 messages" node="7:470" />
      </At>
      <At x={200} y={4420} w={816}>
        <SenderLine initials="LM" name="Lena Meyer" detail="to me · Work" time="Today, 10:24" onFlag={noop} node="7:498" />
      </At>
      <At x={200} y={4490} w={816}>
        <AiSurface icon="sparkles" title="Catch up on this conversation" action={{ label: "Summarize", onClick: noop }} node="7:478" />
      </At>
      <At x={1100} y={4460} w={400}>
        <Picker label="Move to" query="" onQuery={noop} autoFocus={false} placeholder="Filter folders" note="Labels can be combined. Folders move the message." node="31:3173">
          <MenuGroup title="Personal · Gmail">
            <MenuItem icon="inbox" label="Inbox" onSelect={noop} />
            <MenuItem icon="folder" label="Receipts" selected onSelect={noop} />
            <MenuItem icon="archive" label="Archive" onSelect={noop} />
          </MenuGroup>
          <MenuGroup title="Work · Microsoft">
            <MenuItem icon="folder" label="Projects" onSelect={noop} />
            <MenuItem icon="archive" label="Archive" onSelect={noop} />
          </MenuGroup>
          <Divider />
          <MenuGroup title="Labels">
            <LabelItem label="Work" colour="brand" checked onToggle={noop} />
            <LabelItem label="Personal" colour="success" checked={false} onToggle={noop} />
            <LabelItem label="Receipts" colour="warning" checked={false} onToggle={noop} />
          </MenuGroup>
        </Picker>
      </At>
      <At x={1600} y={4460} w={389} h={340}>
        <EmptyState tag="Inbox is clear" icon="inbox" title="You’re all caught up" text="New messages will appear here." action={{ label: "Back to all mail", onClick: noop }} node="16:2035" />
      </At>
      <At x={200} y={4560} w={1074}>
        <FormRow node="26:2174">
          <Field label="Name shown to recipients" value="Alex Morgan" onChange={noop} />
          <Field label="Email address" value="alex@northstar.example" onChange={noop} />
        </FormRow>
      </At>
      <At x={200} y={4660} w={858}>
        <OverlayHeader
          title="Message source"
          node="41:4094"
          tabs={<Tabs label="Source view" value={tab} onChange={setTab} tabs={[{ value: "headers", label: "Headers" }, { value: "source", label: "Full source" }]} />}
          actions={<Button iconStart="copy" size={40}>Copy</Button>}
          onClose={noop}
        />
      </At>
      <At x={200} y={4760} w={600}>
        <Checkbox label="Example tick box" checked={ticked} onChange={setTicked} />
        <TextButton label="Oldest" iconEnd="chevron-down" onClick={noop} />
      </At>
    </>
  );
}
