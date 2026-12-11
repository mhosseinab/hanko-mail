// R6-2: the narrow window — one pane at a time; resizing keeps the open message and the draft.
import { test, expect, type Page } from "@playwright/test";

const list = (page: Page) => page.getByRole("list", { name: "Message list" });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=shell&theme=light");
  await expect(list(page).getByText("Your monthly receipt").first()).toBeVisible();
}

test("narrow: resizing from 1440 to 390 and back keeps the open message", async ({ page }) => {
  await open(page);
  await list(page).getByRole("button", { name: /Coffee next week\?/ }).click();
  const subject = page.getByRole("heading", { name: "Coffee next week?", level: 1 });
  await expect(subject).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(subject).toBeVisible();
  await expect(page.getByRole("button", { name: "Back" })).toBeVisible();
  await expect(list(page)).toHaveCount(0);
  await page.setViewportSize({ width: 1440, height: 960 });
  await expect(subject).toBeVisible();
  await expect(list(page)).toBeVisible();
});

test("narrow: resizing keeps the draft", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "New message" }).first().click();
  const subject = page.getByRole("textbox", { name: "Subject" });
  await subject.fill("Kept across sizes");
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(subject).toHaveValue("Kept across sizes");
  await expect(page.getByRole("button", { name: "Send", exact: true })).toBeVisible();
  await page.setViewportSize({ width: 1440, height: 960 });
  await expect(subject).toHaveValue("Kept across sizes");
});

test("narrow: back returns to the list, and the folders open over it", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?screen=shell&theme=light");
  await list(page).getByRole("button", { name: /Coffee next week\?/ }).click();
  await expect(list(page)).toHaveCount(0);
  await page.getByRole("button", { name: "Back" }).click();
  await expect(list(page)).toBeVisible();
  await page.getByRole("button", { name: "Folders" }).click();
  await page.getByRole("navigation", { name: "Folders" }).getByRole("button", { name: /^Sent/ }).click();
  await expect(page.getByRole("navigation", { name: "Folders" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Sent", level: 1 })).toBeVisible();
});
