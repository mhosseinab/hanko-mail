// @vitest-environment jsdom
// The shared primitives as the design draws them: menu items with a tick and a hint line, a select
// with icons and descriptions, a mail row with an icon for its time, a group heading with a count.
import { act, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import { MailRow } from "./MailRow";
import { MenuItem, MenuSection } from "./Menu";
import { Select } from "./Select";
import { IconTile } from "./IconTile";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function render(node: ReactNode) {
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  act(() => root.render(node));
  return { container, done: () => act(() => root.unmount()) };
}

describe("MenuItem", () => {
  it("ticks the selected item on the right", () => {
    const { container, done } = render(<MenuItem label="In 3 days" icon="bell" hint="Mon 08:00" selected onSelect={vi.fn()} />);
    const item = container.querySelector('[role="menuitem"]')!;
    expect(item.getAttribute("aria-current")).toBe("true");
    expect(item.lastElementChild?.getAttribute("data-icon")).toBe("check");
    done();
  });

  it("leaves the tick off an item that is not chosen", () => {
    const { container, done } = render(<MenuItem label="In 1 day" hint="Fri 08:00" onSelect={vi.fn()} />);
    expect(container.querySelector('[data-icon="check"]')).toBeNull();
    done();
  });

  it("names a section with a heading over its items", () => {
    const { container, done } = render(<MenuSection title="Remind me if no reply"><MenuItem label="In 1 day" onSelect={vi.fn()} /></MenuSection>);
    const group = container.querySelector('[role="group"]')!;
    expect(group.getAttribute("aria-label")).toBe("Remind me if no reply");
    expect(group.textContent).toContain("Remind me if no reply");
    done();
  });
});

describe("Select with icons and descriptions", () => {
  it("shows each option's icon and second line, and ticks the chosen one", () => {
    const options = [
      { value: "all", label: "All new mail", icon: "mail" as const, description: "Every message that arrives in an inbox" },
      { value: "focused", label: "Focused mail only", icon: "inbox" as const, description: "People, not newsletters or notices" },
    ];
    const { done } = render(<Select label="Notify me about" hideLabel value="focused" options={options} onChange={vi.fn()} />);
    act(() => document.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]')!.click());
    const items = [...document.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')];
    expect(items[0].querySelector('[data-icon="mail"]')).not.toBeNull();
    expect(items[0].textContent).toContain("Every message that arrives in an inbox");
    expect(items[1].querySelector('[data-icon="check"]')).not.toBeNull();
    expect(items[0].querySelector('[data-icon="check"]')).toBeNull();
    done();
  });
});

describe("MailRow", () => {
  it("draws an icon in place of the time when given one", () => {
    const { container, done } = render(
      <MailRow sender="Lena Meyer" initials="LM" time="10:24" timeIcon={{ icon: "box", label: "Set aside" }} subject="Launch checklist" snippet="Could you review" state="read" onClick={vi.fn()} />,
    );
    expect(container.querySelector('[role="img"][aria-label="Set aside"] [data-icon="box"]')).not.toBeNull();
    expect(container.textContent).not.toContain("10:24");
    done();
  });
});

describe("IconTile", () => {
  it("comes in a small size for a dialog's title", () => {
    const { container, done } = render(<IconTile icon="webhook" size="small" />);
    expect(container.querySelector('[data-icon="webhook"]')).not.toBeNull();
    done();
  });
});

describe("MenuItem that opens a submenu", () => {
  it("ends in a chevron, says it has a menu, and is shown active while open", () => {
    const { container, done } = render(<MenuItem label="Set a deadline" icon="hourglass" submenu="open" onSelect={vi.fn()} />);
    const item = container.querySelector('[role="menuitem"]')!;
    expect(item.getAttribute("aria-haspopup")).toBe("menu");
    expect(item.getAttribute("aria-expanded")).toBe("true");
    expect(item.getAttribute("aria-label")).toBe("Set a deadline…");
    expect(item.querySelector('[data-icon="chevron-right"]')).not.toBeNull();
    expect(item.className).toContain("bg-selected");
    done();
  });
});
