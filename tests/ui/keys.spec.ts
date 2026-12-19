// R6-4: every shortcut of frame 31 (src/app/keymap.ts) works in the live shell.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => Record<string, unknown> } }; calls: [string, unknown[]][] };
const state = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState() as { messageId: number | null; selected: number[]; draft: { isReply?: boolean; subject: string } | null });
const calls = (page: Page, name: string) => page.evaluate((n) => (window as unknown as Win).calls.filter(([m]) => m === n).map(([, a]) => a), name);
const list = (page: Page) => page.getByRole("list", { name: "Message list" });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=shell&theme=light");
  await expect(list(page).getByText("Your monthly receipt").first()).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = [];
    const b = w.hankomail.backend;
    for (const name of ["moveMessages", "deleteMessages", "setFlags", "syncNow", "undoMoves"]) {
      const real = b[name]?.bind(b);
      if (real) b[name] = (...a: unknown[]) => (w.calls.push([name, a]), real(...a));
    }
  });
  await page.locator("body").click({ position: { x: 700, y: 900 } });
}

test("keys: the list's keys move, open and act", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await state(page)).messageId).not.toBeNull();
  const first = (await state(page)).messageId;
  await page.keyboard.press("ArrowDown");
  await expect.poll(async () => (await state(page)).messageId).not.toBe(first);
  await page.keyboard.press("ArrowUp");
  await expect.poll(async () => (await state(page)).messageId).toBe(first);
  // Opening marks the message read; count the flag calls from here.
  await page.waitForTimeout(300);
  const before = (await calls(page, "setFlags")).length;
  await page.keyboard.press("Insert");
  await expect.poll(async () => (await calls(page, "setFlags")).slice(before).some(([, f]) => (f as { flagged?: boolean }).flagged !== undefined)).toBe(true);
  await page.keyboard.press("Control+u");
  await expect.poll(async () => (await calls(page, "setFlags")).slice(before).some(([, f]) => (f as { unread?: boolean }).unread === true)).toBe(true);
  await page.keyboard.press("Control+q");
  await expect.poll(async () => (await calls(page, "setFlags")).slice(before).some(([, f]) => (f as { unread?: boolean }).unread === false)).toBe(true);
  await page.keyboard.press("Backspace");
  await expect.poll(async () => (await calls(page, "moveMessages")).length).toBe(1);
  await page.keyboard.press("Control+z");
  await expect.poll(async () => (await calls(page, "undoMoves")).length).toBe(1);
  await page.keyboard.press("Delete");
  await expect.poll(async () => (await calls(page, "deleteMessages")).length + (await calls(page, "moveMessages")).length).toBeGreaterThan(1);
  await page.keyboard.press("Control+a");
  await expect.poll(async () => (await state(page)).selected.length).toBeGreaterThan(1);
});

test("keys: writing keys open the composer", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Control+n");
  await expect.poll(async () => (await state(page)).draft?.subject).toBe("");
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { closeCompose: () => void } } } }).hankomail.store.getState().closeCompose());
  await list(page).getByRole("button", { name: /Coffee next week\?/ }).click();
  await page.locator("body").click({ position: { x: 700, y: 900 } });
  for (const [key, subject] of [["r", "Re: Coffee next week?"], ["Shift+R", "Re: Coffee next week?"], ["a", "Re: Coffee next week?"], ["Control+f", "Fw: Coffee next week?"], ["f", "Fw: Coffee next week?"]] as const) {
    await page.keyboard.press(key);
    await expect.poll(async () => (await state(page)).draft?.subject).toBe(subject);
    await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { closeCompose: () => void } } } }).hankomail.store.getState().closeCompose());
    await list(page).getByRole("button", { name: /Coffee next week\?/ }).click();
    await page.locator("body").click({ position: { x: 700, y: 900 } });
  }
});

test("keys: everywhere keys search, check mail, list the keys and close", async ({ page }) => {
  await open(page);
  const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
  await page.keyboard.press("/");
  await expect(field).toBeFocused();
  await page.locator("body").click({ position: { x: 700, y: 900 } });
  await page.keyboard.press("Control+k");
  await expect(field).toBeFocused();
  await page.locator("body").click({ position: { x: 700, y: 900 } });
  await page.keyboard.press("F5");
  await expect.poll(async () => (await calls(page, "syncNow")).length).toBe(1);
  await page.keyboard.press("?");
  const keys = page.getByRole("dialog", { name: /Keyboard shortcuts/ });
  await expect(keys).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(keys).toHaveCount(0);
});
