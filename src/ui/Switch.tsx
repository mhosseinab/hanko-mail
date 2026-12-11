import { FOCUS } from "./Button";

/** On or off (Figma "Switch", 5:206): 36×20, a 16 px thumb, brand when on. Space or enter toggles. */
interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** The accessible name. */
  label: string;
  disabled?: boolean;
  node?: string;
}

export function Switch({ checked, onChange, label, disabled, node }: SwitchProps) {
  const cls = ["inline-flex h-5 w-9 shrink-0 items-center rounded-pill p-0.5", checked ? "justify-end bg-brand" : "justify-start bg-border", FOCUS, disabled ? "cursor-not-allowed opacity-50" : "cursor-pointer"];
  return (
    <button data-node={node} type="button" role="switch" aria-checked={checked} aria-label={label} disabled={disabled} onClick={() => onChange(!checked)} className={cls.join(" ")}>
      <span className="size-4 rounded-pill bg-surface" />
    </button>
  );
}
