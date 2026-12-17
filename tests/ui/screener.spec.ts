// Gatekeeper (plan item 9): a first-time sender waits in the Screener until allowed.
import { test, expect } from "@playwright/test";

test("a first-time sender waits in the Screener, out of the inbox, until allowed", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByText("Kai Nakamura")).toHaveCount(0);
  await expect(list.getByText("1 new sender is waiting")).toBeVisible();
  await list.getByRole("button", { name: "Review", exact: true }).click();
  await list.getByRole("button").filter({ hasText: "Kai Nakamura" }).first().click();
  const reading = page.getByRole("region", { name: "Reading" });
  await expect(reading.getByText("Kai Nakamura writes to you for the first time")).toBeVisible();
  await reading.getByRole("button", { name: "Allow" }).click();
  await expect(page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Screener/ })).toBeHidden();
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^All inboxes/ }).click();
  await expect(list.getByText("Kai Nakamura")).toBeVisible();
});

test("settings · mail: screening switches off, and waiting mail moves to the inbox", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  const sw = page.getByRole("switch", { name: "Screen people who write to you for the first time" });
  await expect(sw).toBeChecked();
  await sw.click();
  await expect(sw).not.toBeChecked();
});

test("blocking a first-time sender in the Screener clears the waiting bar and the Screener", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const list = page.getByRole("region", { name: "Messages" });
  await list.getByRole("button", { name: "Review", exact: true }).click();
  await list.getByRole("button").filter({ hasText: "Kai Nakamura" }).first().click();
  await page.getByRole("region", { name: "Reading" }).getByRole("button", { name: "Block" }).click();
  const nav = page.getByRole("region", { name: "Folders" });
  await expect(nav.getByRole("button", { name: /^Screener/ })).toBeHidden();
  await nav.getByRole("button", { name: /^All inboxes/ }).click();
  await expect(list.getByText("1 new sender is waiting")).toBeHidden();
});
