import { expect, test, type Page } from "@playwright/test";

const today = (p: Page) => p.getByRole("region", { name: "Today", exact: true });
const click = (p: Page, name: string | RegExp) => today(p).getByRole("button", { name, exact: typeof name === "string" }).first().click();

test.use({ timezoneId: "UTC", viewport: { width: 1440, height: 960 } });
async function open(page: Page) {
  await page.clock.install({ time: new Date("2026-12-10T11:15:00Z") });
  await page.goto("/");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Today/ }).click();
}

test("a first task can use a focus block and recover after midnight", async ({ page }) => {
  await open(page);
  await expect(today(page).getByText("Choose one thing to finish first.")).toBeVisible();
  await expect(today(page).getByText("0 of 0 done")).toHaveCount(0);
  await click(page, /Choose a task/);
  await page.getByLabel("New task", { exact: true }).fill("Finish notes");
  await click(page, "Add to today");
  await click(page, "Add 15 min focus block");
  await click(page, "Start session");
  await expect(today(page).getByText("15-minute session")).toBeVisible();
  await page.clock.fastForward(14 * 3600000);
  await expect(today(page).getByText("Your plan for today")).toBeVisible();
  await click(page, "Resume session");
  await expect(today(page).getByText("10-minute session")).toBeVisible();
  await click(page, "End");
  await expect(today(page).getByText("0 of 1 done")).toBeVisible();
});

test("tracking a conversation with a reminder keeps a single waiting row", async ({ page }) => {
  await open(page);
  await click(page, "Possible review or approval request");
  await click(page, "Track waiting");
  await expect(today(page).getByText("What you’re waiting for · 1")).toBeVisible();
  await click(page, "Follow up");
  await click(page, "Resolve");
  await expect(today(page).getByText("No tracked waiting items.")).toBeVisible();
});

test("the optional daily briefing uses preview and leaves the plan intact", async ({ page }) => {
  await page.goto("/?screen=today&theme=light");
  await click(page, "Daily briefing");
  const dialog = page.getByRole("dialog", { name: "Review AI request" });
  await expect(dialog.getByLabel("The text to send")).toContainText("daily mail briefing");
  await expect(dialog.getByLabel("The text to send")).not.toContainText("Roadmap review");
  await dialog.getByRole("button", { name: "Send", exact: true }).click();
  await expect(dialog.getByLabel("The text to send")).toContainText("What was found");
  await dialog.getByRole("button", { name: "Send", exact: true }).click();
  await expect(today(page).getByText(/Friday at 15:00/)).toBeVisible();
  await expect(today(page).getByText("3 planned", { exact: true })).toBeVisible();
});

test("focus time stops before the next meeting and can be finished without AI", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-12-10T15:54:20Z") });
  await page.goto("/");
  await page.getByRole("button", { name: "Settings", exact: true }).first().click();
  await page.getByText("AI & privacy", { exact: true }).first().click();
  await page.getByRole("switch", { name: "Use AI" }).click();
  await page.getByRole("button", { name: "Back to mail" }).click();
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Today/ }).click();
  await expect(today(page).getByText("Choose one thing to finish first.")).toBeVisible();
  await expect(today(page).getByText("Daily briefing")).toHaveCount(0);
  await click(page, /Choose a task/);
  await page.getByLabel("New task", { exact: true }).fill("Check layout");
  await click(page, "Add to today");
  await click(page, "Start session");
  await expect(today(page).getByText("5-minute session")).toBeVisible();
  await page.clock.fastForward(310000);
  await click(page, "Finish session");
  await expect(today(page).getByText("0 of 1 done")).toBeVisible();
  await click(page, "Manage actions");
  await click(page, "Use newest first");
  await expect(today(page).getByText("Use personalized order")).toBeVisible();
});

test("a missing draft asks the user before resolving the linked task", async ({ page }) => {
  await page.goto("/?screen=today&theme=light");
  await expect(today(page).getByText("3 planned", { exact: true })).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as { hankomail: { store: { setState: (patch: object) => void } } };
    w.hankomail.store.setState({ drafts: [] });
  });
  await expect(today(page).getByText(/Draft unavailable · Finished/)).toBeVisible();
  await expect(today(page).getByText("0 of 3 done")).toBeVisible();
  await click(page, "Keep open");
  await expect(today(page).getByText(/Draft unavailable · Finished/)).toHaveCount(0);
  await expect(today(page).getByText("0 of 3 done")).toBeVisible();
});
