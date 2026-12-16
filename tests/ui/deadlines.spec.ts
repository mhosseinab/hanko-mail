// Deadlines (plan item 6).
import { test, expect } from "@playwright/test";

test("set a deadline from the message menu: a chip in the list, a bar on the message, the Due view, and Done", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Set a deadline…" }).click();
  await page.getByRole("menuitem", { name: /Next week/ }).click();
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByText(/^Due (Mon|\d+ \w+|tomorrow|today)$/).first()).toBeVisible();
  const reading = page.getByRole("region", { name: "Reading" });
  await expect(reading.getByText(/^Due /).first()).toBeVisible();
  const nav = page.getByRole("region", { name: "Folders" });
  await nav.getByRole("button", { name: /^Due/ }).click();
  await expect(list.getByText(/^Due /).first()).toBeVisible();
  await list.getByRole("button").filter({ hasText: /^Due|Launch/ }).first().click();
  await reading.getByRole("button", { name: "Done" }).click();
  await expect(nav.getByRole("button", { name: /^Due/ })).toBeHidden();
});

test("the row menu offers a deadline too", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Nina Park" }).first().click({ button: "right" });
  await page.getByRole("menuitem", { name: "Set a deadline…" }).click();
  await expect(page.getByRole("menu", { name: "Due by" })).toBeVisible();
});
