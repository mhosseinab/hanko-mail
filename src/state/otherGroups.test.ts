// The Other tab's group headings count the inbox on screen: a slow answer for the inbox left
// behind never replaces them, so "Mark all read" marks the mail of the inbox shown.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";

const inboxA = { id: 10, accountId: 1, name: "Inbox", role: "inbox", favorite: true, unread: 0 } as never;
const inboxB = { id: 20, accountId: 2, name: "Inbox", role: "inbox", favorite: true, unread: 0 } as never;

afterEach(() => vi.restoreAllMocks());

/** listMessageIds answers for inbox A when `releaseA` is called; inbox B answers at once. */
function slowA() {
  let releaseA = () => {};
  const held = new Promise<void>((r) => (releaseA = r));
  vi.spyOn(backend, "listMessageIds").mockImplementation(async (folder, _focused, only) => {
    if (folder === 10) {
      await held;
      return only === "unread" ? [1] : [1, 2];
    }
    return only === "unread" ? [] : [7];
  });
  vi.spyOn(backend, "messageKinds").mockImplementation(async (ids) => ids.map((id) => ({ id, kind: "newsletter" as const })));
  const store = createAppStore();
  store.setState({ folders: [inboxA, inboxB], folderId: 10, tab: "other", settings: { focused_inbox: "on" }, kinds: {} });
  return { store, releaseA };
}

describe("the Other tab's groups", () => {
  it("keeps the groups of the inbox on screen when the inbox left behind answers late", async () => {
    const { store, releaseA } = slowA();
    const a = store.getState().loadOtherGroups();
    store.setState({ folderId: 20 });
    await store.getState().loadOtherGroups();
    releaseA();
    await a;
    expect(store.getState().otherGroups).toEqual({ ids: { newsletter: [7], notice: [], person: [] }, unread: [] });
  });

  it("drops the groups of the inbox left behind while the new one is read", async () => {
    vi.spyOn(backend, "messageKinds").mockImplementation(async (ids) => ids.map((id) => ({ id, kind: "newsletter" as const })));
    let releaseB = () => {};
    const held = new Promise<void>((r) => (releaseB = r));
    vi.spyOn(backend, "listMessageIds").mockImplementation(async (folder, _focused, only) => {
      if (folder === 20) await held;
      return only === "unread" ? [] : folder === 10 ? [1, 2] : [7];
    });
    const store = createAppStore();
    store.setState({ folders: [inboxA, inboxB], folderId: 10, tab: "other", settings: { focused_inbox: "on" }, kinds: {} });
    await store.getState().loadOtherGroups();
    expect(store.getState().otherGroups?.ids.newsletter).toEqual([1, 2]);
    store.setState({ folderId: 20 });
    const b = store.getState().loadOtherGroups();
    expect(store.getState().otherGroups).toBeNull();
    releaseB();
    await b;
    expect(store.getState().otherGroups?.ids.newsletter).toEqual([7]);
  });

  it("drops the groups when the Unread filter is switched on", async () => {
    vi.spyOn(backend, "messageKinds").mockImplementation(async (ids) => ids.map((id) => ({ id, kind: "newsletter" as const })));
    let release = () => {};
    const held = new Promise<void>((r) => (release = r));
    vi.spyOn(backend, "listMessageIds").mockImplementation(async (_folder, _focused, only) => (only === "unread" ? (await held, [1]) : [1, 2]));
    const store = createAppStore();
    store.setState({ folders: [inboxA], folderId: 10, tab: "other", settings: { focused_inbox: "on" }, kinds: {} });
    release();
    await store.getState().loadOtherGroups();
    store.setState({ only: "unread" });
    void store.getState().loadOtherGroups();
    expect(store.getState().otherGroups).toBeNull();
  });
});
