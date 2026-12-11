import { Fragment, useEffect, useRef } from "react";
import { longTime } from "../../lib/dates";
import { EmptyState } from "../../patterns/EmptyState";
import { card, STATES } from "../states/states";
import { useApp } from "../../state";
import { AskField } from "../../ui/AskField";
import { Bubble } from "../../ui/Bubble";
import { Button } from "../../ui/Button";
import { CitedText } from "../../ui/CitedText";
import { Icon } from "../../ui/Icon";
import { IconButton } from "../../ui/IconButton";
import { SourceCard } from "../../ui/SourceCard";
import { Tag } from "../../ui/Tag";
import { Text } from "../../ui/Text";
import { cited, shape } from "../ai/answer";

// Ask Hanko: questions about the open conversation, or about all allowed
// mail when none is open; answers with clickable citations and their messages; "Draft my reply".

const firstName = (name: string) => name.split(/\s+/)[0] ?? name;

export function AskPanel() {
  const s = useApp();
  const narrow = s.narrow;
  const end = useRef<HTMLDivElement>(null);
  const m = s.detail;
  const count = m ? Math.max(1, s.thread.length) : 0;
  const scope = m ? `This conversation · ${count === 1 ? "1 message" : `${count} messages`}` : "All allowed mail";
  const consent = s.settings.ai_consent === "yes";
  useEffect(() => {
    end.current?.scrollIntoView?.({ block: "end" });
  }, [s.chat.length, s.chat.at(-1)?.busy]);
  const now = new Date();
  const last = s.chat.length - 1;
  return (
    <div className="flex size-full flex-col">
      {narrow ? (
        <div className="flex h-14 shrink-0 items-center gap-2 px-2 py-1.5">
          <IconButton icon="arrow-left" size={44} label="Back" onClick={s.toggleAsk} />
          <Icon name="sparkles" size={20} tone="brand" />
          <h2 className="m-0 flex flex-1"><Text variant="heading">Ask Hanko</Text></h2>
          <IconButton icon="x" size={44} label="Close Ask Hanko" onClick={s.toggleAsk} />
        </div>
      ) : (
        <div className="flex h-14 shrink-0 items-center gap-2 px-5">
          <Icon name="sparkles" size={20} tone="brand" />
          <h2 className="m-0 flex flex-1"><Text variant="heading">Ask Hanko</Text></h2>
          <IconButton icon="arrows-maximize" size={28} label={s.askMax ? "Show the message again" : "Maximise Ask Hanko"} pressed={s.askMax} onClick={s.toggleAskMax} />
          <IconButton icon="x" size={28} label="Close Ask Hanko" onClick={s.toggleAsk} />
        </div>
      )}
      <div className={`flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto ${narrow ? "p-4" : "px-6 pb-4 pt-2"}`}>
        <div className="flex"><Tag>{scope}</Tag></div>
        {!consent && <EmptyState {...card(STATES.aiOff(), () => s.setDialog("settings", "ai"))} />}
        {s.chat.map((t, i) => {
          const numbers = t.result ? cited(t.result.text).filter((k) => t.result!.sources[k - 1]) : [];
          const open = (k: number) => {
            const src = t.result?.sources[k - 1];
            if (src) void s.selectMessage(src.id);
          };
          const shaped = t.result ? shape(t.result.text) : null;
          return (
            <Fragment key={i}>
              <Bubble>{t.question}</Bubble>
              {t.busy && (
                <EmptyState {...card(STATES.working("Reading your mail…"), s.stopHanko)} />
              )}
              {t.failed && <EmptyState {...card(STATES.aiUnavailable(`No answer this time: ${t.failed}`), () => (s.stopHanko(), void s.askHanko(t.question)))} />}
              {t.result && (t.result.held || numbers.length === 0) && <EmptyState {...card(STATES.noAnswer(t.result.held ?? undefined), () => s.setQuery(t.question))} />}
              {t.result && !t.result.held && numbers.length > 0 && shaped && (
                <>
                  <div className="flex flex-col gap-3">
                    {shaped.heading && <Text variant="heading" as="h3">{shaped.heading}</Text>}
                    {shaped.paragraphs.map((p, j) => <CitedText key={j} parts={p} variant="body" onCite={open} />)}
                  </div>
                  {numbers.map((k) => {
                    const src = t.result!.sources[k - 1];
                    return <SourceCard key={k} index={k} title={src.subject || "(no subject)"} metadata={`${firstName(src.fromName || src.fromAddress)} · ${longTime(new Date(src.date * 1000), now)}`} onOpen={() => open(k)} />;
                  })}
                  <div className="flex h-7 items-center">
                    <IconButton icon="copy" size={28} label="Copy the answer" onClick={() => void navigator.clipboard.writeText(t.result!.text).then(() => s.showToast("Copied"))} />
                  </div>
                  {m && i === last && (
                    <div className="flex">
                      <Button wide size={narrow ? 44 : 36} iconStart="pencil" onClick={() => s.openReply(false)}>Draft my reply</Button>
                    </div>
                  )}
                </>
              )}
            </Fragment>
          );
        })}
        <div ref={end} />
      </div>
      <div className={`flex shrink-0 flex-col gap-2.5 ${narrow ? "h-[156px] px-4 pb-4 pt-3" : "px-6 pb-5"}`}>
        <AskField placeholder={m ? "Ask about this conversation…" : "Ask about your mail…"} onAsk={(q) => void s.askHanko(q)} disabled={!consent || s.chat.some((t) => t.busy)} />
        <Text variant="small" tone="secondary">Check the linked messages for details.</Text>
      </div>
    </div>
  );
}
