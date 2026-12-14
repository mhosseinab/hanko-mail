// S7: the week and day views (frames 34 and 35). Runs in two time zones (tz-berlin, tz-la); the
// sample "now" is Thursday 10 December 2026, 10:30, and the sample week is Monday 7 to Sunday 13.
import { test, expect, type Page } from "@playwright/test";

type Event = { id: number; calendarId: number; title: string; startUtc: number | null; endUtc: number | null; startDate: string | null; endDate: string | null };
type Store = { getState: () => { calendarMode: string; selectedEvent: number | null; calendarStatus: string; calendarEvents: Event[] }; setState: (s: object) => void };
type Win = { hankomail: { store: Store } };

// The design's dates read as in Britain: weeks from Monday, 24-hour times.
test.use({ locale: "en-GB" });

const state = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState());
const view = (page: Page, name: "Week" | "Day") => page.getByRole("region", { name: `${name} view`, exact: true });
const column = (page: Page, date: string) => page.getByRole("group", { name: date, exact: true });
const box = async (l: ReturnType<Page["locator"]>) => (await l.boundingBox())!;

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  await expect(page.getByRole("navigation", { name: "Calendars" })).toBeVisible();
  await expect.poll(async () => (await state(page)).calendarStatus).toBe("ready");
}

test("calendar week: Thursday's 16:00 and 16:30 events sit side by side at half width each", async ({ page }) => {
  await open(page, "calendar-week");
  const thursday = column(page, "Thursday, 10 December 2026");
  const col = await box(thursday);
  const studio = await box(thursday.getByRole("button", { name: /^Studio North call, / }));
  const dentist = await box(thursday.getByRole("button", { name: /^Dentist, / }));
  for (const b of [studio, dentist]) {
    expect(b.width).toBeGreaterThan(col.width / 2 - 12);
    expect(b.width).toBeLessThanOrEqual(col.width / 2);
  }
  expect(dentist.x).toBeGreaterThanOrEqual(studio.x + studio.width);
  expect(dentist.y).toBeGreaterThan(studio.y);
  // Side by side, a block shows its start time only.
  await expect(thursday.getByRole("button", { name: /^Dentist, / })).toHaveText("Dentist16:30");
  // A block alone takes the column's width.
  const roadmap = await box(thursday.getByRole("button", { name: /^Roadmap review, / }));
  expect(roadmap.width).toBeGreaterThan(col.width - 12);
});

test("calendar week: a block's name is its title, time and calendar; a short one shows its time and title on one line", async ({ page }) => {
  await open(page, "calendar-week");
  const standup = column(page, "Monday, 7 December 2026").getByRole("button", { name: "Standup, 09:30 – 09:45, Work", exact: true });
  await expect(standup).toHaveText("09:30 Standup");
  expect((await box(standup)).height).toBeLessThan(26);
  const lunch = column(page, "Monday, 7 December 2026").getByRole("button", { name: "Lunch with Priya, 12:30 – 13:15, Personal", exact: true });
  await expect(lunch).toContainText("Lunch with Priya");
  await expect(lunch).toContainText("12:30 – 13:15");
});

test("calendar week: the day header marks today, and the grid starts at 07:00 and scrolls inside the view", async ({ page }) => {
  await open(page, "calendar-week");
  const week = view(page, "Week");
  await expect(week.locator("[aria-current=date]")).toHaveCount(1);
  await expect(week.locator("[aria-current=date]")).toHaveAccessibleName("Thursday, 10 December 2026");
  const monday = column(page, "Monday, 7 December 2026");
  const top = (await box(monday)).y;
  // 07:00 is at the top of the scrolled grid: Standup at 09:30 is below it, Gym at 18:30 further down.
  const standup = await box(monday.getByRole("button", { name: /^Standup, / }));
  expect(standup.y).toBeGreaterThan(top);
  const pageScroll = await page.evaluate(() => document.scrollingElement!.scrollHeight - innerHeight);
  expect(pageScroll).toBe(0);
  const gym = await box(monday.getByRole("button", { name: /^Gym, / }));
  const hour = (gym.y - standup.y) / 9;
  expect(hour).toBeGreaterThan(40);
  // 07:00 is two and a half hours above the standup, near the top of the scrolled grid.
  const seven = standup.y - 2.5 * hour;
  const scroller = await box(page.getByTestId("time-grid-scroll"));
  expect(seven - scroller.y).toBeGreaterThanOrEqual(0);
  expect(seven - scroller.y).toBeLessThan(16);
});

test("calendar week: the all-day trip spans Saturday and Sunday, and says how long it goes on", async ({ page }) => {
  await open(page, "calendar-week");
  const lisbon = view(page, "Week").getByRole("button", { name: /^Lisbon/ });
  await expect(lisbon).toHaveCount(1);
  await expect(lisbon).toHaveText("Lisbon · until Tue 15");
  const bar = await box(lisbon);
  const sat = await box(column(page, "Saturday, 12 December 2026"));
  const sun = await box(column(page, "Sunday, 13 December 2026"));
  expect(Math.abs(bar.x - sat.x)).toBeLessThan(8);
  expect(Math.abs(bar.x + bar.width - (sun.x + sun.width))).toBeLessThan(8);
  await expect(view(page, "Week").getByRole("button", { name: /^Lantern Day/ })).toBeVisible();
  await expect(view(page, "Week").getByText("All day", { exact: true })).toBeVisible();
});

test("calendar week: the now line sits on today's column only", async ({ page }) => {
  await open(page, "calendar-week");
  const now = view(page, "Week").getByRole("img", { name: /^Now/ });
  await expect(now).toHaveCount(1);
  await expect(now).toHaveAccessibleName("Now, 10:30");
  const line = await box(now.getByTestId("now-line"));
  const thu = await box(column(page, "Thursday, 10 December 2026"));
  expect(Math.abs(line.x - thu.x)).toBeLessThan(8);
  expect(line.width).toBeLessThanOrEqual(thu.width + 8);
  const roadmap = await box(column(page, "Thursday, 10 December 2026").getByRole("button", { name: /^Roadmap review, / }));
  // 10:30 is half way down the 10:00 to 11:00 block.
  expect(Math.abs(line.y - (roadmap.y + roadmap.height / 2))).toBeLessThan(4);
});

test("calendar week: a click selects a block; the arrows move between blocks in time order and Enter selects", async ({ page }) => {
  await open(page, "calendar-week");
  const thursday = column(page, "Thursday, 10 December 2026");
  await thursday.getByRole("button", { name: /^Roadmap review, / }).click();
  await expect(thursday.getByRole("button", { name: /^Roadmap review, / })).toHaveAttribute("aria-pressed", "true");
  const selected = (await state(page)).selectedEvent;
  expect(selected).not.toBeNull();
  await page.keyboard.press("ArrowDown");
  await expect(thursday.getByRole("button", { name: /^Studio North call, / })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(thursday.getByRole("button", { name: /^Dentist, / })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(column(page, "Friday, 11 December 2026").getByRole("button", { name: /^Standup, / })).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(thursday.getByRole("button", { name: /^Dentist, / })).toBeFocused();
  // The arrows stay in the grid: the week shown does not change.
  await expect(page.getByRole("heading", { level: 2 }).first()).toHaveText("7 – 13 December 2026");
  await page.keyboard.press("Enter");
  await expect(thursday.getByRole("button", { name: /^Dentist, / })).toHaveAttribute("aria-pressed", "true");
  expect((await state(page)).selectedEvent).not.toBe(selected);
});

test("calendar day: the header sums up the day, and the now line crosses the column on today only", async ({ page }) => {
  await open(page, "calendar-day");
  const day = view(page, "Day");
  await expect(day.getByText("5 events · 3 hours busy")).toBeVisible();
  // Monday has no all-day events: day view leaves the all-day row out.
  await expect(day.getByText("All day", { exact: true })).toHaveCount(0);
  await expect(day.getByRole("img", { name: /^Now/ })).toHaveCount(0);
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Next" }).click();
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Next" }).click();
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Next" }).click();
  await expect(page.getByRole("heading", { level: 2 }).first()).toHaveText("Thursday, 10 December 2026");
  // Standup 15 min, Roadmap review 60, Studio North call and Dentist together 16:00–17:15.
  await expect(day.getByText("4 events · 2 hours 30 minutes busy")).toBeVisible();
  const line = await box(day.getByRole("img", { name: "Now, 10:30" }).getByTestId("now-line"));
  const col = await box(column(page, "Thursday, 10 December 2026"));
  expect(line.width).toBeGreaterThan(col.width - 8);
});

test("calendar day: a click on a block selects it, with the selected style", async ({ page }) => {
  await open(page, "calendar-day");
  const review = column(page, "Monday, 7 December 2026").getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true });
  await expect(review).toHaveAttribute("aria-pressed", "false");
  await review.click();
  await expect(review).toHaveAttribute("aria-pressed", "true");
  expect(await review.evaluate((b) => getComputedStyle(b).boxShadow)).not.toBe("none");
  expect(await column(page, "Monday, 7 December 2026").getByRole("button", { name: /^Gym, / }).evaluate((b) => getComputedStyle(b).boxShadow)).toBe("none");
});

// The day the clocks go back in the project's zone: Berlin on 25 October 2026 (02:00–03:00 twice),
// Los Angeles on 1 November 2026 (01:00–02:00 twice). Four hour-long events in a row, made up here.
const fallBack = (project: string) => (project === "tz-la" ? { day: "2026-11-01", first: Date.UTC(2026, 10, 1, 7), label: "Sunday, 1 November 2026" } : { day: "2026-10-25", first: Date.UTC(2026, 9, 24, 23), label: "Sunday, 25 October 2026" });

test("calendar day: on the day the clocks go back, the repeated hour leaves no gap between blocks", async ({ page }, info) => {
  const { day, first, label } = fallBack(info.project.name);
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=calendar-dst&theme=light`);
  await expect.poll(async () => (await state(page)).calendarStatus).toBe("ready");
  await page.evaluate(({ day, first }) => {
    const store = (window as unknown as Win).hankomail.store;
    const base = { seriesId: null, location: "", description: "", descriptionIsHtml: false, zone: null, status: "confirmed", busy: true, private: false, organizer: "", myResponse: null, videoUrl: null, reminderMinutes: null, attendees: [] };
    const s = first / 1000;
    const hour = (n: number) => ({ ...base, id: 900 + n, calendarId: 1, title: `Block ${n + 1}`, startUtc: s + n * 3600, endUtc: s + (n + 1) * 3600, startDate: null, endDate: null });
    store.setState({ calendarAnchor: day, calendarEvents: [0, 1, 2, 3].map(hour) });
  }, { day, first });
  const col = column(page, label);
  const block = async (n: number) => box(col.getByRole("button", { name: new RegExp(`^Block ${n}, `) }));
  const [b1, b2, b3, b4] = [await block(1), await block(2), await block(3), await block(4)];
  // Block 2 is the first pass of the repeated hour, block 3 the second: drawn side by side in it.
  expect(Math.abs(b1.y + b1.height - b2.y)).toBeLessThan(3);
  expect(Math.abs(b2.y - b3.y)).toBeLessThan(1);
  expect(b3.x).toBeGreaterThan(b2.x);
  expect(Math.abs(b3.y + b3.height - b4.y)).toBeLessThan(3);
  for (const b of [b1, b2, b3, b4]) expect(Math.abs(b.height - b1.height)).toBeLessThan(1);
});

test("calendar week: an event across midnight shows its days with its times, on both days", async ({ page }) => {
  await open(page, "calendar-week");
  await page.evaluate(() => {
    const store = (window as unknown as Win).hankomail.store;
    const night = { ...store.getState().calendarEvents.find((e) => e.startUtc !== null)!, id: 950, title: "Night train",
      startUtc: new Date(2026, 11, 12, 22, 0).getTime() / 1000, endUtc: new Date(2026, 11, 13, 2, 0).getTime() / 1000 };
    store.setState({ calendarEvents: [...store.getState().calendarEvents, night] });
  });
  const name = /^Night train, Sat 22:00 – Sun 02:00, /;
  await expect(column(page, "Saturday, 12 December 2026").getByRole("button", { name })).toContainText("Sat 22:00 – Sun 02:00");
  await expect(column(page, "Sunday, 13 December 2026").getByRole("button", { name })).toContainText("Sat 22:00 – Sun 02:00");
});

// A selected chip or all-day bar draws the same ring as a selected block (box-shadow), not an outline the focus style hides.
const ringed = (l: ReturnType<Page["locator"]>) => l.evaluate((b) => getComputedStyle(b).boxShadow !== "none" || getComputedStyle(b).outlineStyle !== "none");

test("calendar week: a click on the all-day trip selects it, with a visible ring", async ({ page }) => {
  await open(page, "calendar-week");
  const lisbon = view(page, "Week").getByRole("button", { name: /^Lisbon/ });
  expect(await ringed(lisbon)).toBe(false);
  await lisbon.click();
  await expect(lisbon).toHaveAttribute("aria-pressed", "true");
  expect(await ringed(lisbon)).toBe(true);
});

test.describe("calendar month chips", () => {
  test("calendar month: a selected chip shows the same ring as a selected block", async ({ page }) => {
    await open(page, "calendar-month");
    const chip = page.getByRole("gridcell", { name: "Thursday, 10 December 2026", exact: true }).getByRole("button", { name: /Roadmap review/ });
    expect(await ringed(chip)).toBe(false);
    await chip.click();
    await expect(chip).toHaveAttribute("aria-pressed", "true");
    expect(await ringed(chip)).toBe(true);
  });
});

// Outside screen mode the clock runs: just after midnight the header's today moves with the now line.
test("calendar week: at midnight the header's today moves to the next day with the now line", async ({ page }, info) => {
  // 23:59 on Thursday 10 December 2026 in the project's zone.
  await page.clock.install({ time: info.project.name === "tz-la" ? Date.UTC(2026, 11, 11, 7, 59) : Date.UTC(2026, 11, 10, 22, 59) });
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/");
  await page.getByRole("radiogroup", { name: "Mail or calendar" }).getByRole("radio", { name: "Calendar" }).click();
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("radio", { name: "Week" }).click();
  const week = view(page, "Week");
  await expect(week.locator("[aria-current=date]")).toHaveAccessibleName("Thursday, 10 December 2026");
  await page.clock.runFor(2 * 60_000);
  // At 00:01 the line is above the scrolled-to 07:00, so it is there but out of sight.
  await expect(week.getByRole("img", { name: "Now, 00:01" })).toHaveCount(1);
  await expect(week.locator("[aria-current=date]")).toHaveAccessibleName("Friday, 11 December 2026");
});
