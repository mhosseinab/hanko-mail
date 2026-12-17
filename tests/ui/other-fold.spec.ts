// The Other tab of frame 7b: unread mail never folds, read mail folds into one line under the
// sender's row, and a sender's row lists their mail in the reading pane.
import { test, expect } from "@playwright/test";

test("other: unread mail keeps its rows, read mail folds into a line, and a sender's row lists their mail", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light&other");
  await page.getByRole("switch", { name: "Split the inbox into Focused and Other" }).click();
  await page.getByRole("button", { name: /Back to mail/ }).click();
  await page.getByRole("tab", { name: "Other" }).or(page.getByRole("button", { name: "Other", exact: true })).first().click();
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByText("Year in review: what you built")).toBeVisible();
  const fold = list.getByRole("button", { name: "4 earlier from Northstar Updates, all read" });
  await expect(fold).toHaveAttribute("aria-expanded", "false");
  await expect(list.getByText("Your November digest")).toHaveCount(0);

  // The sender's row lists all six in the reading pane, and reads none of them.
  await list.getByText("Product notes for December").click();
  const pane = page.getByRole("region", { name: "Mail from Northstar Updates" });
  await expect(pane.getByText("news@northstar.example · 6 messages, 2 unread")).toBeVisible();
  await expect(pane.getByRole("button", { name: "Archive all" })).toBeVisible();
  await expect(pane.getByRole("button", { name: "Unsubscribe" })).toBeVisible();

  // Opening one reads it, and its row stays where it was.
  await pane.getByRole("button", { name: /Year in review: what you built/ }).click();
  await expect(page.getByRole("heading", { name: "Year in review: what you built" })).toBeVisible();
  await expect(list.getByText("Year in review: what you built")).toBeVisible();

  await fold.click();
  await expect(fold).toHaveAttribute("aria-expanded", "true");
  await expect(list.getByText("Your November digest")).toBeVisible();
});
