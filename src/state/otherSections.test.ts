// The Other tab's Newsletters and Notifications sections: closed to their heading, or not drawn at
// all with "Sort Other into Newsletters and Notifications" off; and the settings that say so load.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { createAppStore } from "./index";

const row = (id: number, fromAddress: string): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: `Sender ${id}`, fromAddress, to: "me", subject: `Subject ${id}`, preview: "",
  date: 1_000_000 - id, unread: false, flagged: false, pinned: false, focused: false, hasAttachment: false, categories: [], snoozedUntil: null, auth: null,
});
const inbox = { id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 0 } as never;
const items = [row(1, "no-reply@bank.example"), row(2, "news@a.example"), row(3, "lena@c.example")];

afterEach(() => vi.restoreAllMocks());

function other(settings: Record<string, string> = {}) {
  const store = createAppStore();
  vi.spyOn(backend, "setSetting").mockResolvedValue(undefined as never);
  store.setState({ folders: [inbox], folderId: 10, tab: "other", settings: { focused_inbox: "on", ...settings }, items, openDetail: async () => {}, kinds: { 1: "notice", 2: "newsletter", 3: "person" } });
  return store;
}

describe("Other tab sections", () => {
  it("closes Newsletters to its heading, so the keyboard skips to Notifications", async () => {
    const store = other();
    await store.getState().toggleKindSection("newsletter");
    expect(store.getState().settings.closed_kinds).toBe("newsletter");
    expect(store.getState().visibleMessages().map((m) => m.id)).toEqual([1, 3]);
    await store.getState().toggleKindSection("newsletter");
    expect(store.getState().visibleMessages().map((m) => m.id)).toEqual([2, 1, 3]);
  });

  it("lists Other by date, without sections, when sorting by kind is off", () => {
    const store = other({ other_kinds: "off", closed_kinds: "newsletter" });
    expect(store.getState().visibleMessages().map((m) => m.id)).toEqual([1, 2, 3]);
  });

  it("loads the views, sorting and closed sections settings", async () => {
    const asked: string[] = [];
    vi.spyOn(backend, "getSetting").mockImplementation(async (k) => (asked.push(k), null));
    await createAppStore().getState().loadPreferences().catch(() => {});
    expect(asked).toEqual(expect.arrayContaining(["kind_views", "other_kinds", "closed_kinds"]));
  });
});
