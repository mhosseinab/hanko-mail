// Frame 7: Newsletters and Notifications as views of their own under All inboxes, each with its
// unread count; All inboxes no longer lists them, and a view folds a sender's read mail.
import { test, expect } from "@playwright/test";

test("kind views: newsletters and notifications leave All inboxes for views of their own", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light&other");
  await page.getByRole("switch", { name: "Give Newsletters and Notifications their own views" }).click();
  await page.getByRole("button", { name: /Back to mail/ }).click();
  const nav = page.getByRole("navigation", { name: "Folders" });
  const list = page.getByRole("region", { name: "Messages" });
  await expect(nav.getByRole("button", { name: /^Newsletters/ })).toHaveText(/3$/);
  await expect(nav.getByRole("button", { name: /^Notifications/ })).toHaveText(/2$/);
  await nav.getByRole("button", { name: /^All inboxes/ }).click();
  await expect(list.getByText("Launch checklist — final review")).toBeVisible();
  await expect(list.getByText("Your monthly receipt")).toHaveCount(0);
  await expect(list.getByText("Product notes for December")).toHaveCount(0);

  // The keyboard reaches the views right under All inboxes.
  await nav.getByRole("button", { name: /^All inboxes/ }).focus();
  await page.keyboard.press("ArrowDown");
  await expect(nav.getByRole("button", { name: /^Newsletters/ })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(nav.getByRole("button", { name: /^Newsletters/ })).toHaveAttribute("aria-current", "page");

  // The view: its name, no Focused and Other, a heading per period, unread rows never fold.
  await expect(list.getByText("Newsletters", { exact: true })).toBeVisible();
  await expect(page.getByRole("tab", { name: "Other" })).toHaveCount(0);
  await expect(list.getByText("This week", { exact: true })).toBeVisible();
  await expect(list.getByText("· 3 unread")).toBeVisible();
  await expect(list.getByText("Year in review: what you built")).toBeVisible();
  await expect(list.getByRole("button", { name: "4 earlier from Northstar Updates, all read" })).toHaveAttribute("aria-expanded", "false");
  await expect(list.getByText("Your monthly receipt")).toHaveCount(0);

  // A sender's row lists their mail in the reading pane.
  await list.getByText("Product notes for December").click();
  const pane = page.getByRole("region", { name: "Mail from Northstar Updates" });
  await expect(pane.getByText("news@northstar.example · 2 unread")).toBeVisible();
  await expect(pane.getByRole("button", { name: "Unsubscribe" })).toBeVisible();

  await nav.getByRole("button", { name: /^Notifications/ }).click();
  await expect(list.getByText("Your monthly receipt")).toBeVisible();
  await expect(list.getByText("Year in review: what you built")).toHaveCount(0);
});
