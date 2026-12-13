import { useState } from "react";
import { Notice } from "../../../patterns/Notice";
import { useApp } from "../../../state";
import type { MeaningModel, MeaningStatus } from "../../../types";
import { Button } from "../../../ui/Button";
import { ChoiceCards } from "../../../ui/ChoiceCards";
import { Text } from "../../../ui/Text";
import { MeaningServerForm, serverError, type ServerDraft } from "./MeaningServerForm";
import { megabytes, modelName } from "./meaningWords";

type Way = MeaningModel["id"] | "server";
const ABOUT: Record<MeaningModel["id"], string> = {
  basic: "The quickest, also on an older computer. For mail that is in English.",
  standard: "A good balance for most people and most computers.",
  advanced: "The most careful search. It needs hours of work on a large mailbox, and 1.2 GB of memory.",
};

/** How search by meaning works: one of three models on this computer, or a server. Proposes only. */
export function MeaningChoose({ status: m, server, onClose }: { status: MeaningStatus; /** Straight to the form of the server. */ server: boolean; onClose: () => void }) {
  const s = useApp();
  const saved = s.meaningServer;
  const [way, setWay] = useState<Way>(server ? "server" : ((m.model as Way | null) ?? s.meaningModels.find((x) => x.recommended)?.id ?? "standard"));
  const [draft, setDraft] = useState<ServerDraft>({ address: saved?.address ?? "", model: saved?.model ?? "", key: "" });
  const options = [
    ...s.meaningModels.map((x) => ({ value: x.id as Way, title: modelName(x.id), badge: x.recommended ? "Recommended" : undefined, meta: `${megabytes(x.bytes)} · ${x.languages === "english" ? "English only" : "many languages"}`, text: ABOUT[x.id] })),
    { value: "server" as Way, title: "A server you choose", meta: "Nothing to download", text: "For an account with an AI service, or a server of your own. The text of your mail goes to that server." },
  ];
  const go = () => {
    if (way === "server") return void s.askMeaning({ kind: "server", address: draft.address, model: draft.model, key: draft.key || null });
    const same = way === m.model && m.modelHere && m.state !== "failed" && m.state !== "off";
    if (same) onClose();
    else void s.askMeaning({ kind: "local", id: way });
  };
  return (
    <div className="flex flex-col gap-4">
      <Text variant="strong" as="h3">Choose how it works</Text>
      <ChoiceCards name="How search by meaning works" value={way} options={options} stacked={s.narrow} onChange={setWay} />
      {way === "server" ? <MeaningServerForm value={draft} onChange={setDraft} />
        : m.slowProcessor ? <Notice large tone="warning" icon="alert-triangle" title="This computer is slow at this work" text="On a large mailbox Standard can take a day or more, and Most advanced much longer. If your mail is in English, Basic is much quicker." />
        : <Text variant="small" tone="secondary" as="p">Nothing is downloaded or sent until you agree in the next step.</Text>}
      <div className={s.narrow ? "flex flex-col gap-2" : "flex gap-2"}>
        <Button variant="primary" size={s.narrow ? 44 : 36} wide={s.narrow} disabled={way === "server" && (!!serverError(draft.address) || !draft.model.trim())} onClick={go}>Continue</Button>
        <Button size={s.narrow ? 44 : 36} wide={s.narrow} onClick={onClose}>Cancel</Button>
      </div>
    </div>
  );
}
