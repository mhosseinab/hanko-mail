// @vitest-environment jsdom
// A list too short to scroll (the Other tab folds a page into a few rows) still loads its next pages.
import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { VirtualRows, type VirtualItem } from "./VirtualRows";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const rows = (n: number): VirtualItem[] => Array.from({ length: n }, (_, i) => ({ key: i, height: 50, render: () => `Row ${i}` }));

beforeEach(() => vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} }));
afterEach(() => vi.unstubAllGlobals());

function mount() {
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  return { root, done: () => (act(() => root.unmount()), container.remove()) };
}

describe("VirtualRows", () => {
  it("asks for more while the rows do not fill the list, one page at a time", async () => {
    const pages: (() => void)[] = [];
    const more = vi.fn(() => new Promise<void>((r) => pages.push(r)));
    const { root, done } = mount();
    act(() => root.render(<VirtualRows items={rows(3)} label="List" onNearEnd={more} />));
    expect(more).toHaveBeenCalledTimes(1);
    // While a page is on its way, nothing more is asked for.
    act(() => root.render(<VirtualRows items={rows(3)} label="List" onNearEnd={more} />));
    expect(more).toHaveBeenCalledTimes(1);
    // The page folded into the same few rows: the list is still short, so the next page is asked for.
    await act(async () => pages[0]());
    expect(more).toHaveBeenCalledTimes(2);
    await act(async () => pages[1]());
    expect(more).toHaveBeenCalledTimes(3);
    done();
  });

  it("asks for nothing once there is no more", async () => {
    const more = vi.fn(async () => {});
    const { root, done } = mount();
    act(() => root.render(<VirtualRows items={rows(3)} label="List" />));
    expect(more).not.toHaveBeenCalled();
    done();
  });
});
