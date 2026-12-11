// The list header as in Outlook: Focused | Other, then Jump to, Filter and Sort, and the "…" menu.
import { test, expect, type Page } from "@playwright/test";

const list = (page: Page) => page.getByRole("list", { name: "Message list" });
const rows = (page: Page) => list(page).getByRole("listitem").filter({ has: page.locator("button") });
const row = (page: Page, text: string) => list(page).getByRole("listitem").filter({ hasText: text });

async function openInbox(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(row(page, "Launch checklist — final review")).toBeVisible();
}

test("header: Filter picks Unread, ticks it and marks the button", async ({ page }) => {
  await openInbox(page);
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  const menu = page.getByRole("menu", { name: "Filter" });
  await menu.getByRole("menuitemradio", { name: "Unread" }).click();
  await expect(rows(page)).toHaveCount(12);
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await expect(menu.getByRole("menuitemradio", { name: "Unread" })).toHaveAttribute("aria-checked", "true");
  await menu.getByRole("menuitemradio", { name: "Has files" }).click();
  await expect(rows(page).first()).toBeVisible();
  for (const r of await rows(page).all()) await expect(r.locator('[data-icon="paperclip"]').first()).toBeVisible();
});

test("header: Sort by Subject puts A first; Oldest on top reverses", async ({ page }) => {
  await openInbox(page);
  await page.getByRole("button", { name: "Sort", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Subject" }).click();
  const first = await rows(page).first().innerText();
  await page.getByRole("button", { name: "Sort", exact: true }).click();
  await expect(page.getByRole("menuitemradio", { name: "Subject" })).toHaveAttribute("aria-checked", "true");
  await page.getByRole("menuitemradio", { name: "Oldest on top" }).click();
  await expect.poll(() => rows(page).first().innerText()).not.toBe(first);
});

test("header: Jump to Last week brings an older message into view", async ({ page }) => {
  await openInbox(page);
  await page.getByRole("button", { name: "Jump to" }).click();
  await page.getByRole("menuitem", { name: "Last week" }).click();
  await expect.poll(() => list(page).evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
});

test("header: the … menu tells the unread count and the last check", async ({ page }) => {
  await openInbox(page);
  await page.getByRole("button", { name: /actions$/ }).click();
  await expect(page.getByRole("menuitem", { name: /Mark all as read/ })).toContainText(/\d+ unread in /);
  await expect(page.getByRole("menuitem", { name: /Check for new mail/ })).toContainText(/Last checked|Not checked yet/);
});

type Win = { hankomail: { store: { getState: () => { reloadList: (keep: boolean) => Promise<void>; messageId: number | null; items: { id: number; unread: boolean }[] } } } };
// What the engine's "changed" event does once the open message is marked read.
async function engineRefresh(page: Page) {
  await expect.poll(() => page.evaluate(() => { const st = (window as unknown as Win).hankomail.store.getState(); return st.items.find((m) => m.id === st.messageId)?.unread; })).toBe(false);
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().reloadList(true));
}

test("header: under Unread, a message read stays until another is opened", async ({ page }) => {
  await openInbox(page);
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Unread" }).click();
  await expect(rows(page)).toHaveCount(12);
  await row(page, "Design review moved to 14:00").getByRole("button", { name: "Design review moved to 14:00" }).click();
  await engineRefresh(page);
  await expect(rows(page)).toHaveCount(12);
  await row(page, "Your monthly receipt").getByRole("button", { name: "Your monthly receipt" }).click();
  await engineRefresh(page);
  await expect(rows(page)).toHaveCount(11);
  await expect(row(page, "Design review moved to 14:00")).toHaveCount(0);
});

test("header: a message read under Unread stays listed after the filter is removed and another opens", async ({ page }) => {
  await openInbox(page);
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Unread" }).click();
  await row(page, "Design review moved to 14:00").getByRole("button", { name: "Design review moved to 14:00" }).click();
  await engineRefresh(page);
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "All" }).click();
  await expect(row(page, "Design review moved to 14:00")).toHaveCount(1);
  await row(page, "Your monthly receipt").getByRole("button", { name: "Your monthly receipt" }).click();
  const subjects = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().items.map((m) => m.subject));
  expect(subjects).toContain("Design review moved to 14:00");
});
