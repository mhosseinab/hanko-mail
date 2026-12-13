import { useState } from "react";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { IconButton } from "./IconButton";

/** An instruction for the AI ("AI prompt"): AI tint, wand, the text, and the action ("Polish"). */
interface AiPromptProps {
  placeholder: string;
  /** The action's label, the preset that runs when nothing is typed. */
  preset: string;
  /** The instruction already given, shown again after it ran. */
  value?: string;
  onSubmit: (instruction: string) => void;
  disabled?: boolean;
  /** 8 as the component; the composer's instance is 10. */
  radius?: 8 | 10;
  /** The chevron after the action: other presets. */
  onPresets?: () => void;
  autoFocus?: boolean;
}

export function AiPrompt({ placeholder, preset, value = "", onSubmit, disabled, radius = 8, onPresets, autoFocus }: AiPromptProps) {
  const [text, setText] = useState(value);
  const submit = () => onSubmit(text.trim() || preset);
  return (
    <div className={`flex h-12 w-full items-center gap-2.5 ${radius === 10 ? "rounded-[10px]" : "rounded-3"} bg-ai px-3`}>
      <Icon name="wand" size={20} tone="ai" />
      <input
        aria-label={placeholder}
        value={text}
        autoFocus={autoFocus}
        placeholder={placeholder}
        disabled={disabled}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== "Enter") return;
          // The review window opens with its Close button focused: the same key press would click it.
          e.preventDefault();
          submit();
        }}
        className="min-w-0 flex-1 bg-transparent text-ui text-primary outline-none placeholder:text-secondary"
      />
      <Button variant="subtle" size={32} disabled={disabled} onClick={submit}>
        {preset}
      </Button>
      {onPresets && <IconButton icon="chevron-down" label="Other changes" disabled={disabled} onClick={onPresets} />}
    </div>
  );
}
