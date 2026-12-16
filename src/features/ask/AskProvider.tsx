import { activeProvider, providers } from "../../lib/aiProviders";
import { useApp } from "../../state";
import { Select } from "../../ui/Select";

/** Which saved AI provider answers, when there is more than one to choose from. */
export function AskProvider() {
  const s = useApp();
  const list = providers(s.settings);
  if (list.length < 2) return null;
  return (
    <div className="w-44 shrink-0">
      <Select label="AI provider" hideLabel disabled={s.chat.some((t) => t.busy)} value={activeProvider(s.settings)} options={list.map((p) => ({ value: p.id, label: p.name }))} onChange={(id) => void s.switchAiProvider(id)} />
    </div>
  );
}
