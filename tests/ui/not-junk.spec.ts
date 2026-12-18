// A message in Junk has Not junk in its More menu that moves it back to the Inbox.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>> }; calls: unknown[][] };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const nav = (page: Page) => page.getByRole("navigation", { name: "Folders" });
const SUBJECT = "Launch checklist — final review";

test("not junk: only mail in Junk shows it, and it moves the message to the Inbox with Undo", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(pane(page).getByRole("heading", { name: SUBJECT })).toBeVisible();
  await pane(page).getByRole("button", { name: "More", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Not junk" })).toHaveCount(0);
  await page.keyboard.press("Escape");
  const account = await page.evaluate(async () => {
    const w = window as unknown as Win;
    await w.hankomail.backend.moveMessages([1], { role: "junk" });
    w.calls = [];
    const real = w.hankomail.backend.moveMessages.bind(w.hankomail.backend);
    w.hankomail.backend.moveMessages = (...a: unknown[]) => (w.calls.push(a), real(...a));
    return 0;
  });
  expect(account).toBe(0);
  for (const name of ["Personal", "Work"]) {
    await nav(page).getByRole("button", { name: new RegExp(`^${name}`) }).click();
    await nav(page).getByRole("group", { name }).getByRole("button", { name: /^Junk/ }).click();
    const row = page.getByRole("list", { name: "Message list" }).getByText(SUBJECT);
    if (await row.count()) { await row.first().click(); break; }
  }
  await expect(pane(page).getByRole("button", { name: "Not junk", exact: true })).toHaveCount(0);
  await pane(page).getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Not junk" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).calls)).toEqual([[[1], { role: "inbox" }]]);
  await expect(page.getByRole("button", { name: "Undo" })).toBeVisible();
});
