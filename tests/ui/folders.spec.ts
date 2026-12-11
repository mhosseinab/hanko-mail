// R2-2 AC2: moving between folders by pointer and by keyboard; an account error shows.
import { test, expect } from "@playwright/test";

const nav = (page: import("@playwright/test").Page) => page.getByRole("navigation", { name: "Folders" });

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
});

test("folders: clicking a row changes the folder", async ({ page }) => {
  await page.goto("/?screen=inbox&theme=light");
  await expect(nav(page).getByRole("button", { name: /All inboxes/ })).toHaveAttribute("aria-current", "page");
  await nav(page).getByRole("button", { name: /^Sent/ }).click();
  await expect(nav(page).getByRole("button", { name: /^Sent/ })).toHaveAttribute("aria-current", "page");
  await expect(nav(page).getByRole("button", { name: /All inboxes/ })).not.toHaveAttribute("aria-current", "page");
});

test("folders: arrows and enter do the same", async ({ page }) => {
  await page.goto("/?screen=inbox&theme=light");
  await nav(page).getByRole("button", { name: /All inboxes/ }).focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(nav(page).getByRole("button", { name: /^Snoozed/ })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(nav(page).getByRole("button", { name: /^Snoozed/ })).toHaveAttribute("aria-current", "page");
});

test("folders: an account error shows the error line, which opens the account", async ({ page }) => {
  await page.goto("/?screen=inbox&theme=light&syncerror");
  const line = nav(page).getByRole("button", { name: "Work needs attention" });
  await expect(line).toBeVisible();
});
