// The Other tab of frame 7b: the keyboard skips the folded line, and a sender's row lists their
// mail in the reading pane without reading any of it.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { createAppStore } from "./index";

const row = (id: number, change: Partial<MessageSummary> = {}): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: `Sender ${id}`, fromAddress: `s${id}@x`, to: "me", subject: `Subject ${id}`, preview: "",
  date: 1_000_000 - id, unread: false, flagged: false, pinned: false, focused: false, hasAttachment: false, categories: [], snoozedUntil: null, auth: null, ...change,
});
const inbox = { id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 0 } as never;

afterEach(() => vi.restoreAllMocks());

describe("the Other tab's sender rows (frame 7b)", () => {
  const items = [row(1, { fromAddress: "news@a.example" }), row(2, { fromAddress: "no-reply@bank.example" }), row(3, { fromAddress: "news@a.example" }), row(4, { fromAddress: "news@b.example" })];
  function other() {
    const store = createAppStore();
    store.setState({ folders: [inbox], folderId: 10, tab: "other", settings: { focused_inbox: "on" }, items, openDetail: async () => {}, kinds: { 1: "newsletter", 2: "notice", 3: "newsletter", 4: "newsletter" } });
    return store;
  }

  it("steps through every unread message, skipping the folded line of read mail", () => {
    const store = other();
    store.setState({ items: [row(1, { fromAddress: "news@a.example", unread: true }), row(3, { fromAddress: "news@a.example", unread: true }), row(5, { fromAddress: "news@a.example" }), row(4, { fromAddress: "news@b.example" })], kinds: { 1: "newsletter", 3: "newsletter", 4: "newsletter", 5: "newsletter" } });
    expect(store.getState().visibleMessages().map((m) => m.id)).toEqual([1, 3, 4]);
  });

  it("shows a sender's mail in the reading pane, without opening or reading any, when their row is selected", async () => {
    const opened: number[] = [];
    const store = other();
    store.setState({ openDetail: async (id: number) => void opened.push(id) });
    await store.getState().selectMessage(1);
    expect(store.getState().senderGroup).toBe("news@a.example");
    expect(store.getState().messageId).toBe(1);
    expect(opened).toEqual([]);
    await store.getState().selectMessage(3, "message");
    expect(store.getState().senderGroup).toBeNull();
    expect(opened).toEqual([3]);
    await store.getState().selectMessage(4);
    expect(opened).toEqual([3, 4]);
  });

  it("unsubscribes from the sender listed in the reading pane, with no message open", async () => {
    const asked = vi.spyOn(backend, "unsubscribe").mockResolvedValue("posted");
    const store = other();
    await store.getState().unsubscribe({ id: 3, fromName: "Northstar Updates" });
    expect(asked).toHaveBeenCalledWith(3);
    expect(store.getState().toast?.text).toBe("Unsubscribe request sent to Northstar Updates.");
  });
});
