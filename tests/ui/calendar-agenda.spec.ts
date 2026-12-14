// S8: the agenda — the events of 30 days from today, grouped by day, with "Load more". Runs in two
// time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026, 10:30.
import { test, expect, type Page } from "@playwright/test";

type Store = { getState: () => { calendarStatus: string } };
type Win = { hankomail: { store: Store } };

test.use({ locale: "en-GB" });

const agenda = (page: Page) => page.getByRole("region", { name: "Agenda view", exact: true });
const day = (page: Page, label: string) => agenda(page).getByRole("group", { name: label, exact: true });
const rows = (page: Page, label: string) => day(page, label).getByRole("listitem");
const title = (page: Page) => page.getByRole("heading", { level: 2 }).first();
const toolbar = (page: Page) => page.getByRole("toolbar", { name: "Calendar" });
const status = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus);

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-agenda&theme=light");
  await expect(agenda(page)).toBeVisible();
  await expect.poll(() => status(page)).toBe("ready");
}

test("calendar agenda: 30 days from today, grouped by day, days without events left out", async ({ page }) => {
  await open(page);
  await expect(title(page)).toHaveText("10 December 2026 – 8 January 2027");
  const groups = agenda(page).getByRole("group");
  await expect(groups.first()).toHaveAccessibleName("Thursday, 10 December 2026");
  await expect(day(page, "Thursday, 10 December 2026")).toContainText("Today");
  await expect(rows(page, "Thursday, 10 December 2026")).toHaveCount(4);
  await expect(rows(page, "Thursday, 10 December 2026").nth(1)).toContainText("Roadmap review");
  await expect(rows(page, "Friday, 11 December 2026")).toHaveCount(6);
  await expect(day(page, "Friday, 11 December 2026")).toContainText("Tomorrow");
  // Nothing on Thursday 17 December: no group for it.
  await expect(day(page, "Thursday, 17 December 2026")).toHaveCount(0);
  await expect(groups.last()).toHaveAccessibleName("Friday, 1 January 2027");
});

test("calendar agenda: a row shows the time, the calendar's colour, the title and the place", async ({ page }) => {
  await open(page);
  const dentist = rows(page, "Thursday, 10 December 2026").nth(3);
  await expect(dentist).toContainText("16:30 – 17:15");
  await expect(dentist).toContainText("Dentist");
  await expect(dentist).toContainText("Elm Street Dental");
  const chip = dentist.getByRole("button", { name: "Dentist, 16:30 – 17:15, Personal, Elm Street Dental", exact: true });
  const roadmap = rows(page, "Thursday, 10 December 2026").nth(1).getByRole("button", { name: /^Roadmap review, 10:00 – 11:00, Work$/ });
  const ground = (l: typeof chip) => l.evaluate((b) => getComputedStyle(b).backgroundColor);
  expect(await ground(chip)).not.toBe("rgba(0, 0, 0, 0)");
  expect(await ground(chip)).not.toBe(await ground(roadmap));
  await chip.click();
  await expect(chip).toHaveAttribute("aria-pressed", "true");
});

test("calendar agenda: all-day events come first in their day and say All day", async ({ page }) => {
  await open(page);
  const saturday = rows(page, "Saturday, 12 December 2026");
  await expect(saturday).toHaveCount(2);
  await expect(saturday.first()).toContainText("All day");
  await expect(saturday.first()).toContainText("Lisbon");
  await expect(saturday.nth(1)).toContainText("07:15 – 10:05");
  await expect(saturday.nth(1)).toContainText("Flight to Lisbon");
  const monday = rows(page, "Monday, 14 December 2026");
  await expect(monday.first()).toContainText("Lisbon");
  await expect(monday.nth(1)).toContainText("Standup");
});

test("calendar agenda: Load more lists 30 days more", async ({ page }) => {
  await open(page);
  await toolbar(page).getByRole("button", { name: "Previous" }).click();
  await expect(title(page)).toHaveText("10 November – 9 December 2026");
  await expect.poll(() => status(page)).toBe("ready");
  await expect(agenda(page).getByRole("group").last()).toHaveAccessibleName("Wednesday, 9 December 2026");
  await expect(day(page, "Thursday, 10 December 2026")).toHaveCount(0);
  await agenda(page).getByRole("button", { name: "Load more" }).click();
  await expect(title(page)).toHaveText("10 November 2026 – 8 January 2027");
  await expect(rows(page, "Thursday, 10 December 2026")).toHaveCount(4);
  await expect(agenda(page).getByRole("group").last()).toHaveAccessibleName("Friday, 1 January 2027");
  // Moving on starts again at 30 days.
  await toolbar(page).getByRole("button", { name: "Today" }).click();
  await expect(title(page)).toHaveText("10 December 2026 – 8 January 2027");
});

test("calendar agenda: with no events in the days listed it says so, and Load more still looks further", async ({ page }) => {
  await open(page);
  await toolbar(page).getByRole("button", { name: "Next" }).click();
  await expect(title(page)).toHaveText("9 January – 7 February 2027");
  await expect(agenda(page).getByText("No events in the next 30 days", { exact: true })).toBeVisible();
  await expect(agenda(page).getByRole("group")).toHaveCount(0);
  await agenda(page).getByRole("button", { name: "Load more" }).click();
  await expect(title(page)).toHaveText("9 January – 9 March 2027");
  await expect(agenda(page).getByText("No events in the next 60 days", { exact: true })).toBeVisible();
});

// The narrow window (one pane, under 700 px) shows the agenda only, without the view switch.
const views = (page: Page) => toolbar(page).getByRole("radiogroup", { name: "View" });
const whole = (page: Page) => title(page).evaluate((el) => {
  const clipped = (n: Element | null): boolean => !!n && n !== document.body && ((n.scrollWidth > n.clientWidth && getComputedStyle(n).overflowX !== "visible") || clipped(n.parentElement));
  return el.getBoundingClientRect().right <= window.innerWidth && el.scrollWidth <= el.clientWidth && !clipped(el.parentElement);
});

test("calendar agenda: a narrow window shows the agenda only, with no view switch and the title whole", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?screen=narrow-calendar&theme=light");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Calendar");
  await expect(agenda(page)).toBeVisible();
  await expect(page.getByRole("region", { name: "Month view", exact: true })).toHaveCount(0);
  await expect(title(page)).toHaveText("10 December 2026 – 8 January 2027");
  expect(await whole(page)).toBe(true);
  await expect(views(page)).toHaveCount(0);
  await expect(rows(page, "Thursday, 10 December 2026")).toHaveCount(4);
  // The view keys do not leave the agenda.
  await agenda(page).click({ position: { x: 5, y: 5 } });
  await page.keyboard.press("w");
  await expect(agenda(page)).toBeVisible();
});

test("calendar agenda: going narrow and wide again brings back the view the user had", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-week&theme=light");
  await expect(page.getByRole("region", { name: "Week view", exact: true })).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(agenda(page)).toBeVisible();
  await expect(views(page)).toHaveCount(0);
  await page.setViewportSize({ width: 1440, height: 960 });
  await expect(page.getByRole("region", { name: "Week view", exact: true })).toBeVisible();
  await expect(views(page).getByRole("radio", { name: "Week" })).toHaveAttribute("aria-checked", "true");
  await expect(title(page)).toHaveText("7 – 13 December 2026");
});

/** Records the days each listEvents call spans, from now on. */
const recordRanges = (page: Page) => page.evaluate(() => {
  const w = window as unknown as { hankomail: { backend: Record<string, (...a: number[]) => Promise<unknown>> }; spans: number[] };
  w.spans = [];
  const real = w.hankomail.backend.listEvents.bind(w.hankomail.backend);
  w.hankomail.backend.listEvents = (from: number, to: number) => (w.spans.push(Math.round((to - from) / 86400)), real(from, to));
});
const ranges = (page: Page) => page.evaluate(() => (window as unknown as { spans: number[] }).spans);

test("calendar agenda: in a narrow window the view keys do nothing, and Load more is kept", async ({ page }) => {
  await page.setViewportSize({ width: 600, height: 800 });
  await page.goto("/?screen=narrow-calendar&theme=light");
  await expect(agenda(page)).toBeVisible();
  await expect.poll(() => status(page)).toBe("ready");
  await agenda(page).getByRole("button", { name: "Load more" }).click();
  await expect(title(page)).toHaveText("10 December 2026 – 7 February 2027");
  await expect.poll(() => status(page)).toBe("ready");
  await recordRanges(page);
  await agenda(page).click({ position: { x: 5, y: 5 } });
  for (const key of ["w", "d", "m"]) await page.keyboard.press(key);
  await page.waitForTimeout(300);
  await expect(title(page)).toHaveText("10 December 2026 – 7 February 2027");
  expect(await ranges(page)).toEqual([]);
  // The shortcuts list does not offer them either.
  await page.keyboard.press("?");
  const sheet = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(sheet.getByText("Go to today", { exact: true })).toBeVisible();
  for (const row of ["Day view", "Week view", "Month view"]) await expect(sheet.getByText(row, { exact: true })).toHaveCount(0);
});

test("calendar agenda: a view key pressed while narrow does not change the view widening brings back", async ({ page }) => {
  await open(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(views(page)).toHaveCount(0);
  await agenda(page).click({ position: { x: 5, y: 5 } });
  await page.keyboard.press("w");
  await page.setViewportSize({ width: 1440, height: 960 });
  await expect(views(page).getByRole("radio", { name: "Agenda" })).toHaveAttribute("aria-checked", "true");
  await expect(agenda(page)).toBeVisible();
});

test("calendar agenda: opening the calendar in a narrow window never lists the month's range", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?screen=shell&theme=light");
  await expect(page.getByRole("list", { name: "Message list" })).toBeVisible();
  await recordRanges(page);
  await page.locator("body").press("g");
  await page.locator("body").press("c");
  await expect(agenda(page)).toBeVisible();
  await expect.poll(() => status(page)).toBe("ready");
  // 60 days is "Up next"; the calendar's own range is the agenda's 30 days only (listed twice in
  // development, where React runs effects twice), never the month's 35.
  const own = (await ranges(page)).filter((d) => d !== 60);
  expect(own.length).toBeGreaterThan(0);
  expect(own.filter((d) => d !== 30)).toEqual([]);
});

test("calendar agenda: at 390 px a row's place can be read in full", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?screen=narrow-calendar&theme=light");
  const place = agenda(page).getByText("Elm Street Dental", { exact: true });
  await expect(place).toBeVisible();
  const fits = await place.evaluate((el) => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().right <= window.innerWidth);
  expect(fits).toBe(true);
});
