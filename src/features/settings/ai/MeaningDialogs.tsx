import { useEffect } from "react";
import { FactsDialog } from "../../../patterns/FactsDialog";
import { useApp } from "../../../state";
import type { MeaningStatus } from "../../../types";
import { buildAgain, chooseQuestion, hereHost, removeAll } from "./meaningWords";

export type Asking = "again" | "remove" | null;

/** What is asked before a model is downloaded, mail is sent, or what was prepared is deleted. */
export function MeaningDialogs({ status: m, asking, onAsked, onAgreed }: { status: MeaningStatus; asking: Asking; onAsked: () => void; /** The model that was asked about is used. */ onAgreed: () => void }) {
  const s = useApp();
  const asked = s.meaningAsked;
  useEffect(() => s.declineMeaning, []);
  const paid = asking === "again" && m.model === "server" && !hereHost(m.server ?? "");
  useEffect(() => {
    if (paid) void s.loadMeaningEstimate();
  }, [paid]);
  if (asked) {
    const agree = async () => {
      const before = useApp.getState().meaning;
      await s.agreeMeaning();
      if (useApp.getState().meaning !== before) onAgreed(); // refused: the form stays as it was typed
    };
    return <FactsDialog open {...chooseQuestion(asked, m, s.meaningModels, s.settings.ai_files === "on")} waiting={asked.choice.kind === "server" && !asked.estimate} narrow={s.narrow} onConfirm={() => void agree()} onClose={s.declineMeaning} />;
  }
  if (!asking) return null;
  const again = asking === "again";
  const yes = () => (onAsked(), void (again ? s.meaningReset() : s.meaningRemove()));
  return <FactsDialog open {...(again ? buildAgain(m, paid ? s.meaningEstimate : null) : removeAll(m))} danger={!again} narrow={s.narrow} onConfirm={yes} onClose={onAsked} />;
}
