// @vitest-environment jsdom
// R1-2 AC2: a disabled Button does not fire.
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import { Button } from "./Button";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("Button", () => {
  it("does not fire when disabled, and fires when not", () => {
    const container = document.createElement("div");
    const root = createRoot(container);
    const fired = vi.fn();
    act(() => root.render(<Button disabled onClick={fired}>Send</Button>));
    act(() => container.querySelector("button")!.click());
    expect(fired).not.toHaveBeenCalled();
    act(() => root.render(<Button onClick={fired}>Send</Button>));
    act(() => container.querySelector("button")!.click());
    expect(fired).toHaveBeenCalledTimes(1);
  });
});
