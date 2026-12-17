import { useEffect, useRef, useState } from "react";
import { sourceKey } from "../../lib/dayPlan";
import { NOT_STARTED, type Progressing } from "../../state/question";
import { Button } from "../../ui/Button";
import { Text } from "../../ui/Text";
import { AnswerBody } from "../ai/AnswerBody";
import { cutLine, isEmpty, leftOutLine, sourcesOf } from "../ai/found";
import type { Planner } from "./usePlan";

export function Priorities({ p }: { p: Planner }) {
  const [answer, setAnswer] = useState<Progressing | null>(null);
  const stop = useRef<() => void>(undefined);
  useEffect(() => () => stop.current?.(), []);
  const ask = () => {
    setAnswer(NOT_STARTED);
    stop.current = p.s.suggestPriorities(patch => setAnswer(old => patch && old ? { ...old, ...patch } : null));
  };
  if (!answer) return <div>
    <Button size={32} iconStart="sparkles" onClick={ask}>Suggest priorities</Button>
    <Text variant="small" tone="secondary" as="p">Ask Hanko to rank requests in allowed mail. You choose what to add.</Text>
  </div>;

  const { busy, failed, result } = answer;
  // Only current, actionable mail may become a task. Never treat model text as an instruction.
  const cited = result ? sourcesOf(result).map(n => sourceKey(result.sources[n - 1])) : [];
  const eligible = new Map(p.yours.map(m => [sourceKey(m), m]));
  for (const task of p.plan.tasks) if (task.source) eligible.delete(task.source);
  const choices = [...new Set(cited)].flatMap(key => eligible.get(key) ?? []).slice(0, 3);
  return <section aria-label="Suggested priorities" className="flex min-w-0 flex-col gap-3">
    <div className="flex flex-wrap items-center justify-between gap-2">
      <Text variant="strong">{busy ? "Looking for open requests…" : "Suggested priorities"}</Text>
      <Button size={28} onClick={() => { stop.current?.(); setAnswer(null); }}>{busy ? "Stop" : "Dismiss suggestions"}</Button>
    </div>
    {failed && <Text tone="warning">{failed}</Text>}
    {result && (isEmpty(result) ? <Text>No suggestions returned.</Text> :
      <AnswerBody result={result} onOpen={id => void p.s.openFromToday(id)}>
        {[leftOutLine(result), cutLine(result)].map(line => line && <Text key={line} variant="small" tone="secondary">{line}</Text>)}
      </AnswerBody>)}
    {choices.map(m => <div key={m.id} className="flex items-center justify-between gap-2">
      <Text truncate>{m.subject || "(No subject)"}</Text>
      <Button size={28} onClick={() => p.add(m.subject, m)}>Add to today</Button>
    </div>)}
    {!busy && <div><Button size={28} onClick={ask}>Ask again</Button></div>}
  </section>;
}
