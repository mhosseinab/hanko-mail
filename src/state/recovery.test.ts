import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { MessageSummary } from "../types";
import { createAppStore } from "./index";
import { drawnRows } from "./listOrder";

afterEach(() => vi.restoreAllMocks());
const msg = (id: number, categories: string[] = []) => ({
  id, date: 1000 - id, fromAddress: "a@example.test", accountId: 1, folderId: 10, categories,
} as MessageSummary);

function inbox() {
  const store = createAppStore();
  const folders = [{ id: 10, role: "inbox" }] as never;
  store.setState({ folders, folderId: 10, items: [msg(1), msg(2)], tab: "other", ready: true,
    kinds: { 1:"notice",2:"notice" }, settings: { focused_inbox: "on" } });
  vi.spyOn(backend, "listPinned").mockResolvedValue([]);
  return store;
}

it("paging in another kind never reassigns an existing action or drag", async () => {
  const store = inbox();
  const s = store.getState();
  const key = drawnRows(s)[0].group!;
  vi.spyOn(backend, "listSenderIds").mockResolvedValueOnce([1,2]).mockResolvedValue([1,2,3,4]);
  await s.groupIds(key);
  store.setState({items:[...s.items,msg(3),msg(4)], kinds:{...s.kinds,3:"newsletter",4:"newsletter"}});
  const news = drawnRows(store.getState())[0].group!;
  expect(news).not.toBe(key);
  expect(s.dragIds(news)).toEqual([3,4]);
  expect(await s.groupIds(key)).toEqual([1,2]);
  store.setState({label:"Different"});
  expect(s.dragIds(key)).toEqual([]);
});

it("a late label metadata failure cannot act on the former label", async () => {
  const store = inbox();
  store.setState({label:"Work"});
  const s = store.getState();
  vi.spyOn(backend, "listSenderIds").mockResolvedValue([1,2]);
  vi.spyOn(backend, "messageMetadata").mockImplementation(async () => {
    store.setState({label:"Private"});
    throw new Error("busy");
  });
  expect(await s.groupIds(drawnRows(s)[0].group!)).toEqual([]);
});

it("an unavailable kind never expands a group of people", async () => {
  const store = inbox();
  store.setState({kinds:{1:"person",2:"person"}});
  const s = store.getState();
  vi.spyOn(backend,"listSenderIds").mockResolvedValue([1,2,3,4]);
  vi.spyOn(backend,"messageKinds").mockRejectedValue(new Error("busy"));
  expect(await s.groupIds(drawnRows(s)[0].group!)).toEqual([]);
});

it("narrow All clears the hidden desktop filter", async () => {
  const store = inbox();
  store.setState({narrow:true, only:"flagged"});
  const list = vi.spyOn(backend,"listMessages").mockResolvedValue([]);
  await store.getState().reloadList(false);
  expect(list.mock.calls[0][4]).toBeNull();
  expect(store.getState().only).toBe("all");
});

it("Undo only removes labels this action added and preserves later edits", async () => {
  const store = inbox();
  store.setState({items:[msg(1),msg(2,["Work"])]});
  const cats = new Map([[1,[] as string[]],[2,["Work"]]]);
  vi.spyOn(backend,"messageMetadata").mockImplementation(async ids => ids.map(id=>[id,10,false,cats.get(id)!]));
  const save = vi.spyOn(backend,"setCategories").mockImplementation(async (id,list)=>{cats.set(id,list);});
  await store.getState().addLabel([1,2],"Work");
  cats.set(1,["Work","Private"]);
  store.getState().toast?.action?.run();
  await vi.waitFor(()=>expect(save).toHaveBeenCalledTimes(2));
  expect(cats.get(1)).toEqual(["Private"]);
  expect(cats.get(2)).toEqual(["Work"]);
});

function label() {
  const store = inbox();
  const mail = Array.from({length:52}, (_,i) => msg(i+1, i===51 ? ["Work"] : []));
  store.setState({label:"Work"});
  const list = vi.spyOn(backend,"listMessages").mockImplementation(async (_f,_t,n,o,_only,_sort,_by,peek) => mail.slice(o,o+n+Number(peek)));
  return {store,mail,list};
}

it("detects a changed prefix even if the lookahead row is unchanged", async () => {
  const {store,mail} = label();
  await store.getState().reloadList(false);
  mail.shift();
  mail.unshift(mail.pop()!);
  await store.getState().loadMore();
  expect(store.getState().items.map(m=>m.id)).toEqual([52]);
});

it("an empty label page can retry after the next page fails", async () => {
  const {store,list} = label();
  await store.getState().reloadList(false);
  list.mockRejectedValueOnce(new Error("busy"));
  await store.getState().loadMore();
  expect(store.getState().listStatus).toBe("pageFailed");
  await store.getState().loadMore();
  expect(store.getState().items.map(m=>m.id)).toEqual([52]);
});

function search() {
  const store = inbox();
  const mail = Array.from({length:301}, (_,i) => msg(i+1));
  store.setState({query:"is:unread"});
  const list = vi.spyOn(backend,"search").mockImplementation(async (_q,_f,o=0)=>mail.slice(o,o+301));
  return {store,mail,list};
}

it("removing a hit before paging cannot skip the last match", async () => {
  const {store,mail} = search();
  await store.getState().reloadList(false);
  mail.shift();
  await store.getState().loadMore();
  expect(store.getState().items).toEqual(mail);
});

it("a failed search page keeps matches and a refresh keeps loaded depth", async () => {
  const {store,mail,list} = search();
  await store.getState().reloadList(false);
  list.mockRejectedValueOnce(new Error("busy"));
  await store.getState().loadMore();
  expect(store.getState().listStatus).toBe("pageFailed");
  expect(store.getState().items).toHaveLength(300);
  await store.getState().loadMore();
  await store.getState().reloadList(true);
  expect(store.getState().items).toEqual(mail);
});

it("rebuilds the whole folder prefix on a desktop database revision change", async () => {
  const {store,mail,list} = label();
  let revision = 1;
  list.mockImplementation(async (_f,_t,n,o) => Object.assign(mail.slice(o,o+n+1),{revision}));
  await store.getState().reloadList(false);
  mail.shift();
  mail.unshift(mail.pop()!);
  revision++;
  await store.getState().loadMore();
  expect(store.getState().items.map(m => m.id)).toEqual([52]);
});

it.each(["Edit","Undo"])("%s uses the durable attachment references returned by the transaction", async action => {
  const store = inbox();
  const copy = { id: 8, accountId: 1, outboxId: 7, attachments: ["/missing"] };
  store.setState({sending:[copy as never]});
  const restored = {accountId:1,attachments:["hankomail-draft://opaque/document.txt"]};
  vi.spyOn(backend,"cancelSend").mockResolvedValue(JSON.stringify(restored));
  vi.spyOn(backend,"saveDraft").mockResolvedValue(8);
  if (action === "Undo") await store.getState().undoSend(7,copy as never);
  else await store.getState().editOutgoing(7);
  expect(store.getState().draft).toEqual({...restored,id:8});
});

it("reloading a pending Sent copy offers only a filing retry", async () => {
  const store = inbox();
  const item = {id: 7, accountId:1, filing:true};
  vi.spyOn(backend,"listAccounts").mockResolvedValue([{}] as never);
  vi.spyOn(backend,"listFolders").mockResolvedValue(store.getState().folders);
  vi.spyOn(backend,"listLabels").mockResolvedValue([]);
  vi.spyOn(backend,"listMessageIds").mockResolvedValue([]);
  vi.spyOn(backend,"listDrafts").mockResolvedValue([{id:8,accountId:1,updatedAt:1,content:'{"outboxId":7,"html":"hello"}'}]);
  vi.spyOn(backend,"listOutbox").mockResolvedValue([item as never]);
  const retry = vi.spyOn(backend,"sendNow").mockResolvedValue(true);
  store.setState({reloadList:async()=>{}});
  await store.getState().refresh();
  expect(store.getState().sending[0].html).toBe("hello");
  expect(store.getState().drafts).toEqual([]);
  await store.getState().sendNow(7);
  expect(retry).toHaveBeenCalledWith(7,true);
});

it("a stale sender selection cannot become a keyboard action after a kind change", async () => {
  const store = inbox();
  await store.getState().selectMessage(1);
  expect(store.getState().targets()).toEqual([1]);
  store.setState({ kinds: { 1:"newsletter",2:"newsletter" } });
  expect(store.getState().targets()).toEqual([]);
});

it("drag ignores unknown kinds and cached members that changed kind", async () => {
  const store = inbox();
  store.setState({ kinds:{1:"person",2:"person",3:"person"} });
  const s = store.getState();
  const key = drawnRows(s)[0].group!;
  vi.spyOn(backend,"listSenderIds").mockResolvedValue([1,2,3]);
  await s.groupIds(key);
  store.setState({kinds:{1:"person",2:"person",3:"notice"}});
  expect(s.dragIds(key)).toEqual([1,2]);
  store.setState({kinds:{1:"person"}});
  expect(s.dragIds(key)).toEqual([]);
});
