// Deleting several messages at once asks first, naming how many and what happens to them.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { createAppStore } from "./index";

const row = (id: number, fromAddress = `s${id}@x`): MessageSummary => ({
  id, accountId: 1, folderId: 10, folderName: "Inbox", accountAddress: "a@b", fromName: "Lena", fromAddress, to: "me", subject: `Subject ${id}`, preview: "",
  date: 1_000_000 - id, unread: false, flagged: false, pinned: false, focused: false, hasAttachment: false, categories: [], snoozedUntil: null, auth: null,
});
const inbox = { id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 0 } as never;
const trash = { id: 15, accountId: 1, name: "Trash", role: "trash", favorite: false, unread: 0 } as never;

afterEach(() => vi.restoreAllMocks());

function store(folderId = 10) {
  const s = createAppStore();
  s.setState({ folders: [inbox, trash], folderId, items: [row(1, "lena@x"), row(2, "lena@x"), row(3)], openDetail: async () => {}, refresh: async () => {} });
  return s;
}

describe("confirm", () => {
  it("deletes one message at once, without asking", async () => {
    const remove = vi.spyOn(backend, "deleteMessages").mockResolvedValue([1]);
    const s = store();
    await s.getState().deleteAsking([1]);
    expect(remove).toHaveBeenCalledWith([1]);
    expect(s.getState().confirming).toBeNull();
  });

  it("asks before deleting several, names how many, and deletes only once agreed", async () => {
    const remove = vi.spyOn(backend, "deleteMessages").mockResolvedValue([1, 2, 3]);
    const s = store();
    await s.getState().deleteAsking([1, 2, 3]);
    expect(remove).not.toHaveBeenCalled();
    expect(s.getState().confirming).toMatchObject({ title: "Delete 3 messages?", action: "Delete 3 messages" });
    expect(s.getState().confirming?.detail).toContain("Trash");
    s.getState().answerConfirm(true);
    await vi.waitFor(() => expect(remove).toHaveBeenCalledWith([1, 2, 3]));
    expect(s.getState().confirming).toBeNull();
  });

  it("keeps the mail when the question is turned down", async () => {
    const remove = vi.spyOn(backend, "deleteMessages").mockResolvedValue([]);
    const s = store();
    await s.getState().deleteAsking([1, 2]);
    s.getState().answerConfirm(false);
    expect(s.getState().confirming).toBeNull();
    expect(remove).not.toHaveBeenCalled();
  });

  it("says the mail is gone for good when it is already in Trash", async () => {
    const s = store(15);
    await s.getState().deleteAsking([1, 2]);
    expect(s.getState().confirming?.detail).toContain("for good");
  });

  it("asks before deleting all of a sender's mail, counting it", async () => {
    const sweep = vi.spyOn(backend, "sweep").mockResolvedValue([1, 2]);
    const s = store();
    await s.getState().sweepAsking(1);
    expect(sweep).not.toHaveBeenCalled();
    expect(s.getState().confirming).toMatchObject({ title: "Delete 2 messages from Lena?" });
    s.getState().answerConfirm(true);
    await vi.waitFor(() => expect(sweep).toHaveBeenCalledWith(1));
  });
});
