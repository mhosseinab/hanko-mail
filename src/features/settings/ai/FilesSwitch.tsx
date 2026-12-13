import { useEffect, useRef } from "react";
import { useApp } from "../../../state";
import { Icon } from "../../../ui/Icon";
import { Switch } from "../../../ui/Switch";
import { Text } from "../../../ui/Text";
import { Well } from "../../../ui/Well";

/** What may be sent: the text of attached files. Switching it on asks first (ReadFilesDialog). */
export function FilesSwitch() {
  const s = useApp();
  const here = useRef(true);
  useEffect(() => ((here.current = true), () => void (here.current = false)), []);
  const on = s.settings.ai_files === "on";
  const ask = async () => {
    await s.loadMeaning(); // the question names the server that searches by meaning
    if (!here.current) return;
    s.askReadFiles();
    s.askMeaningFiles();
  };
  return (
    <Well tone="ai">
      <div className="flex min-h-[104px] items-center gap-4 px-6 py-4">
        <Icon name="paperclip" size={20} tone="ai" />
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <Text variant="strong">Let the AI read attached files</Text>
          <Text tone="secondary">{on ? `Only the parts of a file that fit your question are sent to ${s.aiStatus?.host || "the AI you connect"}, with personal details masked. A document you ask for can go whole.` : "Attached files are found here on this computer. Their text is never sent."}</Text>
        </span>
        <Switch label="Let the AI read attached files" checked={on} onChange={(v) => void (v ? ask() : s.stopReadFiles())} />
        <span className="w-[18px] shrink-0" />
      </div>
    </Well>
  );
}
