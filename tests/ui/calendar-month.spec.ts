// S6: the month view with "Up next", and two fixes carried from S5 (an open dialog keeps the
// calendar's keys; the header's search keeps its room with two panes).
// Runs in two time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026, 10:30.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { view: string; calendarMode: string; calendarAnchor: string | null; selectedEvent: number | null } } } };

// The design's dates read as in Britain: weeks from Monday, "7 – 13 December 2026".
test.use({ locale: "en-GB" });

const title = (page: Page) => page.getByRole("heading", { level: 2 }).first();
const state = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState());

async function openMonth(page: Page, width = 1440) {
  await page.setViewportSize({ width, height: 960 });
  await page.goto("/?screen=calendar-month&theme=light");
  await expect(page.getByRole("navigation", { name: "Calendars" })).toBeVisible();
}

test("calendar month: with the shortcuts sheet open, the calendar's keys do nothing", async ({ page }) => {
  await openMonth(page);
  // Nothing focused, as after a click on an empty part of the window.
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press("?");
  const sheet = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  await expect(sheet).toBeVisible();
  const before = await state(page);
  for (const key of ["j", "k", "ArrowRight", "t", "d", "w", "a"]) await page.keyboard.press(key);
  await page.keyboard.press("g");
  await page.keyboard.press("m");
  // Also with the focus on the sheet itself rather than on its Close button.
  await sheet.evaluate((d) => (d.setAttribute("tabindex", "-1"), (d as HTMLElement).focus()));
  for (const key of ["j", "d"]) await page.keyboard.press(key);
  await page.keyboard.press("g");
  await page.keyboard.press("m");
  await expect(sheet).toBeVisible();
  const after = await state(page);
  expect({ view: after.view, mode: after.calendarMode, anchor: after.calendarAnchor }).toEqual({ view: "calendar", mode: before.calendarMode, anchor: before.calendarAnchor });
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0);
  await page.keyboard.press("j");
  await expect(title(page)).toHaveText("January 2027");
});

for (const width of [700, 720, 740, 800, 1099]) {
  test(`calendar month: with two panes at ${width} px, / then typing shows the text in the search field`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await page.goto("/?screen=shell&theme=light");
    await expect(page.getByRole("region", { name: "Messages" })).toBeVisible();
    await expect(page.getByRole("radiogroup", { name: "Mail or calendar" })).toBeVisible();
    await page.locator("body").click({ position: { x: width / 2, y: 500 } });
    await page.keyboard.press("/");
    await page.keyboard.type("invoice");
    const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
    await expect(field).toBeFocused();
    await expect(field).toHaveValue("invoice");
    await expect(field).toBeVisible();
    const box = (await field.boundingBox())!;
    expect(box.width).toBeGreaterThanOrEqual(100);
    expect(box.x + box.width).toBeLessThanOrEqual(width);
    expect(await page.evaluate(() => document.scrollingElement!.scrollWidth - innerWidth)).toBe(0);
  });
}

// The month view (frame 32): December 2026 begins on a Tuesday and takes five weeks from Monday 30 November.
const month = (page: Page) => page.getByRole("grid", { name: "December 2026" });
const cell = (page: Page, date: string) => page.getByRole("gridcell", { name: date, exact: true });
const upNext = (page: Page) => page.getByRole("region", { name: "Up next", exact: true });

test("calendar month: the grid has 35 or 42 days, with the days of other months muted", async ({ page }) => {
  await openMonth(page);
  await expect(month(page).getByRole("gridcell")).toHaveCount(35);
  await expect(month(page).getByRole("columnheader")).toHaveText(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]);
  await expect(cell(page, "Monday, 30 November 2026")).toHaveAttribute("data-outside", "true");
  await expect(cell(page, "Tuesday, 1 December 2026")).not.toHaveAttribute("data-outside", "true");
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Previous" }).click();
  // November 2026 begins on a Sunday: six weeks.
  await expect(page.getByRole("grid", { name: "November 2026" }).getByRole("gridcell")).toHaveCount(42);
});

test("calendar month: today is marked", async ({ page }) => {
  await openMonth(page);
  await expect(cell(page, "Thursday, 10 December 2026").getByRole("button", { name: "Thursday, 10 December 2026" })).toHaveAttribute("aria-current", "date");
  await expect(month(page).locator("[aria-current=date]")).toHaveCount(1);
});

test("calendar month: events show as chips with their times, and a click selects one", async ({ page }) => {
  await openMonth(page);
  const thursday = cell(page, "Thursday, 10 December 2026");
  await expect(thursday.getByRole("button", { name: /Roadmap review/ })).toContainText("10:00");
  const lantern = cell(page, "Tuesday, 8 December 2026").getByRole("button", { name: /Lantern Day/ });
  await expect(lantern).toBeVisible();
  await thursday.getByRole("button", { name: /Roadmap review/ }).click();
  await expect(thursday.getByRole("button", { name: /Roadmap review/ })).toHaveAttribute("aria-pressed", "true");
  expect((await state(page)).selectedEvent).not.toBeNull();
  await expect(title(page)).toHaveText("December 2026");
});

test("calendar month: the busy Friday shows +2 more, which opens the day", async ({ page }) => {
  await openMonth(page);
  // Tall enough for six lines a cell: one kept for the week's all-day lane, four events, "+2 more".
  await page.setViewportSize({ width: 1440, height: 1200 });
  const friday = cell(page, "Friday, 11 December 2026");
  await expect(friday.getByRole("button", { name: /^Standup/ })).toBeVisible();
  await expect(friday.getByRole("button", { name: /Team dinner/ })).toHaveCount(0);
  await friday.getByRole("button", { name: "+2 more" }).click();
  await expect(page.getByRole("region", { name: "Day view" })).toBeVisible();
  await expect(title(page)).toHaveText("Friday, 11 December 2026");
});

test("calendar month: a click on a day's empty space opens New event on that day", async ({ page }) => {
  await openMonth(page);
  await cell(page, "Wednesday, 16 December 2026").click({ position: { x: 100, y: 100 } });
  const dialog = page.getByRole("dialog", { name: "New event" });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel("Starts date")).toHaveValue("2026-12-16");
  await expect(dialog.getByRole("textbox", { name: "Starts time" })).toHaveValue("11:00");
  await expect(page.getByRole("grid", { name: "December 2026" })).toBeVisible();
});

test("calendar month: a click on a day's number opens it in day view", async ({ page }) => {
  await openMonth(page);
  await cell(page, "Wednesday, 16 December 2026").getByRole("button", { name: "Wednesday, 16 December 2026" }).click();
  await expect(page.getByRole("region", { name: "Day view" })).toBeVisible();
  await expect(title(page)).toHaveText("Wednesday, 16 December 2026");
});

test("calendar month: the all-day trip to Lisbon spans its days, across two weeks", async ({ page }) => {
  await openMonth(page);
  const width = async (date: string) => (await cell(page, date).boundingBox())!.width;
  const bars = month(page).getByRole("button", { name: /^Lisbon/ });
  await expect(bars).toHaveCount(2);
  // Saturday 12 and Sunday 13, then Monday 14 and Tuesday 15 (the end, Wednesday 16, is exclusive).
  const [first, second] = [(await bars.nth(0).boundingBox())!, (await bars.nth(1).boundingBox())!];
  const sat = (await cell(page, "Saturday, 12 December 2026").boundingBox())!;
  const mon = (await cell(page, "Monday, 14 December 2026").boundingBox())!;
  const two = (await width("Saturday, 12 December 2026")) + (await width("Sunday, 13 December 2026"));
  expect(Math.abs(first.x - sat.x)).toBeLessThan(12);
  expect(first.width).toBeGreaterThan(two - 24);
  expect(first.width).toBeLessThanOrEqual(two);
  expect(Math.abs(second.x - mon.x)).toBeLessThan(12);
  expect(second.width).toBeGreaterThan((await width("Monday, 14 December 2026")) + (await width("Tuesday, 15 December 2026")) - 24);
  expect(second.x + second.width).toBeLessThanOrEqual((await cell(page, "Wednesday, 16 December 2026").boundingBox())!.x);
});

test("calendar month: Up next lists the next four events in order", async ({ page }) => {
  await openMonth(page);
  const cards = upNext(page).getByRole("listitem");
  await expect(cards).toHaveCount(4);
  await expect(cards.nth(0)).toContainText("Today");
  await expect(cards.nth(0)).toContainText("Studio North call");
  await expect(cards.nth(0)).toContainText("Work");
  await expect(cards.nth(0)).toContainText("16:00 – 17:00");
  await expect(cards.nth(1)).toContainText("Dentist");
  await expect(cards.nth(1)).toContainText("16:30 – 17:15 · Elm Street Dental");
  await expect(cards.nth(2)).toContainText("Tomorrow");
  await expect(cards.nth(2)).toContainText("Standup");
  await expect(cards.nth(2)).toContainText("09:30 – 09:45 · Video call");
  await expect(cards.nth(3)).toContainText("Launch rehearsal");
  // Up next stays on what comes next when the month changes.
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Next" }).click();
  await expect(page.getByRole("grid", { name: "January 2027" })).toBeVisible();
  await expect(cards.nth(0)).toContainText("Studio North call");
});

test("calendar month: the arrow keys move the focused day and Enter opens it", async ({ page }) => {
  await openMonth(page);
  const today = cell(page, "Thursday, 10 December 2026").getByRole("button", { name: "Thursday, 10 December 2026" });
  await today.focus();
  await page.keyboard.press("ArrowRight");
  await expect(cell(page, "Friday, 11 December 2026").getByRole("button", { name: "Friday, 11 December 2026" })).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(cell(page, "Friday, 18 December 2026").getByRole("button", { name: "Friday, 18 December 2026" })).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowUp");
  await expect(cell(page, "Thursday, 10 December 2026").getByRole("button", { name: "Thursday, 10 December 2026" })).toBeFocused();
  // The arrows moved the focus, not the month.
  await expect(title(page)).toHaveText("December 2026");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("region", { name: "Day view" })).toBeVisible();
  await expect(title(page)).toHaveText("Thursday, 17 December 2026");
});

test("calendar month: one Tab stop for the days, on the shown day", async ({ page }) => {
  await openMonth(page);
  await expect(month(page).locator("button[tabindex='0'][aria-label$='2026']")).toHaveCount(1);
  await expect(month(page).locator("button[tabindex='0'][aria-label$='2026']")).toHaveAttribute("aria-label", "Thursday, 10 December 2026");
});

test("calendar month: with every calendar hidden the grid stays and Up next says Nothing coming up", async ({ page }) => {
  await openMonth(page);
  const nav = page.getByRole("navigation", { name: "Calendars" });
  for (const name of ["Personal", "Family", "Holidays in Germany", "Work"]) await nav.getByRole("checkbox", { name, exact: true }).click();
  await expect(upNext(page)).toContainText("Nothing coming up");
  await expect(month(page).getByRole("gridcell")).toHaveCount(35);
  await expect(cell(page, "Friday, 11 December 2026").getByRole("button", { name: /Standup/ })).toHaveCount(0);
  for (const name of ["Personal", "Family", "Holidays in Germany", "Work"]) await nav.getByRole("checkbox", { name, exact: true }).click();
});

test("calendar month: while events load the grid shows a skeleton; a failure shows Retry", async ({ page }) => {
  await openMonth(page);
  await expect(cell(page, "Thursday, 10 December 2026").getByRole("button", { name: /Roadmap review/ })).toBeVisible();
  await page.evaluate(() => {
    const b = (window as unknown as { hankomail: { backend: Record<string, unknown> } }).hankomail.backend;
    const real = b.listEvents;
    (window as unknown as { realList: unknown }).realList = real;
    b.listEvents = () => new Promise(() => {});
  });
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Next" }).click();
  const january = page.getByRole("grid", { name: "January 2027" });
  await expect(january).toHaveAttribute("aria-busy", "true");
  await expect(january.getByRole("gridcell")).toHaveCount(35);
  await expect(january.getByRole("button", { name: /Christmas|Haircut|New Year/ })).toHaveCount(0);
  await page.evaluate(() => {
    const b = (window as unknown as { hankomail: { backend: Record<string, unknown> } }).hankomail.backend;
    b.listEvents = () => Promise.reject("The events could not be listed.");
  });
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Previous" }).click();
  const alert = page.getByRole("region", { name: "Month view" }).getByRole("alert");
  await expect(alert).toContainText("could not be loaded");
  await page.evaluate(() => {
    const w = window as unknown as { hankomail: { backend: Record<string, unknown> }; realList: unknown };
    w.hankomail.backend.listEvents = w.realList;
  });
  await alert.getByRole("button", { name: "Retry" }).click();
  await expect(alert).toHaveCount(0);
  await expect(cell(page, "Thursday, 10 December 2026").getByRole("button", { name: /Roadmap review/ })).toBeVisible();
});

test("calendar month: when Up next cannot be loaded it says so, and Retry brings it back", async ({ page }) => {
  await openMonth(page);
  await expect(upNext(page).getByRole("listitem")).toHaveCount(4);
  await page.evaluate(() => {
    const w = window as unknown as { hankomail: { backend: Record<string, unknown> }; realList: unknown };
    w.realList = w.hankomail.backend.listEvents;
    w.hankomail.backend.listEvents = () => Promise.reject("The events could not be listed.");
  });
  // Hiding and showing a calendar lists the events again, both times without success.
  const nav = page.getByRole("navigation", { name: "Calendars" });
  await nav.getByRole("checkbox", { name: "Work", exact: true }).click();
  await nav.getByRole("checkbox", { name: "Work", exact: true }).click();
  const alert = page.getByRole("region", { name: "Month view" }).getByRole("alert");
  await expect(alert).toContainText("could not be loaded");
  await expect(upNext(page)).toContainText("Up next could not be loaded");
  await expect(upNext(page)).not.toContainText("Nothing coming up");
  await page.evaluate(() => {
    const w = window as unknown as { hankomail: { backend: Record<string, unknown> }; realList: unknown };
    w.hankomail.backend.listEvents = w.realList;
  });
  await alert.getByRole("button", { name: "Retry" }).click();
  await expect(alert).toHaveCount(0);
  await expect(upNext(page).getByRole("listitem")).toHaveCount(4);
  await expect(upNext(page).getByRole("listitem").nth(0)).toContainText("Studio North call");
});

test("calendar month: an Up next card shows a map pin for a place and a camera for a video call", async ({ page }) => {
  await openMonth(page);
  const cards = upNext(page).getByRole("listitem");
  await expect(cards.nth(1)).toContainText("Dentist");
  await expect(cards.nth(1).locator("[data-icon]")).toHaveAttribute("data-icon", "map-pin");
  await expect(cards.nth(2)).toContainText("Standup");
  await expect(cards.nth(2).locator("[data-icon]")).toHaveAttribute("data-icon", "video");
  // Neither a place nor a call: the clock.
  await expect(cards.nth(0).locator("[data-icon]")).toHaveAttribute("data-icon", "clock");
});

test("calendar month: +N more is named with the count and the day", async ({ page }) => {
  await openMonth(page);
  await page.setViewportSize({ width: 1440, height: 1200 });
  const more = cell(page, "Friday, 11 December 2026").getByRole("button", { name: "+2 more events on Friday 11 December", exact: true });
  await expect(more).toBeVisible();
  await expect(more).toHaveText("+2 more");
});
