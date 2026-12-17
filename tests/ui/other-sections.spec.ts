// The Other tab's Newsletters and Notifications headings close their section to the heading, and
// "Sort Other into Newsletters and Notifications" off lists Other without them.
import { test, expect, type Page } from "@playwright/test";

const list = (page: Page) => page.getByRole("list", { name: "Message list" });
const papertrail = (page: Page) => list(page).getByRole("button", { name: /^(Show|Hide) \d+ messages from Papertrail$/ });

async function other(page: Page, sort = true) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light&other");
  await page.getByRole("switch", { name: "Split the inbox into Focused and Other" }).click();
  if (!sort) await page.getByRole("switch", { name: "Sort Other into Newsletters and Notifications" }).click();
  await page.getByRole("button", { name: /Back to mail/ }).click();
  await page.getByRole("tab", { name: "Other" }).or(page.getByRole("button", { name: "Other", exact: true })).first().click();
}

test("other sections: a heading's chevron closes its section and opens it again", async ({ page }) => {
  await other(page);
  await expect(papertrail(page)).toBeVisible();
  await page.getByRole("button", { name: "Close Notifications" }).click();
  await expect(papertrail(page)).toHaveCount(0);
  await expect(list(page).getByText("Newsletters", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Open Notifications" }).click();
  await expect(papertrail(page)).toBeVisible();
});

test("other sections: with sorting off, Other has no Newsletters or Notifications headings", async ({ page }) => {
  await other(page, false);
  await expect(list(page).getByRole("listitem").first()).toBeVisible();
  await expect(page.getByRole("button", { name: /^Close (Newsletters|Notifications)$/ })).toHaveCount(0);
});
