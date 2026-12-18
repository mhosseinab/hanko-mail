import { afterEach, expect, it } from "vitest";
import { backend } from "../backend";
import { createAppStore, currentFolder } from "./index";

afterEach(async () => {
  await backend.setSetting("kind_views", "off");
  await backend.setSetting("focused_inbox", "off");
});

it("keeps a focused notification in the combined inbox, its label and today's review", async () => {
  const store = createAppStore();
  await store.getState().setSetting("kind_views", "on");
  await store.getState().setSetting("focused_inbox", "on");
  const [notice] = await backend.listMessages(-15, null, 1, 0, "unread");
  expect(notice.focused).toBe(true);
  expect(await backend.listMessageIds(notice.folderId, true, "unread")).toContain(notice.id);
  store.setState({ folderId: -1, label: "Receipts", only: "unread" });
  await store.getState().reloadList(false);
  expect(store.getState().visibleMessages().map(m => m.id)).toContain(notice.id);
  expect(await store.getState().folderIds()).toContain(notice.id);
  expect(await backend.listMessageIds(-1, false, null)).not.toContain(notice.id);
  await store.getState().loadToday();
  expect(store.getState().today?.local.map(m => m.id)).toContain(notice.id);
});

it("counts unread mail across both tabs even when it also has a separate view", async () => {
  const store = createAppStore();
  const folders = await backend.listFolders();
  const unread = folders.filter(f => f.role === "inbox").reduce((n, f) => n + f.unread, 0);
  store.setState({ folders, folderId: -1, settings: { kind_views: "on", focused_inbox: "on" } });
  await store.getState().loadKindCounts();
  expect(store.getState().kindCounts?.notice).toBe(1);
  expect(currentFolder(store.getState())?.unread).toBe(unread);
});

it("restores mail immediately when separate views are turned off in an unsplit inbox", async () => {
  const store = createAppStore();
  store.setState({ folderId: -1 });
  await store.getState().setSetting("kind_views", "on");
  await store.getState().reloadList(false);
  const [notice] = await backend.listMessageIds(-15, null, "unread");
  const shown = () => store.getState().visibleMessages().map(m => m.id);
  expect(shown()).not.toContain(notice);
  await store.getState().setSetting("kind_views", "off");
  expect(shown()).toContain(notice);
});
