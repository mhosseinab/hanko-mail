import { createElement, useEffect, useRef } from "react";
import { SpecimenPage } from "../design/SpecimenPage";
import { LabelPicker } from "../features/actions/LabelPicker";
import { MovePicker } from "../features/actions/MovePicker";
import { SnoozeMenu } from "../features/actions/SnoozeMenu";
import { useApp } from "../state";
import { Toast } from "../ui/Toast";
import type { MessageSummary } from "../types";
import { SAMPLE_NOW } from "../backend/sample/clock";

// The design's frames of one overlay on its own (D23 snooze, D24 move, D29 labels, D25 notices).

const noop = () => {};

function useLoaded() {
  useEffect(() => void useApp.getState().init(), []);
}

export function SnoozeScreen() {
  const anchor = useRef<HTMLSpanElement>(null);
  return <SnoozeMenu anchor={anchor} open inline nodes onClose={noop} onSnooze={noop} now={new Date(SAMPLE_NOW)} />;
}

/** A message of the Personal inbox carrying `labels` (the frames show these ticked). */
function useSample(labels: string[]): MessageSummary | null {
  useLoaded();
  const folders = useApp((s) => s.folders);
  const inbox = folders.find((f) => f.accountId === 1 && f.role === "inbox");
  if (!inbox) return null;
  return { id: 0, accountId: 1, folderId: inbox.id, categories: labels } as unknown as MessageSummary;
}

export function MoveScreen() {
  const anchor = useRef<HTMLSpanElement>(null);
  const m = useSample(["Work"]);
  const receipts = useApp((s) => s.folders.find((f) => f.name === "Receipts")?.id);
  return m && <MovePicker anchor={anchor} open inline nodes onClose={noop} messages={[m]} highlight={receipts} />;
}

export function LabelsScreen() {
  const anchor = useRef<HTMLSpanElement>(null);
  const m = useSample(["Work", "Projects"]);
  return m && <LabelPicker anchor={anchor} open inline nodes onClose={noop} messages={[m]} suggestion="Launch" />;
}

export function NoticesScreen() {
  return createElement(SpecimenPage, {
    title: "Short notices",
    text: "Shown at the bottom of the window for a few seconds. One action at most.",
    sections: [
      ["Undo send", <Toast text="Sending in 10 seconds." action="Undo" node="31:3258" />],
      ["After a move or delete", <Toast text="4 conversations archived." action="Undo" node="31:3263" />],
      ["A message could not be sent", <Toast text="Couldn’t send “Re: Launch checklist”. It is kept in Outbox." action="Open Outbox" node="31:3268" />],
      ["Update installed", <Toast text="HankoMail 0.3.0 is ready." action="Restart" node="31:3273" />],
    ],
  });
}

/** R10: the label picker as a sheet over the narrow conversation (Work and Projects ticked). */
export function NarrowLabels() {
  const anchor = useRef<HTMLSpanElement>(null);
  const m = useSample(["Work", "Projects"]);
  const narrow = useApp((s) => s.narrow);
  return m && narrow ? <LabelPicker anchor={anchor} open sheetNodes onClose={noop} messages={[m]} suggestion="Launch" /> : null;
}
