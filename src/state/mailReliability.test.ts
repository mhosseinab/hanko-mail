import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { createAppStore } from "./index";
import { drawnRows } from "./listOrder";

afterEach(() => vi.restoreAllMocks());

const msg = (id: number, patch: Partial<MessageSummary> = {}) => ({
  id, date: 1000 - id, fromAddress: "a@example.test", accountId: 1, folderId: 10, categories: [], ...patch,
} as MessageSummary);

function inbox() {
  const store = createAppStore();
  const folders = [{ id: 10, role: "inbox" }, { id: 15, role: "trash" }] as never;
  store.setState({ folders, folderId: 10, items: [msg(1), msg(2)], ready: true, settings: { focused_inbox: "on" } });
  return store;
}

it("warns before permanently deleting even one Trash search hit", async () => {
  const store = inbox();
  store.setState({ query: "test", items: [msg(1, { folderId: 15 })] });
  const remove = vi.spyOn(backend, "deleteMessages").mockResolvedValue([]);
  await store.getState().deleteAsking([1]);
  expect(remove).not.toHaveBeenCalled();
  expect(store.getState().confirming?.detail).toContain("for good");
});

it("never expands a confirmed sender deletion to later arrivals", async () => {
  const store = inbox();
  const remove = vi.spyOn(backend, "deleteMessages").mockResolvedValue([]);
  vi.spyOn(backend, "sweep").mockResolvedValue([1, 2, 3]);
  await store.getState().sweepAsking(1);
  store.getState().answerConfirm(true);
  await vi.waitFor(() => expect(remove).toHaveBeenCalledWith([1, 2]));
});

it("retains queued mail if Edit has no recoverable draft", async () => {
  const cancel = vi.spyOn(backend, "cancelSend").mockResolvedValue(true);
  await inbox().getState().editOutgoing(1);
  expect(cancel).not.toHaveBeenCalled();
});

it("draws every pinned message without a separate pin group", () => {
  const store = inbox();
  for (const folderId of [-2, -3, -4, -5, -6, -7, -9]) {
    store.setState({ folderId, items: [msg(1, { pinned: true, snoozedUntil: folderId === -3 ? 253402300799 : null })] });
    expect(drawnRows(store.getState()).map(r => r.message.id)).toEqual([1]);
  }
});

it("targets the second group when a sender spans two kinds", async () => {
  const store = inbox();
  store.setState({ tab: "other", items: [1,2,3,4].map(id => msg(id)), kinds: { 1:"newsletter",2:"newsletter",3:"notice",4:"notice" } });
  vi.spyOn(backend, "listSenderIds").mockResolvedValue([1,2,3,4]);
  const s = store.getState();
  expect(await s.groupIds(drawnRows(s)[1].group!)).toEqual([3,4]);
});

it("keeps sender actions inside the active label", async () => {
  const store = inbox();
  store.setState({ tab: "other", label: "Work", items: [1,2].map(id => msg(id,{categories:["Work"]})), kinds: {1:"notice",2:"notice",3:"notice"} });
  vi.spyOn(backend, "listSenderIds").mockResolvedValue([1,2,3]);
  vi.spyOn(backend, "messageMetadata").mockResolvedValue([[1,10,false,["Work"]],[2,10,false,["Work"]],[3,10,false,[]]]);
  const s = store.getState();
  expect(await s.groupIds(drawnRows(s)[0].group!)).toEqual([1,2]);
});

it("narrow All requests both inbox tabs", async () => {
  const store = inbox();
  store.setState({ narrow: true });
  const list = vi.spyOn(backend, "listMessages").mockResolvedValue([]);
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  await store.getState().reloadList(false);
  expect(list.mock.calls[0][1]).toBeNull();
});

it("a pin failure still shows the successful mail page", async () => {
  const store = inbox();
  vi.spyOn(backend, "listMessages").mockResolvedValue([msg(5)]);
  vi.spyOn(backend, "listPinned").mockRejectedValue(new Error("busy"));
  await store.getState().reloadList(false);
  expect(store.getState().items.map(m => m.id)).toEqual([5]);
});

it("adding a label preserves existing labels outside the loaded page", async () => {
  const store = inbox();
  vi.spyOn(backend, "messageMetadata").mockResolvedValue([[3,10,false,["Private"]]]);
  const save = vi.spyOn(backend, "setCategories").mockResolvedValue();
  await store.getState().addLabel([3], "Work");
  expect(save).toHaveBeenCalledWith(3, ["Private","Work"]);
});

it("keeps a label match when the preceding page shrinks", async () => {
  const store = inbox();
  const mail = Array.from({length:60}, (_,i) => msg(i+1, { categories: i===50 ? ["Work"] : [] }));
  store.setState({ label: "Work" });
  vi.spyOn(backend, "listMessages").mockImplementation(async (_f,_t,n,o,_only,_sort,_by,peek) => mail.slice(o,o+n+Number(peek)));
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  await store.getState().reloadList(false);
  mail.shift();
  await store.getState().loadMore();
  expect(store.getState().items.map(m => m.id)).toEqual([51]);
});

it("a delayed outbox read cannot revert a folder switch", async () => {
  const store = inbox();
  vi.spyOn(backend, "listAccounts").mockResolvedValue([{}] as never);
  vi.spyOn(backend, "listFolders").mockResolvedValue(store.getState().folders);
  vi.spyOn(backend, "listDrafts").mockResolvedValue([]);
  vi.spyOn(backend, "listMessageIds").mockResolvedValue([]);
  vi.spyOn(backend, "listLabels").mockResolvedValue([]);
  vi.spyOn(backend, "listOutbox").mockImplementation(async () => { store.setState({folderId:15}); return []; });
  store.setState({reloadList:async()=>{}});
  await store.getState().refresh();
  expect(store.getState().folderId).toBe(15);
});

it("confirms all physical Trash targets and keeps later arrivals out of a sweep", async () => {
  const store = inbox();
  store.setState({query:"is:unread",items:[msg(1,{folderId:15})]});
  const targets: [number,number,boolean,string[]][] = Array.from({length:20},(_,i)=>[i+1,15,true,[]]);
  vi.spyOn(backend, "messageMetadata").mockResolvedValue(targets);
  vi.spyOn(backend, "sweep").mockResolvedValue([...targets.map(t=>t[0]),21]);
  const remove = vi.spyOn(backend, "deleteMessages").mockResolvedValue([]);
  const real = backend.real;
  try {
    Object.assign(backend,{real:true});
    await store.getState().sweepAsking(1);
    expect(store.getState().confirming?.detail).toContain("20 messages will be deleted for good");
    store.getState().answerConfirm(true);
    await vi.waitFor(() => expect(remove.mock.calls[0]?.[0]).toEqual(targets.map(t=>t[0])));
  } finally { Object.assign(backend,{real}); }
});

it("loads older search results past the first 300", async () => {
  const store = inbox();
  const matches = Array.from({length:302},(_,i)=>msg(i+1));
  store.setState({query:"is:unread"});
  vi.spyOn(backend, "search").mockImplementation(async (_q,_f,o=0)=>matches.slice(o,o+301));
  await store.getState().reloadList(false);
  expect(store.getState().hasMore).toBe(true);
  await store.getState().loadMore();
  expect(store.getState().items).toEqual(matches);
  expect(store.getState().hasMore).toBe(false);
});

it("keeps a label match after refreshing a long list and losing an earlier row", async () => {
  const store = inbox();
  const mail = Array.from({length:110}, (_,i) => msg(i+1, { categories: i===100 ? ["Work"] : [] }));
  store.setState({ label: "Work" });
  vi.spyOn(backend, "listMessages").mockImplementation(async (_f,_t,n,o,_only,_sort,_by,peek) => mail.slice(o,o+n+Number(peek)));
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  await store.getState().reloadList(false);
  await store.getState().loadMore();
  await store.getState().reloadList(true);
  mail.shift();
  await store.getState().loadMore();
  expect(store.getState().items.map(m => m.id)).toEqual([101]);
});

it("never cancels queued MIME on Undo when refresh lost the editable copy", async () => {
  const store = inbox();
  const cancel = vi.spyOn(backend, "cancelSend").mockResolvedValue(false);
  const real = backend.real;
  try {
    Object.assign(backend, {real: true});
    await store.getState().undoSend(7, {accountId:1} as never);
    expect(cancel).not.toHaveBeenCalled();
  } finally { Object.assign(backend, {real}); }
});

it("discards a delayed folder snapshot superseded by a newer refresh", async () => {
  const store = inbox();
  const folders = store.getState().folders;
  store.setState({reloadList:async()=>{}});
  vi.spyOn(backend, "listAccounts").mockResolvedValue([{}] as never);
  vi.spyOn(backend, "listFolders").mockResolvedValueOnce(folders.slice(0,1)).mockResolvedValue(folders);
  vi.spyOn(backend, "listDrafts").mockResolvedValue([]);
  vi.spyOn(backend, "listMessageIds").mockResolvedValue([]);
  vi.spyOn(backend, "listLabels").mockResolvedValue([]);
  vi.spyOn(backend, "listOutbox").mockImplementationOnce(async () => {
    await store.getState().refresh();
    store.setState({folderId:15});
    return [];
  }).mockResolvedValue([]);
  await store.getState().refresh();
  expect(store.getState().folderId).toBe(15);
  expect(store.getState().folders).toEqual(folders);
});
