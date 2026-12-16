// The Today page (plan item 10).
import { test, expect } from "@playwright/test";

test("today: the date, whose move it is, the day line and the quiet pile; a row opens its message", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Today/ }).click();
  const today = page.getByRole("region", { name: "Today" });
  await expect(today.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(today.getByRole("region", { name: "Your day in mail" })).toBeVisible();
  const yours = today.getByRole("region", { name: "Your move" });
  await expect(yours.getByRole("button", { name: "Reply" }).first()).toBeVisible();
  const theirs = today.getByRole("region", { name: "Their move" });
  await expect(theirs.getByText(/^To /).first()).toBeVisible();
  await expect(today.getByRole("region", { name: "The quiet pile" })).toContainText("newsletters");
  await yours.getByRole("button").first().click();
  await expect(page.getByRole("region", { name: "Reading" })).toBeVisible();
});

test("today: G then T opens it from anywhere in the mail", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.locator("body").click();
  await page.keyboard.press("g");
  await page.keyboard.press("t");
  await expect(page.getByRole("region", { name: "Today" })).toBeVisible();
});
