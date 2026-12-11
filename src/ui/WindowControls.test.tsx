// @vitest-environment jsdom
// On macOS the app keeps the system's own window buttons: the drawn dots only hold their place.
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it } from "vitest";
import { WindowControls } from "./WindowControls";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
const noop = () => {};

describe("WindowControls on macOS", () => {
  it("hides the drawn dots where the system draws its own buttons", () => {
    const container = document.createElement("div");
    act(() => createRoot(container).render(<WindowControls platform="macos" native onMinimise={noop} onMaximise={noop} onClose={noop} />));
    expect(container.firstElementChild?.className).toContain("invisible");
  });

  it("shows them in the preview", () => {
    const container = document.createElement("div");
    act(() => createRoot(container).render(<WindowControls platform="macos" onMinimise={noop} onMaximise={noop} onClose={noop} />));
    expect(container.firstElementChild?.className).not.toContain("invisible");
  });
});
