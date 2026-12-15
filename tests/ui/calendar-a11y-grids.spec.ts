// Keyboard in the calendar's grids: the mini month and the month grid are one Tab stop each and the
// arrows move inside them, on to the next or previous month at an edge; only the focused day's
// events are Tab stops; the event panel shows its focus; Day view returns the focus to the block.
// Runs in two time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026, 10:30.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { calendarAnchor: string | null; calendarStatus: string } } } };

test.use({ locale: "en-GB" });

const nav = (page: Page) => page.getByRole("navigation", { name: "Calendars" });
const title = (page: Page) => page.getByRole("heading", { level: 2 }).first();
const cell = (page: Page, name: string) => page.getByRole("gridcell", { name, exact: true });
const badge = (page: Page, name: string) => cell(page, name).getByRole("button", { name, exact: true });
const focusedLabel = (page: Page) => page.evaluate(() => document.activeElement?.getAttribute("aria-label"));

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
}

test("calendar a11y: the mini month is one Tab stop and the arrows move its focus, into the next month at its edge", async ({ page }) => {
  await open(page, "calendar-month");
  const mini = nav(page).getByRole("group", { name: "December 2026" });
  const days = mini.locator("button[aria-pressed]");
  await expect(days).toHaveCount(35);
  await expect(mini.locator("button[aria-pressed][tabindex='0']")).toHaveCount(1);
  const today = mini.locator("button[aria-pressed][tabindex='0']");
  await expect(today).toHaveAttribute("aria-label", /10 December 2026/);
  await today.focus();
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => focusedLabel(page)).toMatch(/^Friday,? 11 December 2026$/);
  await page.keyboard.press("ArrowDown");
  await expect.poll(() => focusedLabel(page)).toMatch(/^Friday,? 18 December 2026$/);
  // The arrows move the focus only: the views stay on the day they showed.
  await expect(title(page)).toHaveText("December 2026");
  expect(await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarAnchor)).toBe("2026-12-10");
  // Down to a day the grid shows keeps December; down from its last week goes into January.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect.poll(() => focusedLabel(page)).toMatch(/^Friday,? 1 January 2027$/);
  await expect(nav(page).getByRole("group", { name: "December 2026" })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect.poll(() => focusedLabel(page)).toMatch(/^Friday,? 8 January 2027$/);
  await expect(nav(page).getByRole("group", { name: "January 2027" })).toBeVisible();
  // Tab leaves the mini month.
  await page.keyboard.press("Tab");
  expect(await page.evaluate(() => !!document.activeElement?.closest("[role=group][aria-label='January 2027']"))).toBe(false);
  // Enter shows the focused day.
  await nav(page).getByRole("group", { name: "January 2027" }).locator("button[aria-pressed][tabindex='0']").focus();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Enter");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarAnchor)).toBe("2027-01-07");
});

test("calendar a11y: in the month grid the arrows at an edge go to the previous or next month", async ({ page }) => {
  await open(page, "calendar-month");
  await badge(page, "Monday, 30 November 2026").focus();
  await page.keyboard.press("ArrowLeft");
  await expect(title(page)).toHaveText("November 2026");
  await expect(badge(page, "Sunday, 29 November 2026")).toBeFocused();
  // Inside the grid the arrows stay in its month, the days either side included.
  await page.keyboard.press("ArrowDown");
  await expect(badge(page, "Sunday, 6 December 2026")).toBeFocused();
  await expect(title(page)).toHaveText("November 2026");
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Next" }).click();
  await badge(page, "Thursday, 31 December 2026").focus();
  await page.keyboard.press("ArrowDown");
  await expect(title(page)).toHaveText("January 2027");
  await expect(badge(page, "Thursday, 7 January 2027")).toBeFocused();
});

test("calendar a11y: in the month grid only the focused day's events and +N more are Tab stops", async ({ page }) => {
  await open(page, "calendar-month");
  const thursday = cell(page, "Thursday, 10 December 2026");
  const friday = cell(page, "Friday, 11 December 2026");
  await expect(friday.getByRole("button", { name: /more events/ })).toBeVisible();
  await expect(friday.locator("button:not([tabindex='-1'])")).toHaveCount(0);
  await expect(thursday.getByRole("button", { name: /^Roadmap review/ })).not.toHaveAttribute("tabindex", "-1");
  // Tab from the day goes into its events, then out of the grid.
  await badge(page, "Thursday, 10 December 2026").focus();
  await page.keyboard.press("Tab");
  expect(await page.evaluate(() => document.activeElement?.closest("[role=gridcell]")?.getAttribute("aria-label"))).toBe("Thursday, 10 December 2026");
  // The arrows move the Tab stops to the next day's events.
  await badge(page, "Thursday, 10 December 2026").focus();
  await page.keyboard.press("ArrowRight");
  await expect(thursday.locator("button:not([tabindex='-1'])")).toHaveCount(0);
  await expect(friday.getByRole("button", { name: /more events/ })).not.toHaveAttribute("tabindex", "-1");
});

test("calendar a11y: in Week view the first Tab from an event shows a focus outline on its details", async ({ page }) => {
  await open(page, "calendar-week");
  await page.getByRole("region", { name: "Week view" }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Event details" })).toBeVisible();
  await page.keyboard.press("Tab");
  const drawn = await page.evaluate(() => {
    const el = document.activeElement as HTMLElement;
    return { panel: el.getAttribute("aria-label"), visible: el.matches(":focus-visible"), outline: getComputedStyle(el).outlineStyle };
  });
  expect(drawn).toEqual({ panel: "Event details", visible: true, outline: "solid" });
});

test("calendar a11y: in Day view the focus goes back to the event even when the click did not focus it", async ({ page }) => {
  await open(page, "calendar-day");
  const block = page.getByRole("group", { name: "Monday, 7 December 2026", exact: true }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true });
  // WebKit on macOS does not focus a clicked button: a click that leaves the focus where it was.
  await block.dispatchEvent("click");
  const panel = page.getByRole("region", { name: "Event details" });
  await expect(panel).toBeVisible();
  await panel.getByRole("button", { name: "Close details" }).dispatchEvent("click");
  await expect(panel).toHaveCount(0);
  await expect(block).toBeFocused();
});
