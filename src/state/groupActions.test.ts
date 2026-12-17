// A sender group's actions (frames 7c–7e) act on all of the sender's mail in the view, read from
// the engine, also what is not loaded yet; Undo gives all of it back.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { createAppStore } from "./index";

const row = (id: number, change: Partial<MessageSummary> = {}): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: `Sender ${id}`, fromAddress: `s${id}@x`, to: "me", subject: `Subject ${id}`, preview: "",
  date: 1_000_000 - id, unread: false, flagged: false, pinned: false, focused: false, hasAttachment: false, categories: [], snoozedUntil: null, auth: null, ...change,
});
const inbox = { id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 0 } as never;
const NEWS = "news@a.example";

afterEach(() => vi.restoreAllMocks());

// Loaded: 1 and 3 from Northstar (3 unread), 4 from someone else. Not loaded: 7 (unread) and 8 from
// Northstar, and 9, a notification from the same address, which is another group.
function other() {
  const store = createAppStore();
  const items = [row(1, { fromAddress: NEWS }), row(3, { fromAddress: NEWS, unread: true }), row(4, { fromAddress: "news@b.example" })];
  store.setState({ folders: [inbox], folderId: 10, tab: "other", settings: { focused_inbox: "on" }, items, openDetail: async () => {}, refresh: async () => {}, kinds: { 1: "newsletter", 3: "newsletter", 4: "newsletter" } });
  return store;
}
function engine() {
  const asked = vi.spyOn(backend, "listSenderIds").mockImplementation(async (_f, _focused, only, sender) => (sender !== NEWS ? [] : only === "unread" ? [3, 7, 9] : [1, 3, 7, 8, 9]));
  vi.spyOn(backend, "messageKinds").mockImplementation(async (ids) => ids.map((id) => ({ id, kind: id === 9 ? "notice" : "newsletter" })));
  return asked;
}

describe("a sender group's actions", () => {
  it("reads the group's mail in the view from the engine: the Other tab's mail of that kind", async () => {
    const asked = engine();
    expect(await other().getState().groupIds(NEWS)).toEqual([1, 3, 7, 8]);
    expect(asked).toHaveBeenCalledWith(10, false, null, NEWS);
  });

  it("marks all of the group's unread mail read, also what is not loaded, and Undo marks it unread again", async () => {
    engine();
    const many = vi.spyOn(backend, "setFlagsMany").mockResolvedValue();
    const store = other();
    await store.getState().actOnGroup(NEWS, "read");
    expect(many).toHaveBeenCalledWith([3, 7], { unread: false });
    expect(store.getState().items.find((m) => m.id === 3)?.unread).toBe(false);
    store.getState().toast?.action?.run();
    await vi.waitFor(() => expect(many).toHaveBeenLastCalledWith([3, 7], { unread: true }));
  });

  it("archives all of the group's mail, and Undo brings all of it back", async () => {
    engine();
    const move = vi.spyOn(backend, "moveMessages").mockResolvedValue([11, 12, 13, 14]);
    const undo = vi.spyOn(backend, "undoMoves").mockResolvedValue(4);
    const store = other();
    await store.getState().actOnGroup(NEWS, "archive");
    expect(move).toHaveBeenCalledWith([1, 3, 7, 8], { role: "archive" });
    expect(store.getState().items.map((m) => m.id)).toEqual([4]);
    expect(store.getState().toast?.text).toBe("4 messages archived");
    store.getState().toast?.action?.run();
    await vi.waitFor(() => expect(undo).toHaveBeenCalledWith([11, 12, 13, 14]));
  });

  it("deletes all of the group's mail", async () => {
    engine();
    const remove = vi.spyOn(backend, "deleteMessages").mockResolvedValue([21]);
    await other().getState().actOnGroup(NEWS, "delete");
    expect(remove).toHaveBeenCalledWith([1, 3, 7, 8]);
  });

  it("acts on the loaded mail when the engine cannot say", async () => {
    vi.spyOn(backend, "listSenderIds").mockRejectedValue(new Error("busy"));
    const move = vi.spyOn(backend, "moveMessages").mockResolvedValue([]);
    await other().getState().actOnGroup(NEWS, "archive");
    expect(move).toHaveBeenCalledWith([1, 3], { role: "archive" });
  });

  it("takes all of a group's mail into a Shift-click range and into Select all", async () => {
    engine();
    const store = other();
    store.setState({ messageId: 4 });
    await store.getState().selectMessage(1, "range");
    expect([...store.getState().selected].sort()).toEqual([1, 3, 4, 7, 8]);
    store.setState({ selected: [] });
    await store.getState().selectAllRows();
    expect([...store.getState().selected].sort()).toEqual([1, 3, 4, 7, 8]);
  });

  it("ticks all of a group's mail from its circle, and unticks it again", async () => {
    engine();
    const store = other();
    await store.getState().checkGroup(NEWS);
    expect([...store.getState().selected].sort()).toEqual([1, 3, 7, 8]);
    await store.getState().checkGroup(NEWS);
    expect(store.getState().selected).toEqual([]);
  });

  it("keeps the group's mail read from the engine for a drag, once the row was pointed at", async () => {
    engine();
    const store = other();
    expect(store.getState().dragIds(NEWS)).toEqual([1, 3]);
    await store.getState().groupIds(NEWS);
    expect(store.getState().dragIds(NEWS)).toEqual([1, 3, 7, 8]);
  });

  it("acts on a group of a Newsletters view with the view's own filter", async () => {
    const asked = engine();
    const store = other();
    store.setState({ folderId: -14, settings: { kind_views: "on" }, only: "flagged" });
    expect(await store.getState().groupIds(NEWS)).toEqual([1, 3, 7, 8, 9]);
    expect(asked).toHaveBeenCalledWith(-14, null, "flagged", NEWS);
  });
});
