// The common shortcuts beside frame 31's: Ctrl/⌘+R checks mail, and the app, message and Gmail-style keys.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => Record<string, unknown> & { setSetting: (k: string, v: string) => Promise<void> } } }; calls: [string, unknown[]][] };
type State = { view: string; dialog: string | null; askOpen: boolean; picker: string | null; draft: { subject: string } | null };
const state = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState() as unknown as State);
const calls = (page: Page, name: string) => page.evaluate((n) => (window as unknown as Win).calls.filter(([m]) => m === n).length, name);
const list = (page: Page) => page.getByRole("list", { name: "Message list" });
const away = (page: Page) => page.locator("body").click({ position: { x: 700, y: 900 } });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=shell&theme=light");
  await expect(list(page).getByText("Your monthly receipt").first()).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = [];
    const b = w.hankomail.backend;
    for (const name of ["syncNow", "deleteMessages", "moveMessages"]) {
      const real = b[name]?.bind(b);
      if (real) b[name] = (...a: unknown[]) => (w.calls.push([name, a]), real(...a));
    }
  });
  await away(page);
}

async function openMessage(page: Page) {
  await list(page).getByRole("button", { name: /Coffee next week\?/ }).click();
}

test("keys: Ctrl/⌘+R checks for new mail and does not reply", async ({ page }) => {
  await open(page);
  await openMessage(page);
  await page.keyboard.press("ControlOrMeta+r");
  await expect.poll(() => calls(page, "syncNow")).toBe(1);
  expect((await state(page)).draft).toBeNull();
});

test("keys: letters do not reply while typing, nor in the calendar", async ({ page }) => {
  await open(page);
  await openMessage(page);
  await page.getByRole("searchbox", { name: "Search mail or ask a question" }).click();
  await page.keyboard.press("r");
  expect((await state(page)).draft).toBeNull();
  await away(page);
  await page.keyboard.press("ControlOrMeta+2");
  await expect.poll(async () => (await state(page)).view).toBe("calendar");
  await page.keyboard.press("a");
  await page.keyboard.press("f");
  expect((await state(page)).draft).toBeNull();
  await page.keyboard.press("ControlOrMeta+1");
  await expect.poll(async () => (await state(page)).view).toBe("mail");
});

test("keys: Ctrl/⌘+, opens Settings and Ctrl/⌘+J opens and closes Ask Hanko", async ({ page }) => {
  await open(page);
  await page.evaluate(async () => {
    const s = (window as unknown as Win).hankomail.store.getState();
    await s.setSetting("ai_consent", "yes");
    await s.setSetting("ai_ask", "on");
  });
  await page.keyboard.press("ControlOrMeta+j");
  await expect.poll(async () => (await state(page)).askOpen).toBe(true);
  await page.keyboard.press("ControlOrMeta+j");
  await expect.poll(async () => (await state(page)).askOpen).toBe(false);
  await page.keyboard.press("ControlOrMeta+,");
  await expect.poll(async () => (await state(page)).dialog).toBe("settings");
});

test("keys: B opens Snooze, Ctrl/⌘+Shift+V opens Move to, and # deletes", async ({ page }) => {
  await open(page);
  await openMessage(page);
  await page.keyboard.press("b");
  await expect.poll(async () => (await state(page)).picker).toBe("snooze");
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await state(page)).picker).toBeNull();
  await list(page).getByRole("button", { name: /Coffee next week\?/ }).focus();
  await page.keyboard.press("ControlOrMeta+Shift+V");
  await expect.poll(async () => (await state(page)).picker).toBe("move");
  await page.keyboard.press("Escape");
  await list(page).getByRole("button", { name: /Coffee next week\?/ }).focus();
  await page.keyboard.press("#");
  await expect.poll(async () => (await calls(page, "deleteMessages")) + (await calls(page, "moveMessages"))).toBe(1);
});

test("keys: the list puts 'or' between a row's alternative keys", async ({ page }) => {
  await open(page);
  await page.keyboard.press("?");
  const writing = page.getByRole("dialog", { name: /Keyboard shortcuts/ }).getByRole("region", { name: "Writing" });
  await expect(writing).toContainText(/Reply all\s*ShiftR\s*or\s*A/);
  await expect(writing).toContainText(/Reply\s*R\s*Reply all/);
});

test("keys: a row of single keys has no 'or', so it fits", async ({ page }) => {
  await open(page);
  await page.keyboard.press("?");
  const calendar = page.getByRole("dialog", { name: /Keyboard shortcuts/ }).getByRole("region", { name: "In the calendar" });
  await expect(calendar).toContainText(/Next or previous period\s*JK→←/);
});
