// R2-3: the message list — long folders, the keys of plan 6.3, filters and the pinned group.
import { test, expect, type Page } from "@playwright/test";

const list = (page: Page) => page.getByRole("list", { name: "Message list" });
const row = (page: Page, text: string) => list(page).getByRole("listitem").filter({ hasText: text });
const current = (page: Page) => list(page).locator("button[aria-current]");
type Win = { hankomail: { store: { getState: () => Record<string, unknown> & { selected: number[] } }; backend: { setFlags: (id: number, f: object) => Promise<void> } } };

async function openInbox(page: Page, extra = "") {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=inbox&theme=light${extra}`);
  await expect(row(page, "Launch checklist — final review")).toBeVisible();
}

test("list: 50,000 messages keep fewer than 200 rows in the document while scrolling to the end", async ({ page }) => {
  test.setTimeout(120_000);
  await openInbox(page, "&many=50000");
  const scroller = list(page);
  for (let i = 0; i < 40; i++) {
    await scroller.evaluate((el) => (el.scrollTop = el.scrollHeight));
    await page.waitForTimeout(40);
    expect(await page.locator("[role=listitem]").count()).toBeLessThan(200);
  }
  expect(await scroller.evaluate((el) => el.scrollHeight)).toBeGreaterThan(92 * 1000);
});

test("list: up and down move, enter opens", async ({ page }) => {
  await openInbox(page);
  await page.locator("body").click({ position: { x: 900, y: 500 } });
  await page.keyboard.press("ArrowDown");
  await expect(current(page)).toContainText("Design review moved to 14:00");
  await page.keyboard.press("ArrowUp");
  await expect(current(page)).toContainText("Launch checklist — final review");
  await page.evaluate(() => ((window as unknown as Win).hankomail.store.getState().closeMessage as () => void)());
  await page.keyboard.press("Enter");
  await expect(current(page)).toContainText("Launch checklist — final review");
});

test("list: backspace archives, ctrl-z undoes, delete deletes", async ({ page }) => {
  await openInbox(page);
  await page.locator("body").click({ position: { x: 900, y: 500 } });
  await page.keyboard.press("Backspace");
  await expect(row(page, "Launch checklist — final review")).toHaveCount(0);
  await expect(current(page)).toContainText("Design review moved to 14:00");
  await page.keyboard.press("Control+z");
  await expect(row(page, "Launch checklist — final review")).toHaveCount(1);
  await page.keyboard.press("Delete");
  await expect(row(page, "Design review moved to 14:00")).toHaveCount(0);
});

test("list: insert flags, ctrl-u and ctrl-q mark unread and read", async ({ page }) => {
  await openInbox(page);
  await page.locator("body").click({ position: { x: 900, y: 500 } });
  await page.keyboard.press("Insert");
  await expect(row(page, "Launch checklist — final review").locator('[data-icon="flag"]').first()).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Control+u");
  await expect.poll(() => page.evaluate(() => ((window as unknown as Win).hankomail.store.getState().items as { id: number; unread: boolean }[]).find((m) => m.id === 1)?.unread)).toBe(true);
  await page.keyboard.press("Control+q");
  await expect.poll(() => page.evaluate(() => ((window as unknown as Win).hankomail.store.getState().items as { id: number; unread: boolean }[]).find((m) => m.id === 1)?.unread)).toBe(false);
});

test("list: ctrl-a selects all, ctrl and shift click mark", async ({ page }) => {
  await openInbox(page);
  await page.locator("body").click({ position: { x: 900, y: 500 } });
  await page.keyboard.press("Control+a");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selected.length)).toBe(24);
  await row(page, "Design review moved to 14:00").getByRole("button", { name: "Design review moved to 14:00" }).click();
  await row(page, "Release notes are approved").getByRole("button", { name: "Release notes are approved" }).click({ modifiers: ["Control"] });
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selected)).toEqual([2, 4]);
  await row(page, "Coffee next week?").getByRole("button", { name: "Coffee next week?" }).click({ modifiers: ["Shift"] });
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selected.length)).toBe(5);
});

test("list: Unread shows only unread mail", async ({ page }) => {
  await openInbox(page);
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Unread" }).click();
  await expect(list(page).getByRole("listitem").filter({ has: page.locator("button") })).toHaveCount(12);
  await expect(row(page, "Release notes are approved")).toHaveCount(0);
});

test("list: a pinned message appears under Pinned only", async ({ page }) => {
  await openInbox(page);
  await page.evaluate(async () => {
    const w = window as unknown as Win;
    await w.hankomail.backend.setFlags(4, { pinned: true });
    await (w.hankomail.store.getState().reloadList as (k: boolean) => Promise<void>)(false);
  });
  const items = list(page).getByRole("listitem");
  await expect(items.first()).toHaveText("Pinned");
  await expect(row(page, "Release notes are approved")).toHaveCount(1);
  await expect(items.nth(1)).toContainText("Release notes are approved");
});

test("list: day headings that repeat when sorted by sender are drawn without a key clash", async ({ page }) => {
  const clashes: string[] = [];
  page.on("console", (m) => {
    if (m.text().includes("same key")) clashes.push(m.text());
  });
  await openInbox(page);
  await page.evaluate(() => ((window as unknown as Win).hankomail.store.getState().setSortBy as (by: string) => void)("from"));
  const headings = () => list(page).getByRole("listitem").filter({ hasText: /^(Today|Yesterday|This week)$/ }).allTextContents();
  await expect.poll(async () => { const h = await headings(); return h.length > new Set(h).size; }).toBe(true);
  expect(clashes).toEqual([]);
});
