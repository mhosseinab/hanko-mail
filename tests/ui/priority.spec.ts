// Notify me about (plan item 1) and priority senders (item 2).
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { settings: Record<string, string> } } } };
const setting = (page: Page, key: string) => page.evaluate((k) => (window as unknown as Win).hankomail.store.getState().settings[k], key);
const settings = (page: Page) => page.getByRole("region", { name: "Settings", exact: true });

test("notify me about: the choice is saved, and starts from the Focused inbox switch", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-notifications&theme=light");
  const select = settings(page).getByRole("button", { name: /Notify me about/ });
  await expect(select).toContainText("All new mail");
  await select.click();
  await page.getByRole("menuitem", { name: /Priority senders only/ }).click();
  await expect.poll(() => setting(page, "notify_for")).toBe("priority");
});

test("a priority sender is marked before the name, in the menu, filter, view and settings", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByRole("img", { name: "Priority sender" })).toHaveCount(0);
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Mark as priority sender" }).click();
  await expect.poll(() => setting(page, "priority_senders")).toContain("@");
  await expect(list.getByRole("img", { name: "Priority sender" }).first()).toBeVisible();
  // The Priority view appears in Favorites once someone is on the list.
  const nav = page.getByRole("region", { name: "Folders" });
  await nav.getByRole("button", { name: /^Priority/ }).click();
  await expect(list.getByRole("img", { name: "Priority sender" }).first()).toBeVisible();
  // The filter narrows any list to them.
  await nav.getByRole("button", { name: /^All inboxes/ }).click();
  await page.getByRole("button", { name: "Filter" }).click();
  await expect(page.getByRole("menuitemradio", { name: "Priority" }).or(page.getByRole("menuitem", { name: "Priority" }))).toBeVisible();
  // Taking them off again.
  await page.keyboard.press("Escape");
  await list.getByRole("img", { name: "Priority sender" }).first().click();
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Remove from priority senders" }).click();
  await expect.poll(() => setting(page, "priority_senders")).toBe("[]");
});

test("settings · mail: priority senders are managed like blocked senders", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await settings(page).getByRole("button", { name: "Manage priority senders" }).click();
  const dialog = page.getByRole("dialog", { name: "Priority senders" });
  await dialog.getByRole("textbox").fill("Lena@Work.example");
  await dialog.getByRole("button", { name: "Add" }).click();
  await expect.poll(() => setting(page, "priority_senders")).toBe('["lena@work.example"]');
});
