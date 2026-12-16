// How set-aside mail and template fill-ins look (frames 3a, 4a, 4b).
import { test, expect } from "@playwright/test";

test("set-aside mail shows the box icon in place of its time", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const reading = page.getByRole("region", { name: "Reading" });
  await reading.getByRole("button", { name: "Snooze", exact: true }).click();
  await page.getByRole("menuitem", { name: /Set aside/ }).click();
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Snoozed/ }).click();
  await expect(page.getByRole("region", { name: "Messages" }).getByRole("img", { name: "Set aside" }).first()).toBeVisible();
});

test("the composer counts the fill-ins left, and the question before sending lists them", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Templates" }).click();
  await expect(page.getByRole("menuitem", { name: /Meeting follow-up/ })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: /Invoice reminder/ })).toBeVisible();
  await page.getByRole("menuitem", { name: /Weekly status/ }).click();
  await page.keyboard.type("Lena");
  await expect(page.getByRole("status").filter({ hasText: "3 fill-ins left · Tab to the next" })).toBeVisible();
  await page.getByRole("button", { name: "Send", exact: true }).click();
  const ask = page.getByRole("dialog", { name: "Fill-ins are still empty" });
  await expect(ask).toContainText("They would be sent as they are:");
  await expect(ask).toContainText("what comes next");
  await expect(ask).toContainText("Tab takes you to the first one.");
});
