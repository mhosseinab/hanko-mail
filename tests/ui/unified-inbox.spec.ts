import { expect, test } from "@playwright/test";

test("a focused notification stays visible when switching from an account to All inboxes", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light");
  await page.getByRole("switch", { name: "Split the inbox into Focused and Other" }).click();
  await page.getByRole("switch", { name: "Give Newsletters and Notifications their own views" }).click();
  await page.getByRole("button", { name: /Back to mail/ }).click();
  const nav = page.getByRole("navigation", { name: "Folders" });
  const list = page.getByRole("list", { name: "Message list" });
  await nav.getByRole("button", { name: /^Personal/ }).click();
  await nav.getByRole("group", { name: "Personal" }).getByRole("button", { name: /^Inbox/ }).click();
  await expect(list.getByText("Your monthly receipt")).toBeVisible();
  await nav.getByRole("button", { name: /^All inboxes/ }).click();
  await expect(list.getByText("Launch checklist — final review")).toBeVisible();
  await expect(list.getByText("Your monthly receipt")).toBeVisible();
});
