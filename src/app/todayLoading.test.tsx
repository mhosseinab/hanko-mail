// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { useApp } from "../state";
import { dayKey } from "../lib/dayPlan";
import { TodayPage } from "../features/today/TodayPage";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
afterEach(() => {
  vi.restoreAllMocks();
  useApp.setState(useApp.getInitialState(), true);
});

it("shows saved tasks and the page layout immediately, then fills the calendar independently of mail", async () => {
  const box = document.createElement("div");
  const root = createRoot(box);
  const task = { id: "local", title: "Check the forecast", day: dayKey(new Date()), done: false };
  useApp.setState({ settings: { today_plan: JSON.stringify({ actions: {}, tasks: [task] }) } });
  let mail!: () => void, calendar!: () => void;
  vi.spyOn(backend, "listMessageIds").mockImplementation(async id => id === -1
    ? new Promise<number[]>(resolve => { mail = () => resolve([]); }) : []);
  vi.spyOn(backend, "listMessages").mockResolvedValue([]);
  vi.spyOn(backend, "listEvents").mockImplementation(() => new Promise(resolve => { calendar = () => resolve([]); }));
  try {
    await act(async () => root.render(<TodayPage />));
    expect(box.textContent).toContain(task.title);
    for (const title of ["Your plan for today", "Next up", "Your day", "Your move", "Their move", "The quiet pile"])
      expect(box.textContent).toContain(title);
    expect(box.querySelector('[role="status"]')?.textContent).toMatch(/Checking/);
    expect(box.textContent).not.toMatch(/No remaining calendar events|No more requests|caught up|Capacity unavailable/);
    await act(async () => calendar());
    expect(box.textContent).toContain("No remaining calendar events");
    expect(box.textContent).not.toContain("No more requests");
    await act(async () => mail());
    expect(box.textContent).toContain("No more requests");
    expect(box.querySelector('[role="status"]')).toBeNull();
  } finally {
    await act(async () => root.unmount());
  }
});
