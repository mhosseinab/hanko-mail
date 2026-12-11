import { useState } from "react";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { IconButton } from "./IconButton";

/** An instruction for the AI (Figma "AI prompt" 5:186): AI tint, wand, the text, and the action ("Polish"). */
interface AiPromptProps {
  placeholder: string;
  /** The action's label, the preset that runs when nothing is typed. */
  preset: string;
  /** The instruction already given, shown again after it ran (10:1255). */
  value?: string;
  onSubmit: (instruction: string) => void;
  disabled?: boolean;
  /** 8 as the component (5:186); the composer's instance is 10 (10:826). */
  radius?: 8 | 10;
  /** The chevron after the action: other presets (10:826). */
  onPresets?: () => void;
  node?: string;
}

export function AiPrompt({ placeholder, preset, value = "", onSubmit, disabled, radius = 8, onPresets, node }: AiPromptProps) {
  const [text, setText] = useState(value);
  const submit = () => onSubmit(text.trim() || preset);
  return (
    <div data-node={node} className={`flex h-12 w-full items-center gap-2.5 ${radius === 10 ? "rounded-[10px]" : "rounded-3"} bg-ai px-3`}>
      <Icon name="wand" size={20} tone="ai" />
      <input
        aria-label={placeholder}
        value={text}
        placeholder={placeholder}
        disabled={disabled}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && submit()}
        className="min-w-0 flex-1 bg-transparent text-ui text-primary outline-none placeholder:text-secondary"
      />
      <Button variant="subtle" size={32} disabled={disabled} onClick={submit}>
        {preset}
      </Button>
      {onPresets && <IconButton icon="chevron-down" label="Other changes" disabled={disabled} onClick={onPresets} />}
    </div>
  );
}
