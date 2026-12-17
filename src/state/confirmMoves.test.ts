// Archiving or moving several messages at once asks first, as deleting does.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { createAppStore } from "./index";

const row = (id: number): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: "Lena", fromAddress: "lena@x", to: "me", subject: `Subject ${id}`, preview: "",
  date: 1_000_000 - id, unread: true, flagged: false, pinned: false, focused: false, hasAttachment: false, categories: [], snoozedUntil: null, auth: null,
});
const inbox = { id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 0 } as never;
const receipts = { id: 12, accountId: 1, name: "Receipts", role: "custom", favorite: false, unread: 0 } as never;

afterEach(() => vi.restoreAllMocks());

function store() {
  const s = createAppStore();
  s.setState({ folders: [inbox, receipts], folderId: 10, items: [row(1), row(2), row(3)], openDetail: async () => {}, refresh: async () => {} });
  return s;
}

describe("confirm archive and move", () => {
  it("archives one message at once, without asking", async () => {
    const move = vi.spyOn(backend, "moveMessages").mockResolvedValue([]);
    const s = store();
    await s.getState().moveAsking([1], { role: "archive" });
    expect(move).toHaveBeenCalledWith([1], { role: "archive" });
    expect(s.getState().confirming).toBeNull();
  });

  it("asks before archiving several, and archives only once agreed", async () => {
    const move = vi.spyOn(backend, "moveMessages").mockResolvedValue([]);
    const s = store();
    await s.getState().moveAsking([1, 2, 3], { role: "archive" });
    expect(move).not.toHaveBeenCalled();
    expect(s.getState().confirming).toMatchObject({ title: "Archive 3 messages?", action: "Archive 3 messages" });
    s.getState().answerConfirm(true);
    await vi.waitFor(() => expect(move).toHaveBeenCalledWith([1, 2, 3], { role: "archive" }));
  });

  it("names the folder when moving several", async () => {
    const s = store();
    await s.getState().moveAsking([1, 2], { folderId: 12 });
    expect(s.getState().confirming).toMatchObject({ title: "Move 2 messages to Receipts?", action: "Move 2 messages" });
  });

  it("asks before a sender group's Archive all and Mark all read", async () => {
    const s = store();
    s.setState({ groupIds: async () => [1, 2, 3] });
    await s.getState().groupAsking("k", "archive");
    expect(s.getState().confirming).toMatchObject({ title: "Archive 3 messages from this sender?" });
    s.getState().answerConfirm(false);
    await s.getState().groupAsking("k", "read");
    expect(s.getState().confirming).toMatchObject({ title: "Mark 3 messages from this sender as read?", action: "Mark 3 as read" });
  });
});
