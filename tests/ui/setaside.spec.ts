// Set aside (plan item 3): a snooze with no date, waiting in Snoozed.
import { test, expect } from "@playwright/test";

test("set aside from the snooze menu, then find it in Snoozed under Set aside", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const reading = page.getByRole("region", { name: "Reading" });
  const subject = (await reading.getByRole("heading").first().textContent())!.trim();
  await reading.getByRole("button", { name: "Snooze", exact: true }).click();
  await page.getByRole("menuitem", { name: /Set aside/ }).click();
  await expect(page.getByText("Set aside. It waits in Snoozed until you bring it back.")).toBeVisible();
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByText(subject, { exact: true })).toHaveCount(0);
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Snoozed/ }).click();
  await expect(list.getByText("Set aside", { exact: true })).toBeVisible();
  await expect(list.getByText(subject, { exact: true })).toBeVisible();
});

test("the composer's Send later does not offer Set aside, and E sets aside from the list", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Send later" }).first().click();
  await expect(page.getByRole("menuitem", { name: /Set aside/ })).toHaveCount(0);
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Nina Park" }).first().click();
  await page.keyboard.press("e");
  await expect(page.getByText("Set aside. It waits in Snoozed until you bring it back.")).toBeVisible();
});
