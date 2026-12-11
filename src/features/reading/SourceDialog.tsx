import { useEffect, useState } from "react";
import { senderChecks } from "../../lib/privacy";
import { useApp } from "../../state";
import { OverlayHeader } from "../../patterns/OverlayHeader";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { CodeText } from "../../ui/CodeText";
import { Surface } from "../../ui/Surface";
import { Dialog } from "../../ui/Dialog";
import { Tabs } from "../../ui/Tabs";
import { Tag } from "../../ui/Tag";
import { Text } from "../../ui/Text";

// The message as it arrived (plan D28, Figma 41:4093): its headers or the whole text, the
// receiving server's sender checks (E10) and the size. For checking where a message came from.

const N = { header: "41:4094", headers: "41:4097", full: "41:4099", copy: "41:4102", checks: "41:4110", spf: "41:4111", dkim: "41:4113", dmarc: "41:4115", size: "41:4118", text: "41:4119", close: "41:4108" };
type Part = "headers" | "full";
const VERDICT: Record<string, [string, "success" | "danger" | "neutral"]> = { pass: ["passed", "success"], fail: ["failed", "danger"], softfail: ["failed softly", "danger"], none: ["not signed", "neutral"] };

const sizeText = (bytes: number) => (bytes < 1024 ? `${bytes} B` : bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`);

export function SourceDialog({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const id = s.sourceOf;
  const n = nodes ? N : undefined;
  const [source, setSource] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [part, setPart] = useState<Part>("headers");
  const m = [...s.items, ...s.pinned].find((x) => x.id === id) ?? (s.detail?.id === id ? s.detail : undefined);
  const server = s.accounts.find((a) => a.id === m?.accountId)?.authServer;
  const results = senderChecks(m?.auth, server);

  useEffect(() => {
    if (id === null) return;
    let live = true;
    setSource(null);
    setError("");
    s.messageSource(id).then((t) => live && setSource(t), (e: unknown) => live && setError(String(e)));
    return () => void (live = false);
  }, [id, s.messageSource]);

  // The headers end at the first empty line.
  const end = source?.search(/\r?\n\r?\n/) ?? -1;
  const shown = source === null ? "" : part === "headers" && end > 0 ? source.slice(0, end) : source;
  const copy = () => void navigator.clipboard.writeText(shown).then(() => s.showToast("Copied"), () => s.showToast("Could not copy. Select the text and copy it."));
  const close = () => s.showSource(null);
  const narrow = s.narrow;
  const tabs = <Tabs look={s.narrow ? "tall" : "pill"} label="Show" value={part} onChange={setPart} tabs={[{ value: "headers", label: "Headers", node: n?.headers }, { value: "full", label: "Full source", node: n?.full }]} />;
  const checks = results ? (
    (["spf", "dkim", "dmarc"] as const).map((k) => {
      const [word, tone] = VERDICT[results[k] ?? "none"] ?? [results[k] ?? "", "neutral"];
      return <Tag key={k} tone={tone} node={n?.[k]}>{`${k.toUpperCase()} ${word}`}</Tag>;
    })
  ) : (
    <Tag tone="neutral">Your server did not check the sender</Tag>
  );
  const size = source !== null && <Text variant="small" tone="muted" node={n?.size}>{`Fetched from the server · ${sizeText(new Blob([source]).size)}`}</Text>;
  const body = (
    <div data-node={n?.text} className="flex min-h-0 flex-1 flex-col">
      {error ? <div className="p-4"><Text tone="danger">{error}</Text></div> : source === null ? <div className="p-4"><Text tone="muted">Fetching the message from the server…</Text></div> : <CodeText words={narrow} scroll="Source text">{shown}</CodeText>}
    </div>
  );
  // A narrow window gives the source the whole window, with back in place of close (R09, 43:4613).
  if (narrow)
    return (
      <Dialog open={id !== null} onClose={close} label="Message source" full>
        <div className="flex h-full flex-col">
          <div data-node={nodes ? "43:4639" : undefined} className="flex h-14 shrink-0 items-center gap-1 py-1.5 pl-2 pr-4">
            <IconButton icon="arrow-left" size={44} label="Back" onClick={close} />
            <h2 className="m-0 flex flex-1"><Text variant="heading">Message source</Text></h2>
            <Button size={44} width={64} onClick={copy}>Copy</Button>
          </div>
          <div className="h-[61px] shrink-0">
            <Surface tone="surface" line="bottom" direction="row" node={nodes ? "43:4614" : undefined}>
              <div className="flex items-center px-4 py-3">{tabs}</div>
            </Surface>
          </div>
          <div className="h-[77px] shrink-0">
            <Surface tone="surface" line="bottom" direction="column">
              <div className="flex flex-col gap-2 px-4 py-3">
                <div className="flex flex-wrap gap-2">{checks}</div>
                {size}
              </div>
            </Surface>
          </div>
          {body}
        </div>
      </Dialog>
    );
  return (
    <Dialog open={id !== null} onClose={close} label="Message source" width={860}>
      <div className="flex h-[638px] max-h-[calc(100vh-2px)] flex-col">
        <OverlayHeader
          title="Message source"
          node={n?.header}
          closeNode={n?.close}
          onClose={close}
          tabs={tabs}
          actions={<Button size={40} onClick={copy} node={n?.copy}>Copy</Button>}
        />
        <div className="h-[51px] shrink-0">
        <Surface tone="surface" line="bottom" direction="row" node={n?.checks}>
        <div className="flex size-full items-center gap-2 px-4">
          {checks}
          <span className="flex-1" />
          {size}
        </div>
        </Surface>
        </div>
        {body}
      </div>
    </Dialog>
  );
}
