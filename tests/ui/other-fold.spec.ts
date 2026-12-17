// The Other tab's sender groups (frames 7c–7f): a sender's mail, unread or not, is one row with a
// count; the row lists their mail in the reading pane; the count opens the group into a header and
// its messages, which the keyboard walks through.
import { test, expect, type Page } from "@playwright/test";

async function other(page: Page, width = 1440) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-mail&theme=light&other");
  await page.getByRole("switch", { name: "Split the inbox into Focused and Other" }).click();
  await page.getByRole("button", { name: /Back to mail/ }).click();
  await page.setViewportSize({ width, height: 960 });
  await page.getByRole("tab", { name: "Other" }).or(page.getByRole("button", { name: "Other", exact: true })).first().click();
  return page.getByRole("region", { name: "Messages" });
}

test("other: a sender's mail is one row with a count, and the row lists their mail", async ({ page }) => {
  const list = await other(page);
  const count = list.getByRole("button", { name: "Show 6 messages from Northstar Updates" });
  await expect(count).toHaveAttribute("aria-expanded", "false");
  await expect(list.getByText("Product notes for December")).toBeVisible();
  // Unread mail sits inside the group too.
  await expect(list.getByText("Year in review: what you built")).toHaveCount(0);
  await expect(list.getByText("Your November digest")).toHaveCount(0);

  // The group's row lists all six in the reading pane, and reads none of them.
  await list.getByText("Product notes for December").click();
  const pane = page.getByRole("region", { name: "Mail from Northstar Updates" });
  await expect(pane.getByText("news@northstar.example · 6 messages, 2 unread")).toBeVisible();
  await expect(pane.getByRole("button", { name: "Archive all" })).toBeVisible();
  await expect(pane.getByRole("button", { name: "Unsubscribe" })).toBeVisible();

  // Opening one reads it, and the group stays where it was.
  await pane.getByRole("button", { name: /Year in review: what you built/ }).click();
  await expect(page.getByRole("heading", { name: "Year in review: what you built" })).toBeVisible();
  await expect(count).toBeVisible();

  // Opened, the row is the group's header and its messages follow.
  await count.click();
  await expect(list.getByRole("button", { name: "Hide 6 messages from Northstar Updates" })).toHaveAttribute("aria-expanded", "true");
  await expect(list.getByText("6 messages · 1 unread")).toBeVisible();
  await expect(list.getByText("Your November digest")).toBeVisible();
  await expect(list.getByText("Year in review: what you built")).toBeVisible();
});

test("other: the keyboard walks into an open group, Left goes back to its header and closes it", async ({ page }) => {
  const list = await other(page);
  await list.getByText("Product notes for December").click();
  const header = list.getByRole("button", { name: /^Northstar Updates/ });
  await expect(header).toHaveAttribute("aria-expanded", "false");
  await page.keyboard.press("ArrowRight");
  await expect(header).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("heading", { name: "Product notes for December" })).toBeVisible();
  await expect(page.getByText("1 of 6 from Northstar Updates")).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByText("2 of 6 from Northstar Updates")).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByRole("region", { name: "Mail from Northstar Updates" })).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(header).toHaveAttribute("aria-expanded", "false");
  await page.keyboard.press("Enter");
  await expect(header).toHaveAttribute("aria-expanded", "true");
});

test("other: a long group shows its newest five and Show all opens the rest in place", async ({ page }) => {
  const list = await other(page);
  await list.getByRole("button", { name: "Show 23 messages from Papertrail" }).click();
  await expect(list.getByText("23 messages · 1 unread")).toBeVisible();
  await expect(list.getByText("Re: Invoice PT-1182")).toBeVisible();
  await expect(list.getByText("Your September receipt")).toHaveCount(0);
  await list.getByRole("button", { name: "Show all 23" }).click();
  await expect(list.getByText("Your September receipt").first()).toBeVisible();
  await expect(list.getByRole("button", { name: "Show all 23" })).toHaveCount(0);
});

test("other: in a narrow window a message opened in its group says where it is", async ({ page }) => {
  const list = await other(page, 1024);
  await list.getByRole("button", { name: "Show 6 messages from Northstar Updates" }).click();
  await list.getByText("New: shared calendars").click();
  await expect(page.getByText("3 of 6 from Northstar Updates")).toBeVisible();
  await expect(page.getByRole("heading", { name: "New: shared calendars" })).toBeVisible();
});
