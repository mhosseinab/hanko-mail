// @vitest-environment jsdom
// A popover closes when the user clicks anywhere else, including inside the mail's frame.
import { act, createRef } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import { Popover } from "./Popover";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("Popover", () => {
  it("closes when the window loses focus, as a click inside the mail's frame does", () => {
    const container = document.createElement("div");
    document.body.append(container);
    const root = createRoot(container);
    const closed = vi.fn();
    const anchor = createRef<HTMLButtonElement>();
    act(() => root.render(<><button ref={anchor}>Open</button><Popover anchor={anchor} open onClose={closed} label="Menu">Item</Popover></>));
    act(() => { window.dispatchEvent(new Event("blur")); });
    expect(closed).toHaveBeenCalled();
    act(() => root.unmount());
  });

  it("opens inside the modal window its control is in, where it can be clicked", () => {
    const container = document.createElement("div");
    document.body.append(container);
    const root = createRoot(container);
    const anchor = createRef<HTMLButtonElement>();
    act(() => root.render(<dialog open><button ref={anchor}>Open</button></dialog>));
    act(() => root.render(<dialog open><button ref={anchor}>Open</button><Popover anchor={anchor} open onClose={() => {}} label="Choices" role="menu">Item</Popover></dialog>));
    expect(document.querySelector('[role="menu"]')?.closest("dialog")).not.toBeNull();
    act(() => root.unmount());
  });
});
