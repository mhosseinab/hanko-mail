// Gatekeeper as drawn (frames 9a, 9b) and the Other tab's group counts (frame 7b).
import { test, expect } from "@playwright/test";

test("screener: lists senders by address, and asks Allow, Block or Decide later", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const list = page.getByRole("region", { name: "Messages" });
  await list.getByRole("button", { name: "Review", exact: true }).click();
  await expect(list.getByText("Waiting for you · 1 person")).toBeVisible();
  await expect(list.getByText("kai@lumen-labs.example")).toBeVisible();
  await expect(list.getByRole("button", { name: "Archive" })).toHaveCount(0);
  await list.getByRole("button").filter({ hasText: "Kai Nakamura" }).first().click();
  const reading = page.getByRole("region", { name: "Reading" });
  await expect(reading.getByRole("button", { name: "Decide later" })).toBeVisible();
  await expect(reading.getByRole("button", { name: "Block" })).toBeVisible();
  await expect(reading.getByText("Images and links stay off until you allow this sender.")).toBeVisible();
  await expect(reading.getByRole("button", { name: "Reply", exact: true })).toHaveCount(0);
  await reading.getByRole("button", { name: "Decide later" }).click();
  await expect(reading.getByRole("button", { name: "Decide later" })).toHaveCount(0);
});

test("other: the waiting bar stays in Focused, and group headings count mail and unread mail", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await page.getByRole("switch", { name: "Split the inbox into Focused and Other" }).click();
  await page.getByRole("button", { name: /Back to mail/ }).click();
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByText("1 new sender is waiting")).toBeVisible();
  await page.getByRole("tab", { name: "Other" }).or(page.getByRole("button", { name: "Other", exact: true })).first().click();
  await expect(list.getByText(/^· \d+ · \d+ unread$|^· \d+$/).first()).toBeVisible();
  await expect(list.getByText("1 new sender is waiting")).toHaveCount(0);
});
