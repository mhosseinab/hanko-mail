import { createElement, type ReactNode } from "react";
import { AskPanel } from "../features/ask/AskPanel";
import { Composer } from "../features/compose/Composer";
import { FolderNav } from "../features/folders/FolderNav";
import { MessageList } from "../features/mail-list/MessageList";
import { SelectionReview } from "../features/mail-list/SelectionReview";
import { Onboarding } from "../features/onboarding/Onboarding";
import { ReadingPane } from "../features/reading/ReadingPane";
import { SearchResults } from "../features/search/SearchResults";
import { SettingsNav } from "../features/settings/SettingsNav";
import { SettingsView } from "../features/settings/SettingsView";
import { useApp } from "../state";
import { ErrorBoundary } from "./ErrorBoundary";
import { Shell } from "./Shell";

/** A pane that shows a message instead of taking the window down when it fails to draw. */
const guarded = (what: string, child: ReactNode, reset?: "folder" | "message") => <Guard what={what} reset={reset}>{child}</Guard>;

function Guard({ what, reset, children }: { what: string; reset?: "folder" | "message"; children: ReactNode }) {
  const key = useApp((s) => (reset === "folder" ? s.folderId : reset === "message" ? s.messageId : null));
  return <ErrorBoundary what={what} resetKey={key}>{children}</ErrorBoundary>;
}

/** The app: the shell with every pane (plan section 6). Also the `shell` screen of the behaviour tests. */
export function Root() {
  return (
    <Shell
      panes={{
        folders: guarded("The folders", createElement(FolderNav)),
        list: guarded("The message list", createElement(MessageList), "folder"),
        main: {
          reading: guarded("This message", createElement(ReadingPane), "message"),
          empty: createElement(ReadingPane),
          selection: guarded("The selection", createElement(SelectionReview)),
          composer: guarded("The message being written", createElement(Composer)),
        },
        ask: guarded("Ask Hanko", createElement(AskPanel)),
        search: guarded("The search results", createElement(SearchResults, { reading: createElement(ReadingPane) })),
        settingsNav: createElement(SettingsNav),
        settings: guarded("Settings", createElement(SettingsView)),
        setup: createElement(Onboarding),
      }}
    />
  );
}
