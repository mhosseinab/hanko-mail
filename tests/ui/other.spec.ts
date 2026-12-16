// The Other tab sorted into Newsletters and Notifications (plan items 7 and 8).
import { test, expect } from "@playwright/test";

test("other: groups bulk mail by kind, each group with Mark all read (folding is unit-tested in rows.test.ts)", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await page.getByRole("switch", { name: "Split the inbox into Focused and Other" }).click();
  await page.getByRole("button", { name: /Back to mail/ }).click();
  await page.getByRole("tab", { name: "Other" }).or(page.getByRole("button", { name: "Other", exact: true })).first().click();
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByText(/^(Newsletters|Notifications)$/).first()).toBeVisible();
  await expect(list.getByRole("button", { name: "Mark all read" }).first()).toBeVisible();
});
