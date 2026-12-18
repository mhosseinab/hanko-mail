import { aiOn } from "../../lib/ai";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { Spinner } from "../../ui/Spinner";

// Keep the header useful after the panel closes, without exposing the question or its mail.
export function AskButton({ compact, activityOnly, onClick }: { compact?: boolean; activityOnly?: boolean; onClick: () => void }) {
  const running = useApp(s => !s.askOpen && s.chat.some(t => t.busy));
  const reading = useApp(s => s.chat.find(t => t.busy)?.steps.find(step => step.tool === "collect" && !step.done && step.total > 0));
  const paused = useApp(s => !s.askOpen && s.chat.some(t => t.checkpoint) && aiOn(s.settings, "ask"));
  if (activityOnly && !running && !paused) return null;
  const count = reading && `${reading.read} of ${reading.total}`;
  const label = running ? `Ask Hanko, ${count ? `reading ${count} messages` : "working"}` : paused ? "Ask Hanko, question paused" : "Ask Hanko";
  if (compact || activityOnly) return <IconButton icon={paused && !running ? "clock" : "sparkles"} marked={running || paused} label={label} size={activityOnly ? 44 : 32} onClick={onClick} />;
  if (running) return <Button variant="ai" width={124} label={label} onClick={onClick}><Spinner />{count ?? "Ask Hanko"}</Button>;
  if (paused) return <Button variant="ai" width={124} label={label} iconStart="clock" onClick={onClick}>Ask Hanko</Button>;
  return <Button variant="subtle" iconStart="sparkles" onClick={onClick} width={124}>Ask Hanko</Button>;
}
