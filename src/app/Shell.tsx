import { aiOn } from "../lib/ai";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { OUTBOX, useApp } from "../state";
import { isQuestion } from "../lib/question";
import { fontStack } from "../lib/font";
import { AppHeader } from "./AppHeader";
import { NarrowTop } from "./NarrowTop";
import { Button } from "../ui/Button";
import { isMac, KEYMAP, useKeymap } from "./keymap";
import { FileViewer } from "../features/reading/FileViewer";
import { ConfirmDialog } from "../features/actions/ConfirmDialog";
import { SourceDialog } from "../features/reading/SourceDialog";
import { SendToDialog } from "../features/sendto/SendToDialog";
import { RequestReview } from "../features/ai/RequestReview";
import { RestartDialog, UpdateNotice } from "../features/settings/UpdateNotice";
import { WhatsNewDialog } from "../features/settings/WhatsNewDialog";
import { ShortcutList } from "../features/shortcuts/ShortcutList";
import { CalendarNav } from "../features/calendar/CalendarNav";
import { CalendarView } from "../features/calendar/CalendarView";
import { EventDialog } from "../features/calendar/EventDialog";
import { UpNextBar } from "../features/calendar/UpNextBar";
import { TodayPage } from "../features/today/TodayPage";
import { WorkSign } from "../features/folders/WorkSign";
import { ListKeys } from "./ListKeys";
import { ViewSwitch } from "../patterns/ViewSwitch";
import { detectPlatform } from "./platform";
import { WindowControls, type Platform } from "../ui/WindowControls";
import { backend } from "../backend";
import { ToastLayer } from "../ui/Toast";

import { layoutFor, useWindowWidth, Workspace, type MainSlot } from "./Workspace";

// The app: header and workspace, wired to the store.

interface ShellPanes {
  folders?: ReactNode;
  list?: ReactNode;
  main?: Partial<Record<MainSlot, ReactNode>>;
  ask?: ReactNode;
  /** The search results, shown while there is a search. */
  search?: ReactNode;
  /** Settings: their navigation in the folders' place, the page in the rest. */
  settingsNav?: ReactNode;
  settings?: ReactNode;
  /** Adding an account: the whole window, on a first start or from the account menu. */
  setup?: ReactNode;
}

const initialsOf = (name: string) => name.split(/\s+/).map((w) => w[0] ?? "").join("").slice(0, 2).toUpperCase() || "?";

/** The calendar's view keys, which a narrow window (agenda only) leaves out. */
const VIEW_KEYS: string[] = ["dayView", "weekView", "monthView", "agendaView"];

export function Shell({ panes = {}, platform }: { panes?: ShellPanes; platform?: Platform | "none" }) {
  const search = useRef<HTMLInputElement>(null);
  const [typed, setTyped] = useState("");
  const query = useApp((s) => s.query);
  const setQuery = useApp((s) => s.setQuery);
  const askOpen = useApp((s) => s.askOpen);
  const settingsOpen = useApp((s) => s.dialog === "settings");
  const about = useApp((s) => s.dialog === "settings" && s.settingsPage === "about");
  const calendar = useApp((s) => s.view === "calendar");
  const today = useApp((s) => s.view !== "calendar" && s.folderId === -13);
  const setupOpen = useApp((s) => s.dialog === "add-account" || s.welcome);
  const aiAsk = useApp((s) => aiOn(s.settings, "ask"));
  const toggleAsk = useApp((s) => s.toggleAsk);
  const windowAction = useApp((s) => s.windowAction);
  const setDialog = useApp((s) => s.setDialog);
  const setView = useApp((s) => s.setView);
  const accounts = useApp((s) => s.accounts);
  const draft = useApp((s) => s.draft);
  const selected = useApp((s) => s.selected);
  const messageId = useApp((s) => s.messageId);
  const position = useApp((s) => s.settings.reading_pane) as "right" | "below" | "full" | undefined;

  useEffect(() => void useApp.getState().init(), []);
  useAppearance();
  useEffect(() => setTyped(query), [query]);
  const compact = layoutFor(useWindowWidth()) === "one";
  // Set on the first render too, before the panes' effects: a calendar shown at once lists the narrow range.
  useState(() => useApp.setState({ narrow: compact }));
  useEffect(() => {
    const s = useApp.getState();
    if (s.narrow === compact) return;
    useApp.setState({ narrow: compact });
    if (s.settings.focused_inbox === "on" || (compact && s.only !== "all" && s.only !== "unread")) void s.reloadList(false);
  }, [compact]);
  const [foldersOpen, setFoldersOpen] = useState(false);
  const folderId = useApp((s) => s.folderId);
  useEffect(() => setFoldersOpen(false), [folderId, compact]);
  const focusSearch = () => search.current?.focus();
  const [shortcuts, setShortcuts] = useState(false);
  useKeymap("app", {
    search: focusSearch,
    focusSearch,
    shortcuts: () => setShortcuts(true),
    newMessage: () => (useApp.getState().setView("mail"), useApp.getState().compose()),
    reply: () => useApp.getState().detail && useApp.getState().openReply(false),
    replyAll: () => useApp.getState().detail && useApp.getState().openReply(true),
    forward: () => useApp.getState().detail && useApp.getState().forward(),
    checkMail: () => useApp.getState().syncNow(),
    goCalendar: () => useApp.getState().setView("calendar"),
    goToday: () => (useApp.getState().setView("mail"), useApp.getState().selectFolder(-13)),
    goMail: () => useApp.getState().setView("mail"),
  });
  const calendarToday = useApp((s) => s.calendarToday);
  const stepCalendar = useApp((s) => s.stepCalendar);
  const setCalendarMode = useApp((s) => s.setCalendarMode);
  useKeymap("calendar", calendar && !settingsOpen ? {
    calendarToday, calendarNext: () => stepCalendar(1), calendarPrevious: () => stepCalendar(-1),
    // A narrow window shows the agenda only: no view keys.
    ...(compact ? {} : { dayView: () => setCalendarMode("day"), weekView: () => setCalendarMode("week"), monthView: () => setCalendarMode("month"), agendaView: () => setCalendarMode("agenda") }),
  } : {});
  useKeymap("composer", { send: () => void useApp.getState().sendChecked() });

  const toasts = useApp((s) => s.toasts);
  const composeMax = useApp((s) => s.composeMax);
  const askMax = useApp((s) => s.askMax);
  const dismissToast = useApp((s) => s.dismissToast);
  const pauseToast = useApp((s) => s.pauseToast);
  const resumeToast = useApp((s) => s.resumeToast);
  const checking = useApp((s) => s.checking);
  const outboxOpen = useApp((s) => (s.folderId === OUTBOX ? s.outboxOpen : null));
  const layout = layoutFor(useWindowWidth());
  const wide = layout === "three";
  const slotNow = draft ? "composer" : null;
  // In the composer the notices sit over it, above its instruction and Send, not over the list.
  const toastPlace = slotNow && wide && !composeMax ? { left: 220 + (askOpen ? 300 : 340), right: askOpen ? 340 : 0, bottom: 174 } : undefined;
  const notices = <ToastLayer toasts={toasts} onDismiss={dismissToast} onPause={pauseToast} onResume={resumeToast} place={toastPlace} />;
  const viewed = useApp((s) => s.viewed);
  const slot: MainSlot = draft ? "composer" : selected.length > 1 || checking ? "selection" : messageId !== null || outboxOpen !== null ? "reading" : "empty";
  // One pane: Ask Hanko takes the whole window; the list's top is the narrow one.
  const narrowAsk = compact && askOpen && !draft && !!panes.ask;
  // The calendar takes the wide slot; settings and a search go over it.
  const wideNow = settingsOpen && panes.settings ? panes.settings : query.trim() ? panes.search : calendar ? <CalendarView /> : today ? <TodayPage /> : undefined;
  const narrowList = compact && slot === "empty" && !narrowAsk && !wideNow;
  const narrowCalendar = compact && calendar && !narrowAsk && !settingsOpen && !query.trim();
  // A search is of mail: it shows the mail view.
  const submit = (q: string) => (isQuestion(q) && aiAsk ? void useApp.getState().ask(q) : (useApp.getState().setView("mail"), setQuery(q)));
  return (
    <>
    <ConfirmDialog />
    <SourceDialog />
    <SendToDialog />
    <RequestReview />
    <WhatsNewDialog />
    <RestartDialog />
    {/* The calendar draws its own; in the mail, the Up next bar and the Calendar tab open it. */}
    {!calendar && <EventDialog />}
    <ShortcutList open={shortcuts} onClose={() => setShortcuts(false)} bindings={compact ? KEYMAP.filter((b) => !VIEW_KEYS.includes(b.action)) : KEYMAP} mac={isMac()} />
    {/* A dialog covers the window, so the notices about the file are shown in it. */}
    {viewed ? <FileViewer key={`${viewed.messageId} ${viewed.index}`} file={viewed} notices={notices} /> : notices}
    {setupOpen && panes.setup ? (
      <div className="relative flex h-screen w-full">
        {panes.setup}
        {/* No header here: a strip along the top still moves the window and holds its buttons. */}
        <div data-tauri-drag-region className="absolute inset-x-0 top-0 flex h-10 items-center justify-end">
          {(platform ?? detectPlatform()) !== "macos" && platform !== "none" && (
            <WindowControls platform={platform ?? detectPlatform()} native={backend.real} onMinimise={() => windowAction("minimise")} onMaximise={() => windowAction("maximise")} onClose={() => windowAction("close")} />
          )}
        </div>
      </div>
    ) : (
    <Workspace
      header={<>
        {compact ? (
          narrowList || narrowCalendar ? <NarrowTop canAsk={aiAsk} typed={typed} onTyped={setTyped} onSubmit={submit} onEscape={() => (setTyped(""), setQuery(""))} onFolders={() => setFoldersOpen(true)} initials={initialsOf(accounts[0]?.displayName ?? "")} /> : null
        ) : (
        <AppHeader
          canAsk={aiAsk}
          platform={platform ?? detectPlatform()}
          query={typed}
          onQuery={setTyped}
          onSubmit={submit}
          onEscape={() => (setTyped(""), setQuery(""))}
          onAskHanko={toggleAsk}
          onSettings={() => setDialog("settings")}
          onAccount={() => setDialog("settings", "accounts")}
          initials={initialsOf(accounts[0]?.displayName ?? "")}
          onWindow={windowAction}
          searchRef={search}
          compact={compact}
          viewSwitch={layout === "two" && <ViewSwitch view={calendar ? "calendar" : "mail"} onChange={setView} inline onNewEvent={calendar ? undefined : () => useApp.getState().openNewEvent()} />}
          work={!wide && <WorkSign size={40} />}
        />
        )}
        {!about && <UpdateNotice />}
      </>}
      foldersOpen={compact && foldersOpen}
      onFoldersClose={() => setFoldersOpen(false)}
      folders={settingsOpen && panes.settingsNav ? panes.settingsNav : calendar ? <CalendarNav /> : panes.folders}
      foldersLabel={calendar && !(settingsOpen && panes.settingsNav) ? "Calendars" : "Folders"}
      list={
        panes.list && (
          <>
            <ListKeys />
            {panes.list}
          </>
        )
      }
      main={narrowAsk ? panes.ask : panes.main?.[slot]}
      slot={narrowAsk ? "reading" : slot}
      top={!calendar && !today && !compact && !settingsOpen && <UpNextBar />}
      wide={wideNow}
      wideLabel={settingsOpen && panes.settings ? "Settings" : query.trim() ? "Search" : today ? "Today" : "Calendar"}
      ask={askOpen ? panes.ask : undefined}
      askWide={askMax}
      position={slot === "composer" && composeMax ? "full" : position}
    />
    )}
    {narrowList && !setupOpen && (
      <div className="fixed bottom-4 right-4 z-10">
        <Button variant="primary" size={48} width={168} iconStart="pencil" onClick={() => useApp.getState().compose()}>New message</Button>
      </div>
    )}
    </>
  );
}

/** Theme, font and text size on <html>, as they change. On a design screen the first values are
 * the screen's own (its URL sets the theme); only later changes apply. */
function useAppearance() {
  const theme = useApp((s) => s.settings.theme);
  const font = useApp((s) => s.settings.font);
  const size = useApp((s) => s.settings.text_size);
  const systemFont = useApp((s) => s.systemFont);
  const screen = useRef(new URLSearchParams(window.location.search).has("screen"));
  const seen = useRef<{ theme?: string; look?: string }>({});
  useEffect(() => {
    if (!theme) return;
    const before = seen.current.theme;
    seen.current.theme = theme;
    if (screen.current && (before === undefined || before === theme)) return;
    const root = document.documentElement;
    if (theme === "system") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", theme);
  }, [theme]);
  useEffect(() => {
    const look = `${font}|${size}`;
    const before = seen.current.look;
    seen.current.look = look;
    if (screen.current && (before === undefined || before === look || before === "undefined|undefined")) return;
    const root = document.documentElement;
    root.style.setProperty("--font-sans", fontStack(font === "system" ? "system" : "inter", systemFont.family));
    // The tokens are in rem, made for 15 px text on a 16 px root: every size follows this one.
    root.style.fontSize = `${(Number(size ?? "15") * 16) / 15}px`;
  }, [font, size, systemFont]);
}
