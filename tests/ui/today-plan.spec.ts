import { test, expect, type Page } from "@playwright/test";

const click = (p: Page, name: string | RegExp) => p.getByRole("region", { name: "Today", exact: true }).getByRole("button", { name, exact: typeof name === "string" }).first().click();

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Today/ }).click();
});

test("Today keeps session progress separate from deadlines and rolls work forward", async ({ page }) => {
  await click(page, /Choose a task/);
  await page.getByLabel("New task", { exact: true }).fill("Check layout");
  await click(page, "Add to today");
  await click(page, "Complete Check layout");
  await click(page, "Reopen Check layout");
  await click(page, "Start session");
  await expect(page.getByText("10-minute session")).toBeVisible();
  await click(page, "End");
  await click(page, "Review day");
  await click(page, "Tomorrow");
  await expect(page.getByText("Planned for tomorrow · Check layout")).toBeVisible();
  await click(page, "Back to Today");
  await expect(page.getByText("0 planned", { exact: true })).toBeVisible();
});

test("Today saves a review, meeting notes and reading time", async ({ page }) => {
  await click(page, "See changes");
  await click(page, "Mark reviewed");
  await expect(page.getByText("You’re caught up.")).toBeVisible();
  await click(page, "Prepare");
  await page.getByLabel("Private preparation notes").fill("Bring the deck");
  await click(page, "Save preparation");
  await click(page, "Prepare");
  await expect(page.getByLabel("Private preparation notes")).toHaveValue("Bring the deck");
  await click(page, "Back to Today");
  await page.getByRole("region", { name: "The quiet pile" }).getByRole("button", { name: "Review" }).click();
  await click(page, /Schedule reading/);
  await expect(page.getByText("Reading time: today at 18:00")).toBeVisible();
});

test("Today adds a request, removes it on completion, and restores it on reopen", async ({ page }) => {
  await click(page, "Possible review or approval request");
  await click(page, "Add to today");
  const yours = page.getByRole("region", { name: "Your move" });
  await click(page, /^Complete Launch checklist/);
  await expect(yours.getByText(/Launch checklist/)).toHaveCount(0);
  await click(page, /^Reopen Launch checklist/);
  await expect(yours.getByText(/Launch checklist/).first()).toBeVisible();
  await click(page, /View all/);
  await expect(yours.getByText("Show fewer")).toBeVisible();
});

test("Today resumes a saved draft in the real composer", async ({ page }) => {
  await click(page, "Resume draft");
  await expect(page.getByRole("region", { name: "Today", exact: true })).toHaveCount(0);
  await expect(page.locator('[contenteditable=true]').first()).toBeVisible();
});

test("session keeps reply text across skips and queues only on explicit send", async ({ page }) => {
  await click(page, /Choose a task/);
  await click(page, "Coffee next week?");
  await click(page, "Start session");
  const reply = page.getByLabel(/^Reply to marcus/);
  await reply.fill("Tuesday at 10?");
  await click(page, "Skip");
  await click(page, "Finish session");
  await click(page, "Start session");
  await expect(reply).toHaveValue("Tuesday at 10?");
  await click(page, "Send & next");
  await expect(page.getByText("That’s a good stopping point.")).toBeVisible();
  await click(page, "Finish session");
  await expect(page.getByText("1 of 1 done")).toBeVisible();
});

test("dismissing a request keeps the message available to restore", async ({ page }) => {
  await click(page, /Possible review/);
  await click(page, "No action needed");
  const yours = page.getByRole("region", { name: "Your move" });
  await expect(yours.getByText(/Launch checklist/)).toHaveCount(0);
  await click(page, "Manage actions");
  await click(page, /^Done · Launch checklist/);
  await click(page, "Mark as Review");
  await expect(yours.getByText(/Launch checklist/).first()).toBeVisible();
});

test("Today previews a priority request and only adds a cited task when chosen", async ({ page }) => {
  await click(page, "Suggest priorities");
  const review = page.getByRole("dialog", { name: "Review AI request" });
  const preview = review.getByLabel("The text to send");
  await expect(preview).toContainText("Rank up to three outstanding requests");
  await expect(preview).not.toContainText("Roadmap review");
  await review.getByRole("button", { name: "Send", exact: true }).click();
  await expect(preview).toContainText("What was found");
  await expect(preview).not.toContainText("Lena Meyer");
  await review.getByRole("button", { name: "Send", exact: true }).click();
  const suggestions = page.getByRole("region", { name: "Suggested priorities" });
  await expect(suggestions.getByText(/Friday at 15:00/)).toBeVisible();
  await expect(page.getByText("0 planned", { exact: true })).toBeVisible();
  const add = suggestions.getByRole("button", { name: "Add to today" });
  await add.click();
  await expect(page.getByText("1 planned", { exact: true })).toBeVisible();
  await expect(add).toHaveCount(0);
  await click(page, "Dismiss suggestions");
  await expect(page.getByRole("button", { name: /^Complete Launch checklist/ })).toBeVisible();
});
