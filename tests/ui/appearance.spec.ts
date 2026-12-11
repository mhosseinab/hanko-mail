// R5-3: Settings · Mail and Appearance — each control writes its setting and the window follows.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { settings: Record<string, string>; setDialog: (d: null) => void } } } };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });
const setting = (page: Page, key: string) => page.evaluate((k) => (window as unknown as Win).hankomail.store.getState().settings[k], key);
const back = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setDialog(null));

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  await expect(settings(page).getByRole("heading", { level: 1 })).toBeVisible();
}

test("appearance: the theme applies at once", async ({ page }) => {
  await open(page, "settings-appearance");
  await settings(page).getByRole("radio", { name: /^Dark/ }).click();
  await expect.poll(() => setting(page, "theme")).toBe("dark");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await settings(page).getByRole("radio", { name: /^Light/ }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "light");
});

test("appearance: density and the reading pane change the window", async ({ page }) => {
  await open(page, "settings-appearance");
  await settings(page).getByRole("button", { name: "Message list density" }).click();
  await page.getByRole("menuitem", { name: "Compact", exact: true }).click();
  await settings(page).getByRole("button", { name: "Reading pane" }).click();
  await page.getByRole("menuitem", { name: "Below the list", exact: true }).click();
  await expect.poll(() => setting(page, "list_density")).toBe("compact");
  await expect.poll(() => setting(page, "reading_pane")).toBe("below");
  await back(page);
  const row = page.getByRole("list", { name: "Message list" }).getByRole("listitem").filter({ hasText: "Launch checklist" }).first();
  await expect(row).toBeVisible();
  expect((await row.boundingBox())!.height).toBeLessThan(70);
  await row.getByRole("button").first().click();
  // Below: the reading pane is under the list, so it starts lower than the list.
  const list = (await page.getByRole("region", { name: "Messages" }).boundingBox())!;
  const reading = (await page.getByRole("region", { name: "Reading" }).boundingBox())!;
  expect(reading.y).toBeGreaterThan(list.y + 100);
});

test("appearance: text size scales the window", async ({ page }) => {
  await open(page, "settings-appearance");
  await settings(page).getByRole("button", { name: "Text size" }).click();
  await page.getByRole("menuitem", { name: "18", exact: true }).click();
  await expect.poll(() => setting(page, "text_size")).toBe("18");
  await expect.poll(() => page.evaluate(() => getComputedStyle(document.documentElement).fontSize)).toBe("19.2px");
});

test("mail: Focused and Other adds the filters", async ({ page }) => {
  await open(page, "settings-mail");
  await settings(page).getByRole("switch", { name: "Split the inbox into Focused and Other" }).click();
  await expect.poll(() => setting(page, "focused_inbox")).toBe("on");
  await back(page);
  await expect(page.getByRole("tab", { name: "Focused" })).toBeVisible();
});

test("mail: pinned at the top, and the manage lists write their settings", async ({ page }) => {
  await open(page, "settings-mail");
  await settings(page).getByRole("switch", { name: "Keep pinned messages at the top" }).click();
  await expect.poll(() => setting(page, "pinned_top")).toBe("off");
  await settings(page).getByRole("button", { name: "Manage" }).last().click();
  const dialog = page.getByRole("dialog", { name: "Blocked senders" });
  await dialog.getByRole("textbox", { name: "Block an address or domain" }).fill("junk.example");
  await dialog.getByRole("button", { name: "Add", exact: true }).click();
  await expect.poll(() => setting(page, "blocked_senders")).toContain("junk.example");
  await dialog.getByRole("button", { name: "Done" }).click();
  await settings(page).getByRole("button", { name: "Undo send" }).click();
  await page.getByRole("menuitem", { name: "30 seconds", exact: true }).click();
  await expect.poll(() => setting(page, "undo_seconds")).toBe("30");
});
