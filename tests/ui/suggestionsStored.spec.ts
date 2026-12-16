// Auto-Drafts (plan item 11): the suggestion written in the background waits on the message.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<boolean>; draft: { html: string } | null } } } };
const set = (page: Page, k: string, v: string) => page.evaluate(([k, v]) => (window as unknown as Win).hankomail.store.getState().setSetting(k, v), [k, v]);

async function openNina(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store);
  await set(page, "ai_preview", "off");
  await set(page, "ai_auto_drafts", "focused");
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Nina Park" }).first().click();
  return page.getByRole("region", { name: "Suggested reply" });
}

test("a stored suggestion shows on the message, and Edit opens a reply with it", async ({ page }) => {
  const card = await openNina(page);
  await expect(card.getByText(/Thanks, that works for me/)).toBeVisible();
  await card.getByRole("button", { name: "Edit" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().draft?.html ?? "")).toMatch(/that works for me/);
});

test("Discard removes the suggestion, also when the message is opened again", async ({ page }) => {
  const card = await openNina(page);
  await card.getByRole("button", { name: "Discard" }).click();
  await expect(card).toBeHidden();
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Nina Park" }).first().click();
  await expect(card).toBeHidden();
});

test("with request previews on, the setting says why it cannot be used", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-ai&theme=light");
  await expect(page.getByText("Turn off request previews to use this")).toBeVisible();
});
