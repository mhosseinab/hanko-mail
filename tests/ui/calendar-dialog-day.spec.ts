// Frame 37: the new/edit event dialog's toolbar (Save, Busy, reminder, Private) and its day panel,
// which shows the chosen day's events and says when the event overlaps one. Runs in two time zones
// (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { calendarStatus: string; openNewEvent: () => void } } } };

test.use({ locale: "en-GB" });

async function open(page: Page, width = 1440) {
  await page.setViewportSize({ width, height: 960 });
  await page.goto("/?screen=calendar-week&theme=light");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
  // A narrow window hides the sidebar's New event, so the dialog is opened as that button does.
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().openNewEvent());
  return page.getByRole("dialog", { name: "New event" });
}
const startTime = (page: Page) => page.getByRole("textbox", { name: "Starts time" });

test("event dialog: the toolbar has Save, Busy, the reminder and Private, and no Task", async ({ page }) => {
  const dialog = await open(page);
  const toolbar = dialog.getByRole("toolbar", { name: "Event" });
  await expect(toolbar.getByRole("button", { name: "Save" })).toBeVisible();
  await expect(toolbar.getByRole("button", { name: "Show as" })).toHaveText("Busy");
  await expect(toolbar.getByRole("button", { name: "Reminder" })).toHaveText("10 minutes before");
  const priv = toolbar.getByRole("button", { name: "Private" });
  await expect(priv).toHaveAttribute("aria-pressed", "false");
  await priv.click();
  await expect(priv).toHaveAttribute("aria-pressed", "true");
  await expect(dialog.getByRole("button", { name: "Task" })).toHaveCount(0);
});

test("event dialog: the day panel shows the day's events and the overlap with one", async ({ page }) => {
  const dialog = await open(page);
  const panel = dialog.getByRole("region", { name: "Thursday 10 December" });
  await expect(panel.getByText("Roadmap review")).toBeVisible();
  await expect(panel.getByText("Studio North call")).toBeVisible();
  await expect(dialog.getByText(/^Overlaps/)).toHaveCount(0);
  await startTime(page).fill("10:30");
  await startTime(page).press("Enter");
  await expect(dialog.getByText("Overlaps Roadmap review (10:00 – 11:00)")).toBeVisible();
  await startTime(page).fill("13:00");
  await startTime(page).press("Enter");
  await expect(dialog.getByText(/^Overlaps/)).toHaveCount(0);
});

test("event dialog: another start day shows that day in the panel", async ({ page }) => {
  const dialog = await open(page);
  await page.getByLabel("Starts date").fill("2026-12-09");
  const panel = dialog.getByRole("region", { name: "Wednesday 9 December" });
  await expect(panel.getByText(/^Launch sync/).first()).toBeVisible();
});

test("event dialog: a narrow window leaves out the day panel", async ({ page }) => {
  const dialog = await open(page, 1000);
  await expect(dialog.getByRole("region", { name: "Thursday 10 December" })).toHaveCount(0);
  await expect(startTime(page)).toBeVisible();
});

test("event dialog: dragging the event in the day panel moves its time, keeping its length", async ({ page }) => {
  const dialog = await open(page);
  const block = dialog.getByRole("region", { name: "Thursday 10 December" }).getByText("(No title)");
  const box = (await block.boundingBox())!;
  await page.mouse.move(box.x + 20, box.y + 5);
  await page.mouse.down();
  await page.mouse.move(box.x + 20, box.y + 50, { steps: 4 });
  await page.mouse.move(box.x + 20, box.y + 101, { steps: 4 });
  await page.mouse.up();
  await expect(startTime(page)).toHaveValue("13:00");
  await expect(page.getByRole("textbox", { name: "Ends time" })).toHaveValue("14:00");
});
