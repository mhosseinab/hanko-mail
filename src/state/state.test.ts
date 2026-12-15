// the slices on the sample backend.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { ALL_INBOXES, createAppStore, MARK_READ_DELAY_MS, PAGE, REFRESH_DELAY_MS, SAVE_DELAY_MS } from "./index";

const row = (id: number): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: `Sender ${id}`, fromAddress: `s${id}@x`, to: "me", subject: `Subject ${id}`, preview: "",
  date: 1_000_000 - id, unread: false, flagged: false, pinned: false, focused: true, hasAttachment: false, categories: [], snoozedUntil: null, auth: null,
});
const all = Array.from({ length: 120 }, (_, i) => row(i + 1));

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("mail slice", () => {
  beforeEach(() => {
    vi.spyOn(backend, "listMessages").mockImplementation(async (_f, _focused, limit, offset) => all.slice(offset, offset + limit));
    vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  });

  it("pages 120 messages in pages of 50", async () => {
    const store = createAppStore();
    store.setState({ folderId: ALL_INBOXES, accounts: [{ id: 1 } as never] });
    await store.getState().reloadList(false);
    expect(PAGE).toBe(50);
    expect(store.getState().items).toHaveLength(50);
    expect(store.getState().hasMore).toBe(true);
    await store.getState().loadMore();
    expect(store.getState().items).toHaveLength(100);
    await store.getState().loadMore();
    expect(store.getState().items.map((m) => m.id)).toEqual(all.map((m) => m.id));
    expect(store.getState().hasMore).toBe(false);
  });

  it("reloads when the engine reports changed mail", async () => {
    vi.useFakeTimers();
    let changed: (accountId: number) => void = () => {};
    vi.spyOn(backend, "onChanged").mockImplementation((l) => ((changed = l), () => {}));
    const store = createAppStore();
    const refresh = vi.fn(async () => {});
    store.setState({ refresh });
    store.getState().listen();
    changed(1);
    changed(2);
    expect(refresh).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(REFRESH_DELAY_MS);
    expect(refresh).toHaveBeenCalledTimes(1);
  });

  it("puts a message back when the engine refuses a move", async () => {
    const store = createAppStore();
    store.setState({ folderId: ALL_INBOXES, accounts: [{ id: 1 } as never] });
    await store.getState().reloadList(false);
    vi.spyOn(backend, "moveMessages").mockRejectedValue("The server said no.");
    vi.spyOn(backend, "listAccounts").mockResolvedValue([{ id: 1 } as never]);
    vi.spyOn(backend, "listFolders").mockResolvedValue([]);
    vi.spyOn(backend, "listDrafts").mockResolvedValue([]);
    const moving = store.getState().moveMessages([3], { role: "archive" });
    expect(store.getState().items.some((m) => m.id === 3)).toBe(false); // optimistic
    await moving;
    expect(store.getState().items.some((m) => m.id === 3)).toBe(true); // rolled back
    expect(store.getState().toast?.text).toBe("The server said no.");
  });
});

describe("selection slice", () => {
  it("toggles and selects ranges", async () => {
    const store = createAppStore();
    store.setState({ items: all.slice(0, 10), messageId: 3, selected: [3] });
    await store.getState().selectMessage(5, "toggle");
    expect(store.getState().selected).toEqual([3, 5]);
    await store.getState().selectMessage(3, "toggle");
    expect(store.getState().selected).toEqual([5]);
    await store.getState().selectMessage(7, "range");
    expect(store.getState().selected).toEqual([3, 4, 5, 6, 7]);
    expect(store.getState().targets()).toEqual([3, 4, 5, 6, 7]);
  });

  it("checks messages from the circle without dropping the others", () => {
    const store = createAppStore();
    store.setState({ items: all.slice(0, 10), messageId: 3, selected: [3] });
    store.getState().checkMessage(5); // one open message: checking starts with only this one
    expect(store.getState()).toMatchObject({ checking: true, selected: [5] });
    store.getState().checkMessage(6);
    expect(store.getState().selected).toEqual([5, 6]);
    store.getState().checkMessage(5);
    store.getState().checkMessage(6);
    expect(store.getState()).toMatchObject({ checking: false, selected: [] });
  });

  it("adds to a Ctrl-click selection from the circle", async () => {
    const store = createAppStore();
    store.setState({ items: all.slice(0, 10), messageId: 3, selected: [3] });
    await store.getState().selectMessage(4, "toggle");
    store.getState().checkMessage(7);
    expect(store.getState()).toMatchObject({ checking: true, selected: [3, 4, 7] });
  });
});

describe("compose slice", () => {
  it("saves a draft once the writer pauses", async () => {
    vi.useFakeTimers();
    const save = vi.spyOn(backend, "saveDraft").mockResolvedValue(42);
    const store = createAppStore();
    const draft = { accountId: 1, to: "lena@x", cc: "", bcc: "", subject: "Hi", html: "<p>Hi</p>", quote: "", inReplyTo: null, references: null, attachments: [], isReply: false };
    store.getState().touchDraft(draft);
    store.getState().touchDraft({ ...draft, html: "<p>Hi Lena</p>" });
    await vi.advanceTimersByTimeAsync(SAVE_DELAY_MS - 1);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(save).toHaveBeenCalledTimes(1);
    expect(JSON.parse(save.mock.calls[0][2]).html).toBe("<p>Hi Lena</p>");
    expect(store.getState().draftSaved).toBe(true);
    expect(store.getState().draft?.id).toBe(42);
  });
});

describe("search, ai, settings, ui slices", () => {
  it("opens on All inboxes, not the first account's inbox", async () => {
    const store = createAppStore();
    await store.getState().refresh();
    expect(store.getState().folderId).toBe(ALL_INBOXES);
  });

  it("search lists results for a query and the folder again when cleared", async () => {
    const store = createAppStore();
    await store.getState().refresh();
    store.getState().setQuery("sign-off");
    await vi.waitFor(() => expect(store.getState().items[0]?.subject).toBe("Launch checklist — final review"));
    store.getState().setQuery("");
    await vi.waitFor(() => expect(store.getState().items.length).toBeGreaterThan(1));
  });

  it("ai answers a question and lists its sources", async () => {
    const store = createAppStore();
    await store.getState().setSetting("ai_preview", "off");
    await store.getState().ask("What do I need to do?");
    expect(store.getState().answer?.result?.sources.map((s) => s.fromName)).toEqual(["Lena Meyer", "Theo Grant"]);
    expect(store.getState().items.map((s) => s.fromName)).toEqual(["Lena Meyer", "Theo Grant"]);
  });

  it("settings load and save", async () => {
    const store = createAppStore();
    await store.getState().loadPreferences();
    expect(store.getState().settings.ai_consent).toBe("yes");
    await store.getState().setSetting("list_density", "compact");
    expect(await backend.getSetting("list_density")).toBe("compact");
  });

  it("ui shows and dismisses a toast", () => {
    const store = createAppStore();
    store.getState().showToast("Done");
    expect(store.getState().toast?.text).toBe("Done");
    store.getState().dismissToast();
    expect(store.getState().toast).toBeNull();
  });
});

describe("ui slice notices", () => {
  it("shows at most three, a fourth removes the first, each leaves after six seconds unless paused", async () => {
    vi.useFakeTimers();
    const store = createAppStore();
    for (const t of ["one", "two", "three", "four"]) store.getState().showToast(t);
    expect(store.getState().toasts.map((t) => t.text)).toEqual(["two", "three", "four"]);
    const paused = store.getState().toasts[0].id;
    store.getState().pauseToast(paused);
    await vi.advanceTimersByTimeAsync(6000);
    expect(store.getState().toasts.map((t) => t.text)).toEqual(["two"]);
    store.getState().resumeToast(paused);
    await vi.advanceTimersByTimeAsync(6000);
    expect(store.getState().toasts).toEqual([]);
  });
});

import { inlinePictures } from "../lib/pictures";
describe("inline pictures", () => {
  it("turn data addresses into content ids, in order", () => {
    const { html, images } = inlinePictures('<p>a<img src="data:image/png;base64,AAA="> b <img alt="x" src="data:image/jpeg;base64,BBB"></p>');
    expect(html).toBe('<p>a<img src="cid:image1.hankomail"> b <img alt="x" src="cid:image2.hankomail"></p>');
    expect(images).toEqual([{ cid: "image1.hankomail", dataUrl: "data:image/png;base64,AAA=" }, { cid: "image2.hankomail", dataUrl: "data:image/jpeg;base64,BBB" }]);
  });
});

describe("marking read on open", () => {
  const open = async (markRead: string | undefined, id: number) => {
    vi.spyOn(backend, "getMessage").mockResolvedValue({ id, unread: true } as never);
    vi.spyOn(backend, "threadMessages").mockResolvedValue([]);
    const store = createAppStore();
    const setFlags = vi.fn(async () => {});
    store.setState({ setFlags, settings: markRead ? { mark_read: markRead } : {} });
    await store.getState().openDetail(id, {} as never, []);
    return { store, setFlags };
  };

  it("marks an unread message read when it opens, by default", async () => {
    const { setFlags } = await open(undefined, 9001);
    expect(setFlags).toHaveBeenCalledWith(9001, { unread: false });
  });

  it("leaves it unread when the setting says only when marked", async () => {
    const { setFlags } = await open("manual", 9002);
    expect(setFlags).not.toHaveBeenCalled();
  });

  it("marks it after a few seconds, only if it is still open", async () => {
    vi.useFakeTimers();
    const { store, setFlags } = await open("delay", 9003);
    expect(setFlags).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(MARK_READ_DELAY_MS);
    expect(setFlags).toHaveBeenCalledWith(9003, { unread: false });
    setFlags.mockClear();
    await store.getState().openDetail(9004, {} as never, []);
    store.setState({ detail: { id: 1 } as never });
    await vi.advanceTimersByTimeAsync(MARK_READ_DELAY_MS);
    expect(setFlags).not.toHaveBeenCalled();
  });
});
