import { Icon } from "./Icon";
import { Spinner } from "./Spinner";

// One step of a longer task ("Ask/Step"): done, under way, or still to come.
type Step = "done" | "now" | "next";
const said: Record<Step, string> = { done: "Done", now: "Now", next: "Next" };

export function StepLine({ state, text }: { state: Step; text: string }) {
  return (
    <li className={`flex items-center gap-2 text-ui ${state === "next" ? "text-muted" : "text-primary"}`}>
      <span className="flex size-4 shrink-0 items-center justify-center" aria-hidden="true">
        {state === "done" && <Icon name="check" size={16} tone="success" />}
        {state === "now" && <Spinner />}
        {state === "next" && <span className="size-1.5 rounded-pill bg-border" />}
      </span>
      <span><span className="sr-only">{said[state]}: </span>{text}</span>
    </li>
  );
}
