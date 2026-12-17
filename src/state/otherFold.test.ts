// Sender groups on the Other tab (frames 7c–7f): a group is one row until opened; opened, the
// keyboard walks into its messages, Left goes back to the header and closes it, Right opens it;
// the header lists the sender's mail in the reading pane without reading any.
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

describe("the Other tab's sender groups (frames 7c–7f)", () => {
  const items = [row(1, { fromAddress: "news@a.example" }), row(2, { fromAddress: "no-reply@bank.example" }), row(3, { fromAddress: "news@a.example" }), row(4, { fromAddress: "news@b.example" })];
  function other() {
    const store = createAppStore();
    store.setState({ folders: [inbox], folderId: 10, tab: "other", settings: { focused_inbox: "on" }, items, openDetail: async () => {}, kinds: { 1: "newsletter", 2: "notice", 3: "newsletter", 4: "newsletter" } });
    return store;
  }
  const drawn = (store: ReturnType<typeof other>) => store.getState().visibleMessages().map((m) => m.id);

  it("keeps unread mail inside its sender's group: a closed group is one row", () => {
    const store = other();
    store.setState({ items: [row(1, { fromAddress: "news@a.example", unread: true }), row(3, { fromAddress: "news@a.example", unread: true }), row(5, { fromAddress: "news@a.example" }), row(4, { fromAddress: "news@b.example" })], kinds: { 1: "newsletter", 3: "newsletter", 4: "newsletter", 5: "newsletter" } });
    expect(drawn(store)).toEqual([1, 4]);
  });

  it("walks into an open group's messages with the arrow keys, and back to its header with Left", async () => {
    const store = other();
    await store.getState().selectMessage(1);
    store.getState().foldGroup(true);
    expect(drawn(store)).toEqual([1, 1, 3, 4, 2]);
    store.getState().step(1);
    expect([store.getState().messageId, store.getState().senderGroup]).toEqual([1, null]);
    store.getState().step(1);
    expect([store.getState().messageId, store.getState().senderGroup]).toEqual([3, null]);
    store.getState().foldGroup(false);
    await vi.waitFor(() => expect([store.getState().messageId, store.getState().senderGroup]).toEqual([1, "news@a.example"]));
    store.getState().foldGroup(false);
    expect(drawn(store)).toEqual([1, 4, 2]);
    store.getState().step(1);
    expect(store.getState().messageId).toBe(4);
  });

  it("shows the sender's mail in the reading pane from the header, and opens a message from its own row", async () => {
    const opened: number[] = [];
    const store = other();
    store.setState({ openDetail: async (id: number) => void opened.push(id) });
    await store.getState().selectMessage(1);
    expect(store.getState().senderGroup).toBe("news@a.example");
    expect(opened).toEqual([]);
    await store.getState().selectMessage(3, "message");
    expect(store.getState().senderGroup).toBeNull();
    expect(opened).toEqual([3]);
    await store.getState().selectMessage(4);
    expect(opened).toEqual([3, 4]);
  });

  it("shows the newest five and every unread message of a long group until Show all", () => {
    const store = other();
    const long = Array.from({ length: 9 }, (_, i) => row(20 + i, { fromAddress: "news@a.example", unread: i === 7 }));
    store.setState({ items: long, kinds: Object.fromEntries(long.map((m) => [m.id, "newsletter"])), openSenders: ["news@a.example"] });
    expect(drawn(store)).toEqual([20, 20, 21, 22, 23, 24, 27]);
    store.getState().showAll("news@a.example");
    expect(drawn(store)).toEqual([20, ...long.map((m) => m.id)]);
  });

  it("unsubscribes from the sender listed in the reading pane, with no message open", async () => {
    const asked = vi.spyOn(backend, "unsubscribe").mockResolvedValue("posted");
    const store = other();
    await store.getState().unsubscribe({ id: 3, fromName: "Northstar Updates" });
    expect(asked).toHaveBeenCalledWith(3);
    expect(store.getState().toast?.text).toBe("Unsubscribe request sent to Northstar Updates.");
  });
});
