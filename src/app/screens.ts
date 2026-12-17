import { createElement, Fragment, type ReactNode } from "react";
import { HeaderScreen } from "./HeaderScreen";
import { Shell } from "./Shell";
import { Root } from "./Root";
import { FolderNav } from "../features/folders/FolderNav";
import { MessageList } from "../features/mail-list/MessageList";
import { ReadingPane } from "../features/reading/ReadingPane";
import { LabelsScreen, MoveScreen, NarrowLabels, NoticesScreen, SnoozeScreen } from "./OverlayScreens";
import { SourceDialog } from "../features/reading/SourceDialog";
import { ShortcutList } from "../features/shortcuts/ShortcutList";
import { KEYMAP } from "./keymap";
import { Composer } from "../features/compose/Composer";
import { RequestReview } from "../features/ai/RequestReview";
import { AskPanel } from "../features/ask/AskPanel";
import { SettingsNav } from "../features/settings/SettingsNav";
import { SettingsView } from "../features/settings/SettingsView";
import { WhatsNewDialog } from "../features/settings/WhatsNewDialog";
import { whatsNewState, settingsState, rewriteAppliedState, rewriteState, aiRequestState, askState, bulkState, composeState, moveState, outboxState, sourceState, inboxState, newsletterState, searchState, warningsState } from "./screenSetups";
import { StatesBoard } from "../features/states/StatesBoard";
import { Onboarding } from "../features/onboarding/Onboarding";
import { setupState } from "./screenSetups";
import { narrowCalendarState, narrowComposeState, narrowInboxState, narrowReadState } from "./narrowSetups";
import { askState as narrowAskState, outboxState as narrowOutboxState, newsletterState as narrowNewsletterState, sourceState as narrowSourceState } from "./screenSetups";
import { SelectionReview } from "../features/mail-list/SelectionReview";
import { SearchResults } from "../features/search/SearchResults";
import { SAMPLE_NOW } from "../backend/sample/clock";
import { todayState } from "./todaySetup";
import { sampleImapAccount, sampleLostGrant } from "../backend/sample/calendarConnect";
import { backend } from "../backend";
import { useApp } from "../state";

/**
 * Fixed screens of the app, for the UI tests. In sample mode only,
 * `?screen=<name>&theme=light|dark` opens a screen directly with a fixed clock.
 */
interface Screen {
  /** Puts the app into the screen's state and returns what to draw. */
  render?: () => ReactNode;
}


/** A desktop screen of the mail view: folders, list and reading pane. */
const mailScreen = () =>
  createElement(Shell, {
    platform: "none",
    panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane) } },
  });

/** The shortcuts screen leaves out ctrl-a (select all); the app's list shows them all (src/app/shortcuts.test.ts). */
const DRAWN_KEYS = KEYMAP.filter((b) => b.action !== "selectAll");

/** The composer screens: folders, list, and the composer in the main pane. */
const composerScreen = () =>
  createElement(Shell, { platform: "none", panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { composer: createElement(Composer), reading: createElement(ReadingPane), empty: createElement(ReadingPane) } } });

/** A settings screen: the settings navigation and the page. */
const settingsScreen = () =>
  createElement(Shell, { platform: "none", panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { composer: createElement(Composer), reading: createElement(ReadingPane), empty: createElement(ReadingPane) }, ask: createElement(AskPanel), settingsNav: createElement(SettingsNav), settings: createElement(SettingsView) } });

/** A narrow screen: the live shell at 390 wide. */
const narrowScreen = () =>
  createElement(Shell, { platform: "none", panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane), composer: createElement(Composer), selection: createElement(SelectionReview) }, ask: createElement(AskPanel), search: createElement(SearchResults, { reading: createElement(ReadingPane) }) } });


const screens: Record<string, Screen> = {
  // The live shell, for the behaviour tests.
  shell: { render: () => createElement(Root) },
  today: { render: () => (todayState(), createElement(Root)) },
  inbox: {
    render: () => (inboxState(), createElement(Shell, { platform: "none", panes: { folders: createElement(FolderNav), list: createElement(MessageList, { hoverId: 5 }), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane), composer: createElement(Composer), selection: createElement(SelectionReview) }, ask: createElement(AskPanel), search: createElement(SearchResults, { reading: createElement(ReadingPane) }), settingsNav: createElement(SettingsNav), settings: createElement(SettingsView) } })),
  },
  ask: {
    render: () => (
      askState(),
      createElement(Shell, {
        platform: "none",
        panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane), composer: createElement(Composer) }, ask: createElement(AskPanel) },
      })
    ),
  },
  compose: {
    render: () => (
      composeState(),
      createElement(Shell, { platform: "none", panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { composer: createElement(Composer), reading: createElement(ReadingPane), empty: createElement(ReadingPane) } } })
    ),
  },
  rewrite: { render: () => (rewriteState(), composerScreen()) },
  "rewrite-applied": { render: () => (rewriteAppliedState(), composerScreen()) },
  search: {
    render: () => (
      searchState(),
      createElement(Shell, {
        platform: "none",
        panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane) }, search: createElement(SearchResults, { reading: createElement(ReadingPane) }) },
      })
    ),
  },
  bulk: {
    render: () => (
      bulkState(),
      createElement(Shell, {
        platform: "none",
        panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane), selection: createElement(SelectionReview) } },
      })
    ),
  },
  "settings-ai": { render: () => (settingsState("ai", "features"), settingsScreen()) },
  "settings-ai-privacy": { render: () => (settingsState("ai", "privacy"), settingsScreen()) },
  "settings-ai-memory": { render: () => (settingsState("ai", "memory"), settingsScreen()) },
  "settings-ai-connection": { render: () => (settingsState("ai", "connection"), settingsScreen()) },
  "settings-accounts": { render: () => (settingsState("accounts"), settingsScreen()) },
  "settings-signatures": { render: () => (settingsState("signatures"), settingsScreen()) },
  "settings-mail": { render: () => (settingsState("mail"), settingsScreen()) },
  "settings-appearance": { render: () => (settingsState("appearance"), settingsScreen()) },
  "settings-rules": { render: () => (settingsState("rules"), settingsScreen()) },
  "settings-notifications": { render: () => (settingsState("notifications"), settingsScreen()) },
  "settings-storage": { render: () => (settingsState("sync"), settingsScreen()) },
  "settings-about": { render: () => (settingsState("about"), settingsScreen()) },
  setup: { render: () => (setupState("choice"), createElement(Shell, { platform: "none", panes: { setup: createElement(Onboarding) } })) },
  "setup-imap": { render: () => (setupState("imap"), createElement(Shell, { platform: "none", panes: { setup: createElement(Onboarding) } })) },
  warnings: { render: () => (warningsState(), mailScreen()) },
  outbox: {
    render: () => (
      outboxState(901),
      createElement(Shell, { platform: "none", panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane), composer: createElement(Composer) } } })
    ),
  },
  newsletter: {
    render: () => (newsletterState(), mailScreen()),
  },
  "ai-request": { render: () => (aiRequestState(), createElement(RequestReview)) },
  snooze: { render: () => createElement(SnoozeScreen) },
  move: { render: () => (moveState(), createElement(MoveScreen)) },
  notices: { render: () => createElement(NoticesScreen) },
  source: { render: () => (sourceState(), createElement(SourceDialog)) },
  labels: { render: () => createElement(LabelsScreen) },
  "whats-new": { render: () => (whatsNewState(), createElement(WhatsNewDialog)) },
  // Frame 32: the calendar in month view, on today, with "Up next" over the month.
  "calendar-month": { render: () => (useApp.setState({ view: "calendar", calendarMode: "month" }), mailScreen()) },
  // Frames 34 and 35: the sample week, and its Monday in day view.
  "calendar-week": { render: () => (useApp.setState({ view: "calendar", calendarMode: "week" }), mailScreen()) },
  "calendar-day": { render: () => (useApp.setState({ view: "calendar", calendarMode: "day", calendarAnchor: "2026-12-07" }), mailScreen()) },
  // Frame 35 with its panel: Monday's design review selected, its details on the right.
  "calendar-details": {
    render: () => (
      useApp.setState({ view: "calendar", calendarMode: "day", calendarAnchor: "2026-12-07" }),
      void backend.listEvents(0, 2 ** 31).then((all) => useApp.getState().selectEvent(all.find((e) => e.title === "Design review")?.id ?? null)),
      mailScreen()
    ),
  },
  // Frame 33: a new event over the month, from 15:00 on Wednesday 16 December.
  "calendar-new-event": {
    render: () => (
      useApp.setState({ view: "calendar", calendarMode: "month" }),
      void backend.listCalendars().then((calendars) => {
        useApp.setState({ calendars });
        useApp.getState().openNewEvent({ start: { day: "2026-12-16", minutes: 15 * 60 } });
        const open = useApp.getState().eventDialog;
        if (open) useApp.setState({ eventDialog: { ...open, form: { ...open.form, title: "Design alignment" } } });
      }),
      mailScreen()
    ),
  },
  // The agenda: 30 days from today.
  "calendar-agenda": { render: () => (useApp.setState({ view: "calendar", calendarMode: "agenda" }), mailScreen()) },
  // Day view on the day Berlin's clocks go back (Sunday 25 October 2026), for the repeated hour.
  "calendar-dst": { render: () => (useApp.setState({ view: "calendar", calendarMode: "day", calendarAnchor: "2026-10-25" }), mailScreen()) },
  // No account's Calendar on: the calendar offers Connect calendar for each account.
  "calendar-empty": { render: () => (void backend.disconnectCalendar(1), void backend.disconnectCalendar(2), useApp.setState({ view: "calendar", calendarMode: "month" }), mailScreen()) },
  // Work's calendar access has ended: the sidebar offers Reconnect calendar.
  "calendar-reconnect": { render: () => (sampleLostGrant(2), useApp.setState({ view: "calendar", calendarMode: "month" }), mailScreen()) },
  // Settings · Accounts with Calendar on for Personal, Work's access ended, and an IMAP account with it off.
  "settings-calendar-connect": { render: () => (sampleImapAccount(), sampleLostGrant(2), settingsState("accounts"), settingsScreen()) },
  shortcuts: { render: () => createElement(ShortcutList, { open: true, onClose: () => {}, bindings: DRAWN_KEYS }) },
  states: { render: () => createElement(StatesBoard) },
  "header-mac": { render: () => createElement(HeaderScreen, { platform: "macos" }) },
  "header-windows": { render: () => createElement(HeaderScreen, { platform: "windows" }) },
  "header-linux": { render: () => createElement(HeaderScreen, { platform: "linux" }) },
  "narrow-inbox": { render: () => (narrowInboxState(), narrowScreen()) },
  "narrow-read": { render: () => (narrowReadState(), narrowScreen()) },
  "narrow-ask": { render: () => (narrowAskState(), narrowScreen()) },
  "narrow-compose": { render: () => (void narrowComposeState(), narrowScreen()) },
  "narrow-outbox": { render: () => (narrowOutboxState(null), narrowScreen()) },
  "narrow-newsletter": { render: () => (narrowNewsletterState(), narrowScreen()) },
  "narrow-source": { render: () => (narrowSourceState(), narrowScreen()) },
  "narrow-labels": { render: () => (narrowReadState(), createElement(Fragment, null, narrowScreen(), createElement(NarrowLabels))) },
  "narrow-calendar": { render: () => (narrowCalendarState(), narrowScreen()) },
  "narrow-whats-new": { render: () => (narrowInboxState(), whatsNewState(), narrowScreen()) },
};


/** Freezes Date at SAMPLE_NOW for the whole page. Screen mode only. */
function fixClock(running = false): void {
  const fixed = SAMPLE_NOW.getTime();
  const Real = Date;
  const started = Real.now();
  const current = () => fixed + (running ? Real.now() - started : 0);
  class Fixed extends Real {
    constructor(...args: unknown[]) {
      if (args.length === 0) super(current());
      else super(...(args as [number]));
    }
    static now() {
      return current();
    }
  }
  globalThis.Date = Fixed as DateConstructor;
}

/**
 * Reads `?screen=&theme=`. Returns what to draw instead of the app (null for a
 * screen not built yet), or undefined for the normal app. Only in sample mode: the desktop app never takes a screen.
 */
export function screenFromUrl(sample: boolean, search = location.search): ReactNode | undefined {
  const params = new URLSearchParams(search);
  const name = params.get("screen");
  if (!sample || !name) return undefined;
  const root = document.documentElement;
  root.dataset.backend = "sample";
  const theme = params.get("theme");
  if (theme === "light" || theme === "dark") root.setAttribute("data-theme", theme);
  fixClock(name === "today");
  // The tests reach the store and the sample backend through this handle; screen mode only.
  Object.assign(window, { hankomail: { store: useApp, backend } });
  const screen = screens[name];
  root.dataset.screen = screen?.render ? name : "missing";
  return screen?.render ? screen.render() : null;
}
