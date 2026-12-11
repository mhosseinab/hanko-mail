import { useEffect, useRef, useState, type ReactNode } from "react";
import { OUTBOX, useApp } from "../state";
import { isQuestion } from "../lib/question";
import { fontStack } from "../lib/font";
import { AppHeader } from "./AppHeader";
import { NarrowTop } from "./NarrowTop";
import { Button } from "../ui/Button";
import { isMac, KEYMAP, useKeymap } from "./keymap";
import { SourceDialog } from "../features/reading/SourceDialog";
import { RequestReview } from "../features/ai/RequestReview";
import { WhatsNewDialog } from "../features/settings/WhatsNewDialog";
import { ShortcutList } from "../features/shortcuts/ShortcutList";
import { ListKeys } from "./ListKeys";
import { detectPlatform } from "./platform";
import type { Platform } from "../ui/WindowControls";
import { ToastLayer } from "../ui/Toast";

/** The header's parts in the desktop frames (7:148 of frame 01; the same ids in every frame built from it). */
const FRAME_NODES = { header: "7:148", brand: "7:149", mark: "7:150", name: "7:160", search: "7:161", searchIcon: "7:162", searchText: "7:166", hint: "7:167", ask: "7:170", settings: "7:178", avatar: "7:183" };
import { layoutFor, useWindowWidth, Workspace, type MainSlot } from "./Workspace";

// The new app: header and workspace, wired to the store. The panes are filled in by the
// feature tasks (R2-2 folders, R2-3 list, R2-4 reading …); until then each gets a placeholder.

interface ShellPanes {
  folders?: ReactNode;
  list?: ReactNode;
  main?: Partial<Record<MainSlot, ReactNode>>;
  ask?: ReactNode;
  /** The search results (D05), shown while there is a search. */
  search?: ReactNode;
  /** Settings (D07 to D19): their navigation in the folders' place, the page in the rest. */
  settingsNav?: ReactNode;
  settings?: ReactNode;
  /** Adding an account (D10, D21): the whole window, on a first start or from the account menu. */
  setup?: ReactNode;
}

const initialsOf = (name: string) => name.split(/\s+/).map((w) => w[0] ?? "").join("").slice(0, 2).toUpperCase() || "?";

/** `dialogNodes`: the dialogs drawn by the shell carry their frame's ids (the narrow frames R09, R11). */
export function Shell({ panes = {}, platform, paneNodes, dialogNodes }: { panes?: ShellPanes; platform?: Platform | "none"; paneNodes?: { folders?: string; list?: string; main?: string; ask?: string }; dialogNodes?: boolean }) {
  const search = useRef<HTMLInputElement>(null);
  const [typed, setTyped] = useState("");
  const query = useApp((s) => s.query);
  const setQuery = useApp((s) => s.setQuery);
  const askOpen = useApp((s) => s.askOpen);
  const settingsOpen = useApp((s) => s.dialog === "settings");
  const setupOpen = useApp((s) => s.dialog === "add-account" || s.welcome);
  const aiAsk = useApp((s) => s.settings.ai_consent === "yes" && s.settings.ai_ask !== "off");
  const toggleAsk = useApp((s) => s.toggleAsk);
  const windowAction = useApp((s) => s.windowAction);
  const setDialog = useApp((s) => s.setDialog);
  const accounts = useApp((s) => s.accounts);
  const draft = useApp((s) => s.draft);
  const selected = useApp((s) => s.selected);
  const messageId = useApp((s) => s.messageId);
  const position = useApp((s) => s.settings.reading_pane) as "right" | "below" | "full" | undefined;

  useEffect(() => void useApp.getState().init(), []);
  useAppearance();
  useEffect(() => setTyped(query), [query]);
  const compact = layoutFor(useWindowWidth()) === "one";
  useEffect(() => useApp.setState({ narrow: compact }), [compact]);
  const [foldersOpen, setFoldersOpen] = useState(false);
  const folderId = useApp((s) => s.folderId);
  useEffect(() => setFoldersOpen(false), [folderId, compact]);
  const focusSearch = () => search.current?.focus();
  const [shortcuts, setShortcuts] = useState(false);
  useKeymap("app", {
    search: focusSearch,
    focusSearch,
    shortcuts: () => setShortcuts(true),
    newMessage: () => useApp.getState().compose(),
    reply: () => useApp.getState().detail && useApp.getState().openReply(false),
    replyAll: () => useApp.getState().detail && useApp.getState().openReply(true),
    forward: () => useApp.getState().detail && useApp.getState().forward(),
    checkMail: () => useApp.getState().syncNow(),
  });
  useKeymap("composer", { send: () => void useApp.getState().sendOpen() });

  const toasts = useApp((s) => s.toasts);
  const composeMax = useApp((s) => s.composeMax);
  const askMax = useApp((s) => s.askMax);
  const dismissToast = useApp((s) => s.dismissToast);
  const pauseToast = useApp((s) => s.pauseToast);
  const resumeToast = useApp((s) => s.resumeToast);
  const checking = useApp((s) => s.checking);
  const outboxOpen = useApp((s) => (s.folderId === OUTBOX ? s.outboxOpen : null));
  const wide = layoutFor(useWindowWidth()) === "three";
  const slotNow = draft ? "composer" : null;
  // In the composer the notices sit over it, above its instruction and Send (D04b, 36:3621), not over the list.
  const toastPlace = slotNow && wide && !composeMax ? { left: 220 + (askOpen ? 300 : 340), right: askOpen ? 340 : 0, bottom: 174 } : undefined;
  const slot: MainSlot = draft ? "composer" : selected.length > 1 || checking ? "selection" : messageId !== null || outboxOpen !== null ? "reading" : "empty";
  // One pane: Ask Hanko takes the whole window (R03); the list's top is the narrow one (R01).
  const narrowAsk = compact && askOpen && !draft && !!panes.ask;
  const wideNow = settingsOpen && panes.settings ? panes.settings : query.trim() ? panes.search : undefined;
  const narrowList = compact && slot === "empty" && !narrowAsk && !wideNow;
  const submit = (q: string) => (isQuestion(q) && aiAsk ? void useApp.getState().ask(q) : setQuery(q));
  return (
    <>
    <SourceDialog nodes={dialogNodes} />
    <RequestReview />
    <WhatsNewDialog nodes={dialogNodes} />
    <ShortcutList open={shortcuts} onClose={() => setShortcuts(false)} bindings={KEYMAP} mac={isMac()} />
    <ToastLayer toasts={toasts} onDismiss={dismissToast} onPause={pauseToast} onResume={resumeToast} place={toastPlace} />
    {setupOpen && panes.setup ? (
      <div className="flex h-screen w-full">{panes.setup}</div>
    ) : (
    <Workspace
      header={
        compact ? (
          narrowList ? <NarrowTop typed={typed} onTyped={setTyped} onSubmit={submit} onEscape={() => (setTyped(""), setQuery(""))} onFolders={() => setFoldersOpen(true)} initials={initialsOf(accounts[0]?.displayName ?? "")} nodes={platform === "none"} /> : null
        ) : (
        <AppHeader
          platform={platform ?? detectPlatform()}
          nodes={platform === "none" ? FRAME_NODES : undefined}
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
        />
        )
      }
      foldersOpen={compact && foldersOpen}
      onFoldersClose={() => setFoldersOpen(false)}
      folders={settingsOpen && panes.settingsNav ? panes.settingsNav : panes.folders}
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
      wide={wideNow}
      wideLabel={settingsOpen && panes.settings ? "Settings" : "Search"}
      ask={askOpen ? panes.ask : undefined}
      askWide={askMax}
      position={slot === "composer" && composeMax ? "full" : position}
      nodes={paneNodes ?? (platform === "none" ? { folders: "7:186", list: "7:328", main: "7:427" } : undefined)}
    />
    )}
    {narrowList && !setupOpen && (
      <div className="fixed bottom-4 right-4 z-10">
        <Button variant="primary" size={48} width={168} iconStart="pencil" onClick={() => useApp.getState().compose()} node={platform === "none" ? "15:1807" : undefined}>New message</Button>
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
