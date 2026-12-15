import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { NavItem } from "../../ui/NavItem";
import { Text } from "../../ui/Text";
import { SyncStatus } from "../folders/SyncStatus";
import { PAGES, pageOf } from "./pages";

// The settings navigation: Back to mail, the title, the nine pages, the footer.
export function SettingsNav() {
  const s = useApp();
  const current = pageOf(s.settingsPage);
  return (
    <nav aria-label="Settings" className="flex size-full flex-col px-4 pb-4 pt-4">
      <div className="flex">
        <Button variant="subtle" size={40} iconStart="arrow-left" onClick={() => s.setDialog(null)}>Back to mail</Button>
      </div>
      {/* The gaps give way in the lowest window, so that the foot always has its place. */}
      <span className="h-5" />
      <div className="h-7 shrink-0">
        <Text variant="subject" as="h1">Settings</Text>
      </div>
      <span className="h-5" />
      <div className="flex shrink-0 flex-col gap-1">
        {PAGES.map((p) => (
          <NavItem key={p.page} icon={p.icon} label={p.label} selected={current === p.page} onClick={() => s.setDialog("settings", p.page)} />
        ))}
      </div>
      <span className="flex-1" />
      <SyncStatus quiet />
      <Text variant="small" tone="muted">HankoMail · Your mail, your rules</Text>
    </nav>
  );
}
