import { Card } from "../../patterns/Card";
import { SettingsPage } from "../../patterns/SettingsPage";
import { useApp } from "../../state";
import { Select } from "../../ui/Select";
import { SettingRow } from "../../ui/SettingRow";
import { Text } from "../../ui/Text";
import { ThemeCard } from "../../ui/ThemeCard";
import { Well } from "../../ui/Well";

// Settings · Appearance (plan D15, Figma 28:2605): theme, font, text size, list density, where mail
// opens, and a preview that follows them. Each change applies to the open window at once.

const THEMES = [
  { value: "system", name: "Match the system", description: "Follows the light or dark setting of this computer.", swatch: "light" as const, node: "28:2784" },
  { value: "light", name: "Light", description: "Dark text on a light window.", swatch: "light" as const, node: "28:2788" },
  { value: "dark", name: "Dark", description: "Light text on a dark window. Plain mail follows; formatted mail keeps its own colours.", swatch: "dark" as const, node: "28:2792" },
];
const SIZES = ["13", "14", "15", "16", "17", "18", "20"].map((v) => ({ value: v, label: v === "15" ? "15 · Default" : v }));

export function Appearance({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  const set = (key: string) => (v: string) => void s.setSetting(key, v);
  const theme = s.settings.theme ?? "system";
  const size = Number(s.settings.text_size ?? "15");
  return (
    <SettingsPage title="Appearance" subtitle="Colours, text and spacing for the whole window, including the mail you read.">
      <div className="flex flex-col gap-6">
        <Text variant="heading" as="h2">Theme</Text>
        <div data-node={n("28:2783")} role="radiogroup" aria-label="Theme" className="flex items-start gap-4">
          {THEMES.map((t) => (
            <div key={t.value} className="min-w-0 flex-1">
              <ThemeCard name={t.name} description={t.description} swatch={t.swatch} selected={theme === t.value} onClick={() => set("theme")(t.value)} node={n(t.node)} />
            </div>
          ))}
        </div>
      </div>
      <Card caption="Text and layout" node={n("28:2796")}>
        <SettingRow title="Font" description="Used for the window and for mail that does not set its own." node={n("28:2806")}>
          <div className="w-50"><Select label="Font" hideLabel value={s.settings.font === "system" ? "system" : "inter"} options={[{ value: "inter", label: "Inter" }, { value: "system", label: s.systemFont.family ? `System (${s.systemFont.family})` : "System" }]} onChange={set("font")} /></div>
        </SettingRow>
        <SettingRow title="Text size" description="Every size in the window scales with this one." node={n("28:2818")}>
          <div className="w-50"><Select label="Text size" hideLabel value={String(size)} options={SIZES} onChange={set("text_size")} /></div>
        </SettingRow>
        <SettingRow title="Message list density" description="Roomy shows more of each message. Compact fits more on the screen." node={n("46:4876")}>
          <div className="w-50"><Select label="Message list density" hideLabel value={s.settings.list_density ?? "cozy"} options={[{ value: "roomy", label: "Roomy" }, { value: "cozy", label: "Cozy" }, { value: "compact", label: "Compact" }]} onChange={set("list_density")} /></div>
        </SettingRow>
        <SettingRow title="Reading pane" description="Open mail to the right of the list, below it, or in the full window." node={n("49:4351")}>
          <div className="w-50"><Select label="Reading pane" hideLabel value={s.settings.reading_pane ?? "right"} options={[{ value: "right", label: "On the right" }, { value: "below", label: "Below the list" }, { value: "full", label: "Full window" }]} onChange={set("reading_pane")} /></div>
        </SettingRow>
      </Card>
      <Well tone="subtle" node={n("28:2822")}>
        <Text variant="caption" tone="muted">PREVIEW</Text>
        <Text variant="subject" as="h3">Launch checklist — final review</Text>
        <Text variant="body">The updated checklist is ready. Could you review the three open items and send your sign-off by Friday at 15:00?</Text>
      </Well>
    </SettingsPage>
  );
}
