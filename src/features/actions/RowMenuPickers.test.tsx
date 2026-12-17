// @vitest-environment jsdom
// Snooze, Move to, Label and Set a deadline from a folded row's menu act on all of the sender's messages.
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import { useApp } from "../../state";
import type { MessageSummary } from "../../types";
import { MessageActions } from "./MessageActions";
import { RowMenu } from "./RowMenu";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const msg = (id: number) => ({ id, accountId: 1, folderId: 10, fromName: "News", fromAddress: "news@a.example", subject: `News ${id}`, unread: false, flagged: false, pinned: false, categories: [], snoozedUntil: null }) as unknown as MessageSummary;
const [m, m3, m5] = [msg(1), msg(3), msg(5)];

/** Opens `label` from the row menu of the folded row 1 and 3, then picks the first choice of the picker it opens. */
async function pick(label: string, choice: string, messageId: number | null, selected: number[] = messageId === null ? [] : [messageId]) {
  const spies = { snooze: vi.fn(async () => {}), setDeadline: vi.fn(async () => {}), moveMessages: vi.fn(async () => {}), setCategories: vi.fn(async () => {}) };
  useApp.setState({
    ...spies, messageId, selected, checking: false, picker: null, narrow: false, deadlines: {}, items: [m, m3, m5], pinned: [],
    accounts: [{ id: 1, name: "Work", address: "me@a.example", kind: "imap" }] as never,
    folders: [{ id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 0 }, { id: 11, accountId: 1, name: "Archive", role: "archive", favorite: false, unread: 0 }] as never,
    labels: [{ name: "Work", colour: "blue" }] as never,
    selectMessage: async (id: number) => useApp.setState({ messageId: id, selected: [id], checking: false }),
  });
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  act(() => root.render(<RowMenu m={m} ids={[1, 3]} at={{ x: 0, y: 0 }} onClose={() => {}} />));
  const item = (name: string) => [...document.querySelectorAll("[role=menuitem],[role=menuitemcheckbox]")].find((e) => e.textContent?.includes(name)) as HTMLElement;
  await act(async () => item(label).click());
  act(() => root.render(<MessageActions m={m} />));
  await act(async () => item(choice).click());
  // Moving several asks first (state/confirm.ts): agree.
  if (useApp.getState().confirming) act(() => useApp.getState().answerConfirm(true));
  act(() => root.unmount());
  container.remove();
  return spies;
}

describe("RowMenu pickers on a folded row", () => {
  for (const messageId of [null, 1]) {
    const when = messageId === null ? "" : " when its newest message is already open";
    it(`Snooze… snoozes every message of the row${when}`, async () => {
      expect((await pick("Snooze…", "Set aside", messageId)).snooze).toHaveBeenCalledWith([1, 3], expect.any(Number));
    });
    it(`Set a deadline… sets it on every message of the row${when}`, async () => {
      expect((await pick("Set a deadline…", "Tomorrow", messageId)).setDeadline).toHaveBeenCalledWith([1, 3], expect.any(Number));
    });
    it(`Move to… moves every message of the row${when}`, async () => {
      expect((await pick("Move to…", "Archive", messageId)).moveMessages).toHaveBeenCalledWith([1, 3], { folderId: 11 });
    });
    it(`Label… labels every message of the row${when}`, async () => {
      const { setCategories } = await pick("Label…", "Work", messageId);
      expect(setCategories.mock.calls).toEqual([[1, ["Work"]], [3, ["Work"]]]);
    });
  }

  it("acts on every ticked message when the row is one of several ticked", async () => {
    expect((await pick("Move to…", "Archive", null, [1, 5])).moveMessages).toHaveBeenCalledWith([1, 5], { folderId: 11 });
  });

  it("acts on the open message alone when the toolbar opens the picker", async () => {
    const spies = { moveMessages: vi.fn(async () => {}) };
    useApp.setState({ ...spies, messageId: 1, selected: [1], picker: null });
    const container = document.createElement("div");
    document.body.append(container);
    const root = createRoot(container);
    act(() => root.render(<MessageActions m={m} />));
    act(() => useApp.getState().setPicker("move"));
    const archive = [...document.querySelectorAll("[role=menuitem]")].find((e) => e.textContent?.includes("Archive") && !e.closest("[aria-label='Message actions']")) as HTMLElement;
    await act(async () => archive.click());
    expect(spies.moveMessages).toHaveBeenCalledWith([1], { folderId: 11 });
    act(() => root.unmount());
    container.remove();
  });
});
