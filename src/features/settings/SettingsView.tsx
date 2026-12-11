import { EmptyState } from "../../patterns/EmptyState";
import { useApp } from "../../state";
import { Accounts } from "./Accounts";
import { Signatures } from "./Signatures";
import { MailSettings } from "./MailSettings";
import { Appearance } from "./Appearance";
import { Rules } from "./Rules";
import { Notifications } from "./Notifications";
import { Storage } from "./Storage";
import { About } from "./About";
import { AiPage } from "./ai/AiPage";
import { PAGES, pageOf, type Page } from "./pages";

// The settings content (plan D07 to D19): the page chosen in the navigation, 1220 wide, padding 32/48.
const BUILT: Partial<Record<Page, (nodes: boolean) => React.ReactNode>> = {
  accounts: (nodes) => <Accounts nodes={nodes} />,
  signatures: (nodes) => <Signatures nodes={nodes} />,
  mail: (nodes) => <MailSettings nodes={nodes} />,
  appearance: (nodes) => <Appearance nodes={nodes} />,
  rules: (nodes) => <Rules nodes={nodes} />,
  notifications: (nodes) => <Notifications nodes={nodes} />,
  sync: (nodes) => <Storage nodes={nodes} />,
  about: (nodes) => <About nodes={nodes} />,
  ai: (nodes) => <AiPage nodes={nodes} />,
};

export function SettingsView({ nodes = false }: { nodes?: boolean }) {
  const page = pageOf(useApp((s) => s.settingsPage));
  const draw = BUILT[page];
  const label = PAGES.find((p) => p.page === page)?.label ?? "Settings";
  return (
    <div className="flex size-full min-h-0 flex-col overflow-y-auto px-12 pb-8 pt-8">
      {draw ? draw(nodes) : <EmptyState tag="Coming next" icon="info-circle" title={label} text="This page moves to the new design in a later step. Until then it is in the classic settings." />}
    </div>
  );
}
