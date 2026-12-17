// @vitest-environment jsdom
// A dialog's header with its icon and close button; a list group's heading with a count and action.
import { act, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import { DialogHeader } from "./DialogHeader";
import { GroupLabel } from "./GroupLabel";
import { ListHeader } from "./ListHeader";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function render(node: ReactNode) {
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  act(() => root.render(node));
  return { container, done: () => act(() => root.unmount()) };
}

describe("DialogHeader", () => {
  it("shows the title with its icon, and closes from its button", () => {
    const onClose = vi.fn();
    const { container, done } = render(<DialogHeader title="Send to Notion" icon="webhook" tile onClose={onClose} />);
    expect(container.querySelector("h2")?.textContent).toBe("Send to Notion");
    expect(container.querySelector('[data-icon="webhook"]')).not.toBeNull();
    act(() => container.querySelector<HTMLButtonElement>('button[aria-label="Close"]')!.click());
    expect(onClose).toHaveBeenCalled();
    done();
  });
});

describe("GroupLabel", () => {
  it("shows a count after the label and runs its action", () => {
    const onClick = vi.fn();
    const { container, done } = render(<GroupLabel label="Newsletters" icon="news" count={4} action={{ label: "Mark all read", onClick }} />);
    expect(container.textContent).toContain("4");
    act(() => [...container.querySelectorAll("button")].find((b) => b.textContent === "Mark all read")!.click());
    expect(onClick).toHaveBeenCalled();
    done();
  });
});

describe("ListHeader", () => {
  it("names a view without tabs after select-all, and keeps the name for screen readers only otherwise", () => {
    const shown = render(<ListHeader title="Newsletters" showTitle filters={[]} filter="" onFilter={() => {}} />);
    expect(shown.container.querySelector("h2")?.className).not.toContain("sr-only");
    expect(shown.container.querySelector("h2")?.textContent).toBe("Newsletters");
    shown.done();
    const hidden = render(<ListHeader title="All inboxes" filters={[]} filter="" onFilter={() => {}} />);
    expect(hidden.container.querySelector("h2")?.className).toContain("sr-only");
    hidden.done();
  });
});
