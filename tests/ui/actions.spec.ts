// R2-8: message actions and pickers — the right backend call, Undo, keyboard-only pickers, labels.
import { test, expect, type Page } from "@playwright/test";

type Calls = Record<string, unknown[][]>;
type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { items: { id: number; categories: string[] }[] } } }; calls: Calls };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const tool = (page: Page, name: string) => pane(page).getByRole("button", { name, exact: true });
const calls = (page: Page, name: string) => page.evaluate((n) => (window as unknown as Win).calls[n] ?? [], name);

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(pane(page).getByRole("heading", { name: "Launch checklist — final review" })).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = {};
    for (const name of ["moveMessages", "deleteMessages", "snooze", "setCategories", "createLabel", "undoMoves"]) {
      const real = w.hankomail.backend[name].bind(w.hankomail.backend);
      w.hankomail.backend[name] = (...a: unknown[]) => ((w.calls[name] ??= []).push(a), real(...a));
    }
  });
}

test("actions: archive and delete call the backend once, and Undo restores", async ({ page }) => {
  await open(page);
  await tool(page, "Archive").click();
  expect(await calls(page, "moveMessages")).toEqual([[[1], { role: "archive" }]]);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(() => calls(page, "undoMoves").then((c) => c.length)).toBe(1);
  await expect(page.getByRole("list", { name: "Message list" }).getByText("Launch checklist — final review")).toBeVisible();
  await tool(page, "Delete").click();
  await expect.poll(() => calls(page, "deleteMessages").then((c) => c.length)).toBe(1);
});

test("actions: snooze by keyboard only, focus comes back", async ({ page }) => {
  await open(page);
  await tool(page, "Snooze").focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menu", { name: "Snooze until" })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  const [[id, until]] = (await calls(page, "snooze")) as [number, number][];
  expect(id).toBe(1);
  expect(new Date(until * 1000).getHours()).toBe(8); // Tomorrow 08:00
  await expect(tool(page, "Snooze")).toBeFocused();
});

test("actions: move by keyboard only, focus comes back", async ({ page }) => {
  await open(page);
  await tool(page, "Move to").focus();
  await page.keyboard.press("Enter");
  const picker = page.getByRole("dialog", { name: "Move to" });
  await expect(picker.getByRole("textbox", { name: "Move to" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(tool(page, "Move to")).toBeFocused();
  await page.keyboard.press("Enter");
  await page.keyboard.type("arch");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  const [[ids, target]] = (await calls(page, "moveMessages")) as [number[], { folderId: number }][];
  expect(ids).toEqual([1]);
  expect(target.folderId).toBeGreaterThan(0);
  // The message has left; the pane shows the next one.
  await expect(pane(page).getByRole("heading", { name: "Design review moved to 14:00" })).toBeVisible();
});

test("actions: the row's context menu opens the move picker and escape closes it", async ({ page }) => {
  await open(page);
  await page.getByRole("list", { name: "Message list" }).getByRole("listitem").filter({ hasText: "Launch checklist" }).click({ button: "right" });
  await page.getByRole("menu", { name: "Message actions" }).getByRole("menuitem", { name: "Move to…" }).click();
  await expect(page.getByRole("dialog", { name: "Move to" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "Move to" })).toHaveCount(0);
});

test("actions: a label created in the picker appears in the navigation", async ({ page }) => {
  await open(page);
  await tool(page, "More").focus();
  await page.keyboard.press("Enter");
  await page.getByRole("menuitem", { name: "Label…" }).press("Enter");
  const picker = page.getByRole("dialog", { name: "Label as" });
  await expect(picker.getByRole("textbox", { name: "Label as" })).toBeFocused();
  await page.keyboard.type("Launch");
  await expect(picker.getByRole("menuitem", { name: /Create label “Launch”/ })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("navigation", { name: "Folders" }).getByRole("button", { name: "Launch" })).toBeVisible();
  expect((await calls(page, "createLabel"))[0][0]).toBe("Launch");
  await expect.poll(() => calls(page, "setCategories").then((c) => c.at(-1))).toEqual([1, ["Work", "Launch"]]);
  // Toggling a label keeps the picker open.
  await picker.getByRole("menuitemcheckbox", { name: "Work" }).click();
  await expect(picker).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(picker).toHaveCount(0);
});

test("actions: dragging a row onto Archive moves it", async ({ page }) => {
  await open(page);
  const row = page.getByRole("list", { name: "Message list" }).getByRole("listitem").filter({ hasText: "Release notes are approved" });
  await row.dragTo(page.getByRole("navigation", { name: "Folders" }).getByRole("button", { name: "Archive" }));
  await expect.poll(() => calls(page, "moveMessages").then((c) => c[0]?.[1])).toEqual({ role: "archive" });
});

test("actions: dragging a row onto a label adds it", async ({ page }) => {
  await open(page);
  const row = page.getByRole("list", { name: "Message list" }).getByRole("listitem").filter({ hasText: "Release notes are approved" });
  await row.dragTo(page.getByRole("navigation", { name: "Folders" }).getByRole("button", { name: "Projects" }));
  await expect.poll(() => calls(page, "setCategories").then((c) => c[0]?.[1])).toEqual(["Projects"]);
});

test("actions: the row's context menu archives it", async ({ page }) => {
  await open(page);
  await page.getByRole("list", { name: "Message list" }).getByRole("listitem").filter({ hasText: "Release notes are approved" }).click({ button: "right" });
  await page.getByRole("menu", { name: "Message actions" }).getByRole("menuitem", { name: "Archive" }).click();
  await expect.poll(() => calls(page, "moveMessages").then((c) => c.length)).toBe(1);
});

test("actions: the app's scrollbars fade while a menu floats over them, and come back after", async ({ page }) => {
  await open(page);
  const overlays = () => page.evaluate(() => document.documentElement.dataset.overlays ?? null);
  await page.getByRole("list", { name: "Message list" }).getByRole("listitem").filter({ hasText: "Launch checklist" }).click({ button: "right" });
  await expect(page.getByRole("menu", { name: "Message actions" })).toBeVisible();
  await expect.poll(overlays).toBe("1");
  const thumb = () => page.evaluate(() => getComputedStyle(document.querySelector('[aria-label="Message list"]')!, "::-webkit-scrollbar-thumb").backgroundColor);
  await expect.poll(thumb).toBe("rgba(0, 0, 0, 0)");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu", { name: "Message actions" })).toHaveCount(0);
  await expect.poll(overlays).toBeNull();
});

test("actions: a row with the focus shows its quick actions in place of the time, not over it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const item = page.getByRole("list", { name: "Message list" }).getByRole("listitem").filter({ hasText: "Your monthly receipt" });
  await item.getByRole("button", { name: "Your monthly receipt" }).focus();
  await page.mouse.move(0, 0);
  await expect(item.getByRole("button", { name: "Archive" })).toBeVisible();
  await expect(item.getByText(/^\d{1,2}:\d{2}$/)).toBeHidden();
});
