// The keyboard, range selection and "open the next one" follow the rows as drawn; snooze and
// set aside with Undo; the Other tab's group counts and kinds.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { SET_ASIDE } from "../lib/snooze";
import type { MessageSummary } from "../types";
import { createAppStore } from "./index";

const row = (id: number, change: Partial<MessageSummary> = {}): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: `Sender ${id}`, fromAddress: `s${id}@x`, to: "me", subject: `Subject ${id}`, preview: "",
  date: 1_000_000 - id, unread: false, flagged: false, pinned: false, focused: false, hasAttachment: false, categories: [], snoozedUntil: null, auth: null, ...change,
});
const inbox = { id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 0 } as never;

afterEach(() => vi.restoreAllMocks());

function snoozed(settings: Record<string, string> = {}) {
  const store = createAppStore();
  store.setState({ folderId: -3, settings, openDetail: async () => {}, items: [row(1, { snoozedUntil: 2_000_000 }), row(2, { snoozedUntil: SET_ASIDE }), row(3, { snoozedUntil: 2_000_000 })] });
  return store;
}

describe("Snoozed", () => {
  it("steps through set-aside mail first, as the list draws it", () => {
    const store = snoozed();
    expect(store.getState().visibleMessages().map((m) => m.id)).toEqual([2, 1, 3]);
    store.setState({ messageId: 2 });
    store.getState().step(1);
    expect(store.getState().messageId).toBe(1);
  });

  it("keeps set-aside mail first when pinned mail is not kept at the top", () => {
    expect(snoozed({ pinned_top: "off" }).getState().visibleMessages().map((m) => m.id)).toEqual([2, 1, 3]);
  });

  it("keeps a message set aside there in the list, and Undo gives back its snooze time", async () => {
    const calls: [number, number | null][] = [];
    vi.spyOn(backend, "snooze").mockImplementation(async (id, until) => void calls.push([id, until]));
    const store = snoozed();
    store.setState({ messageId: 1, refresh: async () => {} });
    await store.getState().snooze([1], SET_ASIDE);
    expect(store.getState().items.find((m) => m.id === 1)?.snoozedUntil).toBe(SET_ASIDE);
    expect(store.getState().messageId).toBe(1);
    store.getState().toast?.action?.run();
    await vi.waitFor(() => expect(calls).toEqual([[1, SET_ASIDE], [1, 2_000_000]]));
  });

  it("sets nothing aside, and says nothing, when no message is open or ticked", async () => {
    const snooze = vi.spyOn(backend, "snooze").mockResolvedValue();
    const store = snoozed();
    await store.getState().snooze(store.getState().targets(), SET_ASIDE);
    expect(snooze).not.toHaveBeenCalled();
    expect(store.getState().toast).toBeNull();
  });
});

describe("the Other tab", () => {
  // 1 and 3 are newsletters from one sender (folded into one row), 2 a notification, 4 another newsletter.
  const items = [row(1, { fromAddress: "news@a.example" }), row(2, { fromAddress: "no-reply@bank.example" }), row(3, { fromAddress: "news@a.example" }), row(4, { fromAddress: "news@b.example" })];
  function other() {
    const store = createAppStore();
    store.setState({ folders: [inbox], folderId: 10, tab: "other", settings: { focused_inbox: "on" }, items, openDetail: async () => {}, kinds: { 1: "newsletter", 2: "notice", 3: "newsletter", 4: "newsletter" } });
    return store;
  }

  it("steps through the rows as drawn: newsletters, then notifications, a folded sender once", () => {
    const store = other();
    expect(store.getState().visibleMessages().map((m) => m.id)).toEqual([1, 4, 2]);
    store.setState({ messageId: 4 });
    store.getState().step(1);
    expect(store.getState().messageId).toBe(2);
  });

  it("selects a range of drawn rows, a folded row with all its messages", async () => {
    const store = other();
    store.setState({ messageId: 1 });
    await store.getState().selectMessage(4, "range");
    expect([...store.getState().selected].sort()).toEqual([1, 3, 4]);
  });

  it("ticks every message of a folded row at once", () => {
    const store = other();
    store.getState().checkMessage([1, 3]);
    expect(store.getState().selected).toEqual([1, 3]);
    store.getState().checkMessage([1, 3]);
    expect(store.getState().selected).toEqual([]);
  });

  it("puts pinned mail first, out of the kind groups", () => {
    const store = other();
    store.setState({ pinned: [row(2, { fromAddress: "no-reply@bank.example", pinned: true })], items: items.map((m) => (m.id === 2 ? { ...m, pinned: true } : m)) });
    expect(store.getState().visibleMessages().map((m) => m.id)).toEqual([2, 1, 4]);
  });

  it("counts each group over all of Other, not only the loaded page", async () => {
    vi.spyOn(backend, "listMessageIds").mockImplementation(async (_f, _focused, only) => (only === "unread" ? [3, 7] : [1, 2, 3, 4, 7, 8]));
    vi.spyOn(backend, "messageKinds").mockImplementation(async (ids) => ids.filter((id) => id !== 8).map((id) => ({ id, kind: id === 2 ? "notice" : "newsletter" })));
    const store = other();
    store.setState({ kinds: {} });
    await store.getState().loadOtherGroups();
    expect(store.getState().otherGroups).toEqual({ ids: { newsletter: [1, 3, 4, 7], notice: [2], person: [8] }, unread: [3, 7] });
  });

  it("falls back to the date list when the kinds cannot be read", async () => {
    vi.spyOn(backend, "messageKinds").mockRejectedValue(new Error("busy"));
    const store = other();
    store.setState({ kinds: {} });
    await store.getState().loadKinds([1, 2, 3, 4]);
    expect(store.getState().kindsFailed).toBe(true);
    expect(store.getState().visibleMessages().map((m) => m.id)).toEqual([1, 2, 3, 4]);
  });
});
