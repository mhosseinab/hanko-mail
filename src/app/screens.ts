import { createElement, Fragment, type ReactNode } from "react";
import { Gallery } from "../features/gallery/Gallery";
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
import { Composer, type ComposeFrame } from "../features/compose/Composer";
import { RequestReview } from "../features/ai/RequestReview";
import { AskPanel } from "../features/ask/AskPanel";
import { SettingsNav } from "../features/settings/SettingsNav";
import { SettingsView } from "../features/settings/SettingsView";
import { WhatsNewDialog } from "../features/settings/WhatsNewDialog";
import { whatsNewState, settingsState, rewriteAppliedState, rewriteState, aiRequestState, askState, bulkState, composeState, moveState, outboxState, sourceState, INBOX_PENDING, inboxState, newsletterState, searchState, warningsState } from "./screenSetups";
import { StatesBoard } from "../features/states/StatesBoard";
import { Onboarding } from "../features/onboarding/Onboarding";
import { setupState } from "./screenSetups";
import { narrowComposeState, narrowInboxState, narrowReadState } from "./narrowSetups";
import { askState as narrowAskState, outboxState as narrowOutboxState, newsletterState as narrowNewsletterState, sourceState as narrowSourceState } from "./screenSetups";
import { SelectionReview } from "../features/mail-list/SelectionReview";
import { SearchResults } from "../features/search/SearchResults";
import { SAMPLE_NOW } from "../backend/sample/clock";
import { backend } from "../backend";
import { useApp } from "../state";

/**
 * Every screen of the design, by the name used in docs/plans/redesign-tasks.md
 * and design/figma/<name>.png. A screen without `render` is registered but not
 * built yet; the visual tests skip it with its task id.
 *
 * In sample mode only, `?screen=<name>&theme=light|dark` opens a screen directly
 * with a fixed clock, so the browser can be laid over the Figma frame.
 */
interface Screen {
  /** The task that builds this screen. */
  task: string;
  /** Puts the app into the screen's state and returns what to draw. */
  render?: () => ReactNode;
  /** Nodes of the screen's reference that a later task draws: node id → task. The checks skip them and list them. */
  pending?: Record<string, string>;
  /** Nodes drawn inside the mail frame or by the system (a scrollbar): the pixel check covers them, the geometry and style checks cannot. Node id → why. */
  pixelsOnly?: Record<string, string>;
  /** Nodes of the reference the product no longer has, by a decision made after the design: node id → why.
   * The geometry and style checks skip them, and the pixel check is skipped for the screen. */
  removed?: Record<string, string>;
}


/** A desktop frame of the mail view: folders, list and reading pane, with the frame's node ids. */
const mailScreen = (frame: "inbox" | "warnings" | "newsletter") =>
  createElement(Shell, {
    platform: "none",
    paneNodes: frame === "warnings" ? { list: "33:3317" } : frame === "inbox" ? undefined : {},
    panes: { folders: createElement(FolderNav), list: createElement(MessageList, { nodes: frame === "inbox", hoverId: frame === "inbox" ? 5 : undefined }), main: { reading: createElement(ReadingPane, { nodes: true, frame }), empty: createElement(ReadingPane) } },
  });

/** Frame 49:4362 was drawn before plan 6.3 added ctrl-a (select all, R2-3): the screen shows the
 * bindings it draws; the app's list shows them all (src/app/shortcuts.test.ts). Raised with the designer. */
const DRAWN_KEYS = KEYMAP.filter((b) => b.action !== "selectAll");

/** The composer frames (D03, D04, D04b): folders, list, and the composer in the main pane. */
const composerScreen = (frame: ComposeFrame) =>
  createElement(Shell, { platform: "none", paneNodes: {}, panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { composer: createElement(Composer, { nodes: true, frame }), reading: createElement(ReadingPane), empty: createElement(ReadingPane) } } });

/** A settings frame: the settings navigation and the page, with the frame's node ids. */
const settingsScreen = () =>
  createElement(Shell, { platform: "none", paneNodes: { folders: "13:1349" }, panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { composer: createElement(Composer), reading: createElement(ReadingPane), empty: createElement(ReadingPane) }, ask: createElement(AskPanel), settingsNav: createElement(SettingsNav, { nodes: true }), settings: createElement(SettingsView, { nodes: true }) } });

/** A narrow frame (R01 to R11): the live shell at 390 wide, with the frame's pane ids. */
const narrowScreen = (paneNodes: { list?: string; main?: string } = {}, listNodes = false, frame?: "narrow-read" | "narrow-newsletter", askNodes = false, composeNodes = false, dialogNodes = false) =>
  createElement(Shell, { platform: "none", paneNodes, dialogNodes, panes: { folders: createElement(FolderNav), list: createElement(MessageList, { narrowNodes: listNodes }), main: { reading: createElement(ReadingPane, frame ? { nodes: true, frame } : {}), empty: createElement(ReadingPane), composer: createElement(Composer, { narrowNodes: composeNodes }), selection: createElement(SelectionReview) }, ask: createElement(AskPanel, { narrowNodes: askNodes }), search: createElement(SearchResults, { reading: createElement(ReadingPane) }) } });

/** Why the AI settings differ from their reference. */
const PAID_AI = "the paid HankoMail AI was removed on 2026-12-11; only your own model remains";

const screens: Record<string, Screen> = {
  // Not a design frame: the live shell, for the behaviour tests.
  shell: { task: "R2-1", render: () => createElement(Root) },
  inbox: {
    task: "R2-4",
    render: () => (inboxState(), createElement(Shell, { platform: "none", panes: { folders: createElement(FolderNav), list: createElement(MessageList, { nodes: true, hoverId: 5 }), main: { reading: createElement(ReadingPane, { nodes: true }), empty: createElement(ReadingPane), composer: createElement(Composer), selection: createElement(SelectionReview) }, ask: createElement(AskPanel), search: createElement(SearchResults, { reading: createElement(ReadingPane) }), settingsNav: createElement(SettingsNav), settings: createElement(SettingsView) } })),
    pending: INBOX_PENDING,
  },
  ask: {
    task: "R4-1",
    pixelsOnly: { "7:947": "the assistant was renamed to Hanko, so its title is wider than in the design" },
    render: () => (
      askState(),
      createElement(Shell, {
        platform: "none",
        paneNodes: { list: "7:727", main: "7:826", ask: "7:942" },
        panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane, { nodes: true, frame: "ask" }), empty: createElement(ReadingPane), composer: createElement(Composer) }, ask: createElement(AskPanel, { nodes: true }) },
      })
    ),
  },
  compose: {
    task: "R3-1",
    render: () => (
      composeState(),
      createElement(Shell, { platform: "none", paneNodes: {}, panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { composer: createElement(Composer, { nodes: true }), reading: createElement(ReadingPane), empty: createElement(ReadingPane) } } })
    ),
  },
  rewrite: { task: "R3-3", render: () => (rewriteState(), composerScreen("rewrite")) },
  "rewrite-applied": { task: "R3-3", render: () => (rewriteAppliedState(), composerScreen("applied")) },
  search: {
    task: "R2-6",
    render: () => (
      searchState(),
      createElement(Shell, {
        platform: "none",
        paneNodes: {},
        panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane) }, search: createElement(SearchResults, { nodes: true, reading: createElement(ReadingPane) }) },
      })
    ),
  },
  bulk: {
    task: "R2-7",
    render: () => (
      bulkState(),
      createElement(Shell, {
        platform: "none",
        paneNodes: {},
        panes: { folders: createElement(FolderNav), list: createElement(MessageList), main: { reading: createElement(ReadingPane), empty: createElement(ReadingPane), selection: createElement(SelectionReview, { nodes: true }) } },
      })
    ),
  },
  "settings-ai": { task: "R5-6", render: () => (settingsState("ai", "features"), settingsScreen()), removed: { "13:1485": PAID_AI, "13:1486": PAID_AI, "13:1497": "one connection is left, so its card takes the whole row" } },
  "settings-ai-privacy": { task: "R5-7", render: () => (settingsState("ai", "privacy"), settingsScreen()) },
  "settings-ai-memory": { task: "R5-8", render: () => (settingsState("ai", "memory"), settingsScreen()) },
  "settings-ai-connection": { task: "R5-6", render: () => (settingsState("ai", "connection"), settingsScreen()), removed: { "31:3021": PAID_AI, "31:3077": "one connection is left, so its card takes the whole row" } },
  "settings-accounts": { task: "R5-1", render: () => (settingsState("accounts"), settingsScreen()) },
  "settings-signatures": { task: "R5-2", render: () => (settingsState("signatures"), settingsScreen()) },
  "settings-mail": { task: "R5-3", render: () => (settingsState("mail"), settingsScreen()) },
  "settings-appearance": { task: "R5-3", render: () => (settingsState("appearance"), settingsScreen()) },
  "settings-rules": { task: "R5-4", render: () => (settingsState("rules"), settingsScreen()) },
  "settings-notifications": { task: "R5-5", render: () => (settingsState("notifications"), settingsScreen()) },
  "settings-storage": { task: "R5-5", render: () => (settingsState("sync"), settingsScreen()) },
  "settings-about": { task: "R5-5", render: () => (settingsState("about"), settingsScreen()) },
  setup: { task: "R5-9", render: () => (setupState("choice"), createElement(Shell, { platform: "none", panes: { setup: createElement(Onboarding, { nodes: "setup" }) } })) },
  "setup-imap": { task: "R5-9", render: () => (setupState("imap"), createElement(Shell, { platform: "none", panes: { setup: createElement(Onboarding, { nodes: "setup-imap" }) } })) },
  warnings: { task: "R2-5", render: () => (warningsState(), mailScreen("warnings")) },
  outbox: {
    task: "R3-2",
    render: () => (
      outboxState(901),
      createElement(Shell, { platform: "none", paneNodes: {}, panes: { folders: createElement(FolderNav), list: createElement(MessageList, { nodes: true }), main: { reading: createElement(ReadingPane, { nodes: true, frame: "outbox" }), empty: createElement(ReadingPane), composer: createElement(Composer) } } })
    ),
  },
  newsletter: {
    task: "R2-5",
    render: () => (newsletterState(), mailScreen("newsletter")),
    pixelsOnly: { "41:4069": "inside the mail frame", "41:4073": "inside the mail frame", "41:4081": "inside the mail frame", "41:4085": "inside the mail frame", "41:4089": "inside the mail frame", "41:4092": "the system scrollbar" },
  },
  "ai-request": { task: "R4-2", render: () => (aiRequestState(), createElement(RequestReview, { nodes: true })) },
  snooze: { task: "R2-8", render: () => createElement(SnoozeScreen) },
  move: { task: "R2-8", render: () => (moveState(), createElement(MoveScreen)) },
  notices: { task: "R2-8", render: () => createElement(NoticesScreen) },
  source: { task: "R2-9", render: () => (sourceState(), createElement(SourceDialog, { nodes: true })) },
  labels: { task: "R2-8", render: () => createElement(LabelsScreen) },
  "whats-new": { task: "R5-5", render: () => (whatsNewState(), createElement(WhatsNewDialog, { nodes: true })) },
  shortcuts: { task: "R2-9", render: () => createElement(ShortcutList, { open: true, onClose: () => {}, bindings: DRAWN_KEYS, nodes: true }) },
  states: { task: "R6-1", render: () => createElement(StatesBoard) },
  "header-mac": { task: "R2-1", render: () => createElement(HeaderScreen, { platform: "macos" }) },
  "header-windows": { task: "R2-1", render: () => createElement(HeaderScreen, { platform: "windows" }) },
  "header-linux": { task: "R2-1", render: () => createElement(HeaderScreen, { platform: "linux" }) },
  gallery: { task: "R1-1", render: () => createElement(Gallery) },
  "narrow-inbox": { task: "R6-2", render: () => (narrowInboxState(), narrowScreen({}, true)) },
  "narrow-read": { task: "R6-2", render: () => (narrowReadState(), narrowScreen({}, false, "narrow-read")) },
  "narrow-ask": { task: "R6-2", render: () => (narrowAskState(), narrowScreen({}, false, undefined, true)) },
  "narrow-compose": { task: "R6-2", render: () => (void narrowComposeState(), narrowScreen({}, false, undefined, false, true)) },
  "narrow-outbox": { task: "R6-2", render: () => (narrowOutboxState(null), narrowScreen({}, true)) },
  "narrow-newsletter": { task: "R6-2", render: () => (narrowNewsletterState(), narrowScreen({}, false, "narrow-newsletter")) },
  "narrow-source": { task: "R6-2", render: () => (narrowSourceState(), narrowScreen({}, false, undefined, false, false, true)) },
  "narrow-labels": { task: "R6-2", render: () => (narrowReadState(), createElement(Fragment, null, narrowScreen(), createElement(NarrowLabels))) },
  "narrow-whats-new": { task: "R6-2", render: () => (narrowInboxState(), whatsNewState(), narrowScreen({}, false, undefined, false, false, true)) },
};


/** Freezes Date at SAMPLE_NOW for the whole page. Screen mode only. */
function fixClock(): void {
  const fixed = SAMPLE_NOW.getTime();
  const Real = Date;
  class Fixed extends Real {
    constructor(...args: unknown[]) {
      if (args.length === 0) super(fixed);
      else super(...(args as [number]));
    }
    static now() {
      return fixed;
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
  fixClock();
  // The tests reach the store and the sample backend through this handle; screen mode only.
  Object.assign(window, { hankomail: { store: useApp, backend } });
  const screen = screens[name];
  root.dataset.screen = screen?.render ? name : "missing";
  root.dataset.pending = JSON.stringify(screen?.pending ?? {});
  root.dataset.pixelsOnly = JSON.stringify(screen?.pixelsOnly ?? {});
  root.dataset.removed = JSON.stringify(screen?.removed ?? {});
  return screen?.render ? screen.render() : null;
}
