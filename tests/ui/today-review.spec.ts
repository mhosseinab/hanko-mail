import { expect, test, type Page } from "@playwright/test";

const today = (page: Page) => page.getByRole("region", { name: "Today", exact: true });
const click = (p: Page, name: string) => today(p).getByRole("button", { name, exact: true }).first().click();

test.use({ timezoneId: "UTC" });

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
});

test("a calendar rollover keeps the original preparation open and notes separate", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-12-10T10:58:00Z") });
  await page.goto("/");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Today/ }).click();
  await click(page, "Prepare");
  const notes = page.getByLabel("Private preparation notes");
  await notes.fill("Confirm milestones");
  await page.clock.fastForward(180000);
  await expect(today(page).getByText("Ended", { exact: false })).toBeVisible();
  await expect(notes).toHaveValue("Confirm milestones");
  await click(page, "Save preparation");
  await click(page, "Prepare");
  await expect(today(page).getByText("Studio North call", { exact: true })).toBeVisible();
  await expect(notes).toHaveValue("");
  await click(page, "Back to Today");
  await click(page, "Meeting notes · Roadmap review");
  await expect(notes).toHaveValue("Confirm milestones");
});

test("task date, outcome and checklist edits apply together only on Save", async ({ page }) => {
  await page.goto("/?screen=today&theme=light");
  const edit = async () => {
    await click(page, "Open checklist");
    await page.getByLabel("Outcome", { exact: true }).fill("Check layout");
    await page.getByLabel("Plan for", { exact: true }).fill("2026-12-11");
    await page.getByRole("checkbox", { name: "Confirm the homepage headline" }).click();
  };
  await edit();
  await click(page, "Back to Today");
  await expect(today(page).getByText("3 planned", { exact: true })).toBeVisible();
  await edit();
  await click(page, "Save");
  await click(page, "Review day");
  await click(page, "Planned for tomorrow · Check layout");
  await expect(page.getByRole("checkbox", { name: "Confirm the homepage headline" })).toBeChecked();
  await expect(page.getByLabel("Plan for", { exact: true })).toHaveValue("2026-12-11");
});

test("keeping a task settles its review without completing it and can be undone", async ({ page }) => {
  await page.goto("/?screen=today&theme=light");
  await click(page, "Review day");
  await click(page, "Keep today");
  await expect(today(page).getByText("0 finished. 2 to decide.")).toBeVisible();
  await click(page, "Back to Today");
  await expect(today(page).getByText("0 of 3 done")).toBeVisible();
  await click(page, "Review day");
  await click(page, "Undo keep · Review the launch checklist");
  await expect(today(page).getByText("0 finished. 3 to decide.")).toBeVisible();
});

test("kept work returns for review the next day", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-12-10T23:58:00Z") });
  await page.goto("/");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Today/ }).click();
  await today(page).getByRole("button", { name: /Choose a task/ }).click();
  await page.getByLabel("New task", { exact: true }).fill("Finish notes");
  await click(page, "Add to today");
  await click(page, "Review day");
  await click(page, "Keep today");
  await expect(today(page).getByText("Nothing left to decide.")).toBeVisible();
  await page.clock.fastForward(180000);
  await expect(today(page).getByText("0 finished. 1 to decide.")).toBeVisible();
  await click(page, "Tomorrow");
  await expect(today(page).getByText("Planned for tomorrow · Finish notes")).toBeVisible();
});
