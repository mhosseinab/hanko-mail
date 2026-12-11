// @vitest-environment jsdom
// A Select opens the app's own menu, as the search filters do, instead of the system's list.
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import { Select } from "./Select";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const OPTIONS = [{ value: "tls", label: "TLS" }, { value: "starttls", label: "STARTTLS" }];

function mount(onChange = vi.fn()) {
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  act(() => root.render(<Select label="Security" value="tls" options={OPTIONS} onChange={onChange} />));
  return { root, onChange };
}

describe("Select", () => {
  it("shows the chosen value on a button named by its label, with no system list", () => {
    const { root } = mount();
    const button = document.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]');
    expect(button?.textContent).toContain("TLS");
    expect(button?.labels?.[0]?.textContent).toBe("Security");
    expect(document.querySelector("select")).toBeNull();
    act(() => root.unmount());
  });

  it("opens a menu of the options with the chosen one marked, and picking one reports it", () => {
    const { root, onChange } = mount();
    act(() => document.querySelector<HTMLButtonElement>('button[aria-haspopup="menu"]')!.click());
    const items = [...document.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')];
    expect(items.map((i) => i.textContent)).toEqual(["TLS", "STARTTLS"]);
    expect(items[0].getAttribute("aria-current")).toBe("true");
    act(() => items[1].click());
    expect(onChange).toHaveBeenCalledWith("starttls");
    expect(document.querySelector('[role="menu"]')).toBeNull();
    act(() => root.unmount());
  });
});
