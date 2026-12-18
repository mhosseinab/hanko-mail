// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";
import { viewGroups } from "../../lib/listOrder";
import { useApp } from "../../state";
import type { MessageSummary } from "../../types";
import { MessageList } from "./MessageList";
import { VirtualRows } from "./VirtualRows";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
afterEach(() => {
  vi.unstubAllGlobals();
  useApp.setState(useApp.getInitialState(), true);
});

function mount() {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  const box = document.createElement("div");
  const root = createRoot(box);
  return { box, root, done: () => act(() => root.unmount()) };
}

it("groups senders in a single pass through the addresses", () => {
  let reads = 0;
  const items = Array.from({ length: 1000 }, (_, id) => ({
    id, date: 1_000_000, get fromAddress() {
      reads++;
      return `sender${id % 500}@example.org`;
    },
  } as MessageSummary));
  const groups = viewGroups(items, "notice", true, new Set(), new Date());
  expect(groups[0].rows).toHaveLength(500);
  expect(groups[0].rows[0].ids).toEqual([0, 500]);
  expect(reads).toBeLessThanOrEqual(items.length);
});

it("does not rebuild a list for unrelated sync progress", () => {
  const { root, box, done } = mount();
  let reads = 0;
  const message = {
    id: 1, subject: "Example", fromAddress: "sender@example.org", preview: "", pinned: false, snoozedUntil: null,
    get date() { reads++; return 1_000_000; },
  } as MessageSummary;
  useApp.setState({ folderId: -1, items: [message] });
  try {
    act(() => root.render(<MessageList />));
    expect(box.textContent).toContain("Example");
    reads = 0;
    act(() => useApp.getState().setProgress({ accountId: 1, phase: "folders", done: 1, total: 2, message: "" }));
    expect(reads).toBe(0);
    act(() => useApp.setState({ items: [{ ...message, subject: "Changed" }] }));
    expect(box.textContent).toContain("Changed");
  } finally {
    done();
  }
});

it("scrolls to the middle of a large list without reading every row height again", () => {
  const { root, box, done } = mount();
  let reads = 0;
  const items = Array.from({ length: 10000 }, (_, key) => ({
    key, get height() { reads++; return 50; }, render: () => `Row ${key}`,
  }));
  try {
    act(() => root.render(<VirtualRows items={items} label="Mail" />));
    const list = box.querySelector<HTMLDivElement>('[role="list"]')!;
    list.scrollTop = 250000;
    reads = 0;
    act(() => { list.dispatchEvent(new Event("scroll")); });
    expect(list.textContent).toContain("Row 5000");
    expect(reads).toBeLessThan(100);
  } finally {
    done();
  }
});

it("continues loading if an entire page has no messages matching the selected label", async () => {
  const { root, box, done } = mount();
  const loadMore = vi.fn(async () => { useApp.setState({ hasMore: false }); });
  useApp.setState({ folderId: -1, label: "Work", ready: true, items: [], hasMore: true, loadMore });
  try {
    await act(async () => root.render(<MessageList />));
    expect(loadMore).toHaveBeenCalledTimes(1);
    expect(box.querySelector('[role="list"]')).toBeNull();
  } finally {
    done();
  }
});

it("defers formatting offscreen group headers and children until visible", () => {
  const { root, box, done } = mount();
  let reads = 0;
  const items = Array.from({ length: 1000 }, (_, id) => ({
    id, fromAddress: `sender${id % 500}@example.org`, date: 1_000_000, preview: "", pinned: false, snoozedUntil: null,
    get subject() { reads++; return `Message ${id}`; },
  } as MessageSummary));
  useApp.setState({ folderId: -14, items, loadKinds: async () => {}, openSenders: items.map((m) => m.fromAddress) });
  try {
    act(() => root.render(<MessageList />));
    expect(box.textContent).toContain("Message 0");
    expect(reads).toBeLessThan(100);
  } finally {
    done();
  }
});
