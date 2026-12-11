import { useState } from "react";
import { Board } from "../../design/Board";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { Select } from "../../ui/Select";
import { SplitButton } from "../../ui/SplitButton";
import { Stack } from "../../ui/Stack";
import { Switch } from "../../ui/Switch";
import { Tabs } from "../../ui/Tabs";
import { Field } from "../../ui/Field";
import { Text } from "../../ui/Text";
import { LineField } from "../../ui/LineField";
import { Quote } from "../../ui/Quote";
import { AskField } from "../../ui/AskField";
import { EditorBox } from "../../ui/EditorBox";
import { ListCard } from "../../ui/ListCard";
import { ThemeCard } from "../../ui/ThemeCard";
import { BulletList } from "../../ui/BulletList";
import { TextArea } from "../../ui/TextArea";
import { ProviderCard } from "../../ui/ProviderCard";
import { ChoiceRow } from "../../ui/ChoiceRow";
import { NoteLine } from "../../ui/NoteLine";
import { MenuItem, TallRows } from "../../ui/Menu";
import { Display } from "../../ui/Display";
import { SetupFrame } from "../../patterns/SetupFrame";
import { TextButton } from "../../ui/TextButton";
import { Bubble } from "../../ui/Bubble";
import { CitedText } from "../../ui/CitedText";
import { MaskedText } from "../../ui/MaskedText";
import { RecipientField } from "../../ui/RecipientField";
import { RichEditor } from "../../ui/RichEditor";

// Actions and inputs where page 3:3 draws them (5:207 buttons, 5:206 switch, 35:3489 field), and every
// variant, size and state below the page's own content.
const value = [{ value: "Value", label: "Value" }];
const noop = () => {};

export function Controls() {
  const [people, setPeople] = useState(["Lena Meyer <lena@northstar.example>", "not-an-address"]);
  const [subject, setSubject] = useState("Re: Launch checklist — final review");
  const [on, setOn] = useState(true);
  const [tab, setTab] = useState<"headers" | "source">("headers");
  const [aiTab, setAiTab] = useState<"model" | "privacy" | "memory">("model");
  const [text, setText] = useState("");
  const [undo, setUndo] = useState("10");
  return (
    <>
      <div className="absolute left-[200px] top-[450px]">
        <Board node="5:207" width={1120}>
        <Stack direction="row" gap={3}>
          <Button variant="primary" iconStart="pencil" node="5:209">New message</Button>
          <Button variant="neutral" iconStart="arrow-left" node="5:220">Reply</Button>
          <Button variant="ai" iconStart="sparkles" node="5:232">Summarize</Button>
          <Button variant="subtle" node="5:240">Cancel</Button>
        </Stack>
        </Board>
      </div>
      <div className="absolute left-[920px] top-[1444px]">
        <Stack direction="row" gap={6}>
          <Switch checked={false} onChange={noop} label="Off" node="5:202" />
          <Switch checked onChange={noop} label="On" node="5:204" />
        </Stack>
      </div>
      <div className="absolute left-[1180px] top-[1900px] w-[360px]">
        <Stack gap={5}>
          <Select label="Label" value="Value" options={value} onChange={noop} parts={{ label: "25:1967", box: "25:1968" }} />
          <Select label="Label" value="Value" options={value} onChange={noop} autoFocus parts={{ label: "35:3474", box: "35:3475" }} />
          <Select label="Label" value="Value" options={value} onChange={noop} error="Check this value and try again" parts={{ label: "35:3479", box: "35:3480", message: "35:3488" }} />
          <Select label="Label" value="Value" options={value} onChange={noop} disabled parts={{ label: "35:3484", box: "35:3485" }} />
        </Stack>
      </div>
      <div className="absolute left-[1500px] top-[2700px] w-[1200px]">
        <Stack gap={4}>
          <Text variant="heading">Buttons, sizes and states</Text>
          {([28, 32, 36, 40, 44] as const).map((size) => (
            <Stack key={size} direction="row" gap={3} align="center">
              <Button variant="primary" size={size} iconStart="send">Send</Button>
              <Button variant="neutral" size={size} iconEnd="chevron-down">Any time</Button>
              <Button variant="subtle" size={size}>Discard</Button>
              <Button variant="ai" size={size} iconStart="wand">Polish</Button>
              <Button variant="primary" size={size} disabled>Disabled</Button>
            </Stack>
          ))}
          <Stack direction="row" gap={3} align="center">
            {([24, 28, 32, 44] as const).map((size) => (
              <IconButton key={size} icon="archive" label={`Archive (${size})`} size={size} />
            ))}
            <IconButton icon="flag" label="Flagged" pressed />
            <IconButton icon="trash" label="Delete" disabled />
            <SplitButton label="Send" icon="send" onClick={noop} onMenu={noop} menuLabel="More ways to send" />
            <Switch checked={on} onChange={setOn} label="Example switch" />
          </Stack>
          <Tabs label="Message source" value={tab} onChange={setTab} tabs={[{ value: "headers", label: "Headers" }, { value: "source", label: "Full source" }]} />
          <Tabs label="AI settings" look="button" value={aiTab} onChange={setAiTab} tabs={[{ value: "model", label: "Model & features" }, { value: "privacy", label: "What may be sent" }, { value: "memory", label: "Memory" }]} />
          <div className="w-[360px]">
            <Field label="Email address" value={text} onChange={setText} placeholder="name@example.com" />
            <Select label="Undo send" value={undo} onChange={setUndo} options={[{ value: "5", label: "5 seconds" }, { value: "10", label: "10 seconds" }, { value: "30", label: "30 seconds" }]} />
          </div>
          <Text variant="heading">Writing</Text>
          <div className="flex w-[824px] flex-col">
            <RecipientField label="To" entries={people} onChange={setPeople} suggest={async () => []} chip={(e) => ({ label: e.replace(/\s*<.*>$/, ""), valid: e.includes("@") })} split={(t) => t.split(/[,;]/)} />
            <LineField label="Subject" value={subject} onChange={setSubject} />
            <RichEditor initial="<p>Hi Lena,</p><p>I’ll take a look on <strong>Friday</strong>.</p>" onChange={noop} label="Example text" />
            <Quote paragraphs={["Hi Alex,", "Could you review the open items?"]} />
          </div>
          <Text variant="heading">Asking</Text>
          <div className="flex w-[292px] flex-col gap-4">
            <Bubble>What do I need to do?</Bubble>
            <CitedText parts={["Send Lena your sign-off by Friday at 15:00.", 1, ""]} onCite={noop} />
            <AskField placeholder="Ask about this conversation…" onAsk={noop} />
            <ListCard title="Work · Alex Morgan" detail="Alex Morgan · Product lead, Northstar" selected onClick={noop} />
            <ListCard title="Personal" detail="Alex" onClick={noop} />
            <EditorBox label="Signature" tools={<TextButton label="Bold" onClick={noop} />}>
              <Text>Alex Morgan</Text>
            </EditorBox>
            <ProviderCard title="Your own model" text="Connected and ready when you ask." selected onClick={noop} />
            <TextArea label="About you" value="Keep replies concise." onChange={noop} />
            <BulletList items={["Pin a message to keep it at the top of its folder."]} />
            <ChoiceRow sign="@" title="Other email account" text="IMAP and SMTP" onClick={noop} />
            <TallRows><MenuItem label="A row 44 high, as in a narrow sheet" onSelect={noop} /></TallRows>
            <NoteLine>AI is optional. You can set it up later.</NoteLine>
            <Display size={36}>Your mail.</Display>
            <div className="h-40 w-full">
              <SetupFrame welcome={<Display size={36}>Welcome</Display>} top={48}>Step</SetupFrame>
            </div>
            <ThemeCard name="Dark" description="Light text on a dark window." swatch="dark" selected={false} onClick={noop} />
            <MaskedText text="[Person 1]: Please review the open items." hidden={[{ placeholder: "[Person 1]", value: "Lena Meyer" }]} label="Example request" />
          </div>
        </Stack>
      </div>
    </>
  );
}
