import { aiOn } from "../../lib/ai";
import { Fragment, useEffect, useRef } from "react";
import { EmptyState } from "../../patterns/EmptyState";
import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import { Button } from "../../ui/Button";
import { AskField } from "../../ui/AskField";
import { Divider } from "../../ui/Divider";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { ScopeSwitch } from "../../ui/ScopeSwitch";
import { Tag } from "../../ui/Tag";
import { Text } from "../../ui/Text";
import { WorkSign } from "../folders/WorkSign";
import { messages } from "../ai/found";
import { card, STATES } from "../states/states";
import { AskProvider } from "./AskProvider";
import { AskStart } from "./AskStart";
import { TurnView } from "./TurnView";
import { nowText } from "./TurnWork";

// Ask Hanko: questions about the open conversation or about all allowed mail, each with what is
// being looked up, and then the messages the answer rests on.

/** Said aloud as a question goes on; what is drawn says it in its own place. */
function progress(turn: Turn | undefined): string {
  if (!turn) return "";
  if (turn.busy) return nowText(turn);
  if (turn.checkpoint) return "Paused. You can resume this question.";
  return turn.failed ? "No answer this time" : "Finished";
}

export function AskPanel() {
  const s = useApp();
  const narrow = s.narrow;
  const size = narrow ? 44 : 28;
  const latest = useRef<HTMLDivElement>(null);
  const count = s.detail ? Math.max(1, s.thread.length) : 0;
  const here = s.askScope === "conversation";
  const ready = aiOn(s.settings, "ask");
  const last = s.chat.find(t => t.busy) ?? s.chat.find(t => t.id === s.lastAsked) ?? s.chat.at(-1);
  useEffect(() => {
    latest.current?.scrollIntoView?.({ block: "start" });
  }, [last?.id, last?.busy]);
  if (!ready) {
    const off = s.settings.ai_consent !== "yes";
    const disabled = s.settings.ai_ask === "off";
    const info = off ? STATES.aiOff() : disabled ? STATES.questionsOff() : STATES.noProvider();
    const settings = () => {
      s.toggleAsk();
      s.setAiTab(off || disabled ? "features" : "connection");
      s.setDialog("settings", "ai");
    };
    return <div className="flex h-full flex-col gap-3 overflow-y-auto p-4">
      <div className="flex items-center justify-between">
        <Text as="h2" variant="heading">Ask Hanko</Text>
        <IconButton icon="x" size={size} label="Close Ask Hanko" onClick={s.toggleAsk} />
      </div>
      <div><EmptyState {...card(info)} /></div>
      <div className="flex flex-wrap items-center gap-2">
        <Button onClick={settings}>{info.action}</Button>
        <Button variant="subtle" onClick={s.toggleAsk}>Not now</Button>
      </div>
    </div>;
  }
  const column = s.askMax && !narrow ? "mx-auto w-full max-w-[720px]" : "";
  return (
    <div className="flex size-full flex-col">
      <div className={`flex h-14 shrink-0 items-center ${narrow ? "gap-1 px-2 py-1.5" : "gap-2 px-5"}`}>
        {narrow && <IconButton icon="arrow-left" size={44} label="Back" onClick={s.toggleAsk} />}
        <Icon name="sparkles" size={20} tone="brand" />
        <h2 className="m-0 flex flex-1"><Text variant="heading">Ask Hanko</Text></h2>
        {narrow && <WorkSign />}
        {s.chat.length > 0 && <IconButton icon="trash" size={size} label="Clear the questions" onClick={s.clearChat} />}
        {!narrow && <IconButton icon="arrows-maximize" size={28} label={s.askMax ? "Show the message again" : "Maximise Ask Hanko"} pressed={s.askMax} onClick={s.toggleAskMax} />}
        <IconButton icon="x" size={size} label="Close Ask Hanko" onClick={s.toggleAsk} />
      </div>
      <div className={`shrink-0 ${narrow ? "px-4 pb-2" : "px-6 pb-3 pt-1"}`}>
        <div className={`flex items-center gap-2 ${column}`}>
          <span className="flex min-w-0 flex-1">
          {s.messageId !== null && s.senderGroup === null ? (
            <ScopeSwitch name="What to ask about" value={s.askScope} touch={narrow} onChange={s.setAskScope}
              options={[{ value: "conversation", label: count ? `This conversation · ${count}` : "This conversation", title: count ? `This conversation, ${messages(count)}` : undefined }, { value: "all", label: "All allowed mail" }]} />
          ) : <Tag>All allowed mail</Tag>}
          </span>
          <AskProvider />
        </div>
      </div>
      <div className={`relative flex min-h-0 flex-1 flex-col overflow-y-auto ${narrow ? "p-4 pt-2" : "px-6 pb-4 pt-1"}`}>
        <span role="status" className="sr-only">{progress(last)}</span>
        <div className={`flex flex-col gap-5 ${column}`}>
          {s.chat.length === 0 && <AskStart here={here} count={count} />}
          {s.chat.map((t, i) => (
            <Fragment key={t.id}>
              {i > 0 && <Divider />}
              <div ref={t === last ? latest : undefined} className="scroll-mt-1"><TurnView turn={t} /></div>
            </Fragment>
          ))}
        </div>
      </div>
      <div className={`flex shrink-0 flex-col gap-2.5 ${narrow ? "h-[156px] px-4 pb-4 pt-3" : "px-6 pb-5 pt-2"}`}>
        <div className={`flex flex-col gap-2.5 ${column}`}>
          <AskField placeholder={here ? "Ask about this conversation…" : "Ask about your mail…"} onAsk={(q) => void s.askHanko(q)} disabled={s.chat.some((t) => t.busy)} />
          <Text variant="small" tone="secondary">Check the linked messages for details.</Text>
        </div>
      </div>
    </div>
  );
}
