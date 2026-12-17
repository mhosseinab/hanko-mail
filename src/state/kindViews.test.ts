// Newsletters and Notifications as views of their own (frame 7): the rows a reader steps through,
// a sender's mail in the reading pane, and All inboxes counting only the mail left.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { createAppStore, currentFolder } from "./index";

const row = (id: number, change: Partial<MessageSummary> = {}): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: `Sender ${id}`, fromAddress: `s${id}@x`, to: "me", subject: `Subject ${id}`, preview: "",
  date: Math.floor(Date.now() / 1000) - id * 3600, unread: false, flagged: false, pinned: false, focused: false, hasAttachment: false, categories: [], snoozedUntil: null, auth: null, ...change,
});
const inbox = { id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 9 } as never;

afterEach(() => vi.restoreAllMocks());

describe("the Newsletters view (frame 7)", () => {
  const items = [row(1, { fromAddress: "news@a.example", unread: true }), row(2, { fromAddress: "news@a.example" }), row(3, { fromAddress: "news@a.example" }), row(4, { fromAddress: "news@b.example" })];
  function view() {
    const store = createAppStore();
    store.setState({ folders: [inbox], folderId: -14, settings: { kind_views: "on" }, items, openDetail: async () => {} });
    return store;
  }

  it("is named Newsletters, with no Focused and Other", () => {
    const folder = currentFolder(view().getState());
    expect(folder?.name).toBe("Newsletters");
    expect(folder?.role).not.toBe("inbox");
  });

  it("steps through the rows as drawn, skipping a sender's folded read mail", () =>
    expect(view().getState().visibleMessages().map((m) => m.id)).toEqual([1, 4]));

  it("lists a sender's mail in the reading pane when their row is selected", async () => {
    const store = view();
    await store.getState().selectMessage(1);
    expect(store.getState().senderGroup).toBe("news@a.example");
  });

  it("marks only the view's unread mail read from the folder menu", async () => {
    const ids = vi.spyOn(backend, "listMessageIds").mockResolvedValue([1, 7]);
    const many = vi.spyOn(backend, "setFlagsMany").mockResolvedValue();
    const all = vi.spyOn(backend, "markFolderRead").mockResolvedValue();
    const store = view();
    await store.getState().markFolderRead(currentFolder(store.getState())!);
    expect(ids).toHaveBeenCalledWith(-14, null, "unread");
    expect(many).toHaveBeenCalledWith([1, 7], { unread: false });
    expect(all).not.toHaveBeenCalled();
  });
});

describe("the views' unread counts", () => {
  it("are read only with the views on, and All inboxes leaves them out", async () => {
    vi.spyOn(backend, "listMessageIds").mockImplementation(async (id) => (id === -14 ? [1, 2, 3] : [4, 5]));
    const store = createAppStore();
    store.setState({ folders: [inbox], folderId: -1, settings: { kind_views: "off" } });
    await store.getState().loadKindCounts();
    expect(store.getState().kindCounts).toBeNull();
    expect(currentFolder(store.getState())?.unread).toBe(9);
    store.setState({ settings: { kind_views: "on" } });
    await store.getState().loadKindCounts();
    expect(store.getState().kindCounts).toEqual({ newsletter: 3, notice: 2 });
    expect(currentFolder(store.getState())?.unread).toBe(4);
  });
});
