import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { NavItem } from "../../ui/NavItem";
import { Text } from "../../ui/Text";
import { PAGES, pageOf } from "./pages";

// The settings navigation (Figma 13:1349): Back to mail, the title, the nine pages, the footer.
export function SettingsNav({ nodes = false }: { nodes?: boolean }) {
  const s = useApp();
  const current = pageOf(s.settingsPage);
  return (
    <nav aria-label="Settings" className="flex size-full flex-col px-4 pb-4 pt-4">
      <div className="flex">
        <Button variant="subtle" size={40} iconStart="arrow-left" onClick={() => s.setDialog(null)} node={nodes ? "13:1350" : undefined}>Back to mail</Button>
      </div>
      <div className="mt-5 h-7">
        <Text variant="subject" as="h1" node={nodes ? "13:1361" : undefined}>Settings</Text>
      </div>
      <div className="mt-5 flex flex-col gap-1">
        {PAGES.map((p) => (
          <NavItem key={p.page} icon={p.icon} label={p.label} selected={current === p.page} onClick={() => s.setDialog("settings", p.page)} node={nodes && p.node ? p.node : undefined} />
        ))}
      </div>
      <span className="flex-1" />
      <Text variant="small" tone="muted" node={nodes ? "13:1452" : undefined}>HankoMail · Your mail, your rules</Text>
    </nav>
  );
}
