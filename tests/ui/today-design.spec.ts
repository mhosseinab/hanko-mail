// The Today page as designed (frame 10a).
import { test, expect } from "@playwright/test";

test("today: the heading is the weekday, their move counts days against the reminder, and the quiet pile opens Other", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Today/ }).click();
  const today = page.getByRole("region", { name: "Today" });
  await expect(today.getByRole("heading", { level: 1 })).toHaveText(/^(Sun|Mon|Tues|Wednes|Thurs|Fri|Satur)day$/);
  await expect(today.getByRole("region", { name: "Their move" }).getByText(/^\d+\/\d+ d$/).first()).toBeVisible();
  await today.getByRole("region", { name: "The quiet pile" }).getByRole("button", { name: "Open Other" }).click();
  await expect(page.getByRole("region", { name: "Today" })).toHaveCount(0);
});
