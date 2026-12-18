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

it("a drag cannot move mail removed from its label after the hover lookup", async () => {
  const store = inbox();
  store.setState({ label: "Work", items: [1,2,3].map(id => msg(id,["Work"])), kinds: {1:"notice",2:"notice",3:"notice"} });
  const s = store.getState();
  const key = drawnRows(s)[0].group!;
  vi.spyOn(backend, "listSenderIds").mockResolvedValue([1,2,3]);
  vi.spyOn(backend, "messageMetadata").mockImplementation(async ids => ids.map(id => [id,10,false,["Work"]]));
  expect(await s.groupIds(key)).toEqual([1,2,3]);
  s.patchMessage(1, { categories: [] });
  expect(s.dragIds(key)).not.toContain(1);
});

it("a changed revision during search refresh leaves a visible retry for remaining hits", async () => {
  const store = inbox();
  const mail = Array.from({length:620}, (_,i) => msg(i+1));
  store.setState({query:"is:unread"});
  let changed = false;
  vi.spyOn(backend,"search").mockImplementation(async (_q,_f,o=0) =>
    Object.assign(mail.slice(o,o+301), {revision: changed && o ? 2 : 1}));
  const s = store.getState();
  await s.reloadList(false);
  await s.loadMore();
  changed = true;
  await s.reloadList(true);
  expect(store.getState().items).toHaveLength(600);
  expect(store.getState()).toMatchObject({hasMore:true,listStatus:"pageFailed"});
  changed = false;
  await s.loadMore();
  expect(store.getState().items).toEqual(mail);
});

it("keeps recovered files through a paused discard notice and releases them on dismissal", async () => {
  const store = inbox();
  const s = store.getState();
  const remove = vi.spyOn(backend, "deleteDraft").mockResolvedValue();
  s.compose({accountId:1,id:7,attachments:["hankomail-draft://opaque/document.txt"]});
  await s.discardOpen();
  const notice = store.getState().toasts.at(-1)!;
  s.pauseToast(notice.id);
  expect(remove).toHaveBeenCalledWith(7, "discard");
  expect(remove).toHaveBeenCalledTimes(1);
  s.dismissToast(notice.id);
  expect(remove).toHaveBeenLastCalledWith(7, "expire");
});
