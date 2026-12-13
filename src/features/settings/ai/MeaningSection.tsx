import { useRef, useState } from "react";
import { Card } from "../../../patterns/Card";
import { Notice } from "../../../patterns/Notice";
import { useApp } from "../../../state";
import type { MeaningStatus } from "../../../types";
import { Switch } from "../../../ui/Switch";
import { Tag, type TagTone } from "../../../ui/Tag";
import { Text } from "../../../ui/Text";
import { MeaningChoose } from "./MeaningChoose";
import { MeaningDialogs, type Asking } from "./MeaningDialogs";
import { MeaningState } from "./MeaningState";

// Search by meaning: what it is for, whether it works, and one thing to do about it. Choosing a way
// comes first, then the question of MeaningDialogs; nothing is downloaded or sent before that.

const TAGS: Record<MeaningStatus["state"], [string, TagTone]> = {
  off: ["Off", "neutral"], downloading: ["Downloading", "neutral"], indexing: ["Getting ready", "neutral"],
  paused: ["Paused", "warning"], ready: ["Ready", "success"], failed: ["Not working", "danger"],
};
/** While a model is changed, the one in use still works. */
const tagOf = (m: MeaningStatus) => TAGS[m.next && (m.state === "downloading" || m.state === "indexing") ? "ready" : m.state];

export function MeaningSection() {
  const s = useApp();
  const [choosing, setChoosing] = useState<"model" | "server" | null>(null);
  const [asking, setAsking] = useState<Asking>(null);
  const body = useRef<HTMLDivElement>(null);
  const m = s.meaning;
  if (!m) return null;
  const blocked = s.settings.ai_consent !== "yes" ? "AI is off" : s.settings.ai_ask === "off" ? "“Questions about your mail” is off" : null;
  const on = !blocked && m.state !== "off";
  const choose = blocked ? null : choosing;
  const [tag, tone] = blocked ? TAGS.off : tagOf(m);
  const close = () => {
    setChoosing(null);
    body.current?.querySelector<HTMLElement>('[role="switch"]')?.focus();
  };
  const flip = (v: boolean) => {
    if (!v) return setChoosing(null), void s.meaningOff();
    // What is here, or was agreed to, is used again; anything else is chosen first.
    if (m.modelHere || m.model === "server") void s.meaningOn();
    else setChoosing("model");
  };
  return (
    <Card form name="Search by meaning">
      <div ref={body} className="flex flex-col gap-2">
        <div className="flex min-h-7 items-center gap-3">
          <Text variant="heading" as="h2">Search by meaning</Text>
          {!(choose && m.state === "off") && <Tag tone={tone}>{tag}</Tag>}
          <span className="flex-1" />
          <Switch label="Search by meaning" checked={on} disabled={!!blocked} onChange={flip} />
        </div>
        <Text tone="secondary" as="p">Ask Hanko also finds mail that says the same thing in other words: ask about a “flat” and it finds the mail about the “apartment”. Counts, totals and the search box keep to the exact words.</Text>
      </div>
      {blocked ? (
        <Notice large icon="info-circle" title={blocked} text={`Ask Hanko is the only place that uses this. Turn on ${s.settings.ai_consent !== "yes" ? "“Use AI” at the top of this page" : "“Questions about your mail”"} first. Until then nothing is downloaded, prepared or sent.`} />
      ) : choose ? <MeaningChoose status={m} server={choose === "server"} onClose={close} /> : <MeaningState status={m} onChoose={setChoosing} onAsk={setAsking} />}
      <MeaningDialogs status={m} asking={asking} onAsked={() => setAsking(null)} onAgreed={close} />
    </Card>
  );
}
