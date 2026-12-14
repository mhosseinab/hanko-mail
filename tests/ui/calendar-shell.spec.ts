// S5: the Mail / Calendar switch, the calendar's sidebar and toolbar, and its shortcuts.
// Runs in two time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026, 10:30.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { folderId: number | null } } }; calls: unknown[][] };

// The design's dates read as in Britain: weeks from Monday, "7 – 13 December 2026".
test.use({ locale: "en-GB" });

const nav = (page: Page) => page.getByRole("navigation", { name: "Calendars" });
const title = (page: Page) => page.getByRole("heading", { level: 2 }).first();
const viewSwitch = (page: Page) => page.getByRole("radiogroup", { name: "Mail or calendar" }).first();

async function openShell(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=shell&theme=light");
  await expect(page.getByRole("navigation", { name: "Folders" })).toBeVisible();
}

async function openMonth(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-month&theme=light");
  await expect(nav(page)).toBeVisible();
}

test("calendar shell: the switch moves to the calendar and back to the same mail folder", async ({ page }) => {
  await openShell(page);
  await page.getByRole("navigation", { name: "Folders" }).getByRole("button", { name: "Flagged" }).click();
  const before = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().folderId);
  await viewSwitch(page).getByRole("radio", { name: "Calendar" }).click();
  await expect(nav(page)).toBeVisible();
  await expect(page.getByRole("navigation", { name: "Folders" })).toHaveCount(0);
  await expect(page.getByRole("region", { name: "Calendar", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "New event" })).toBeVisible();
  await expect(nav(page).getByText("All calendars up to date")).toBeVisible();
  await viewSwitch(page).getByRole("radio", { name: "Mail" }).click();
  await expect(page.getByRole("navigation", { name: "Folders" }).getByRole("button", { name: "Flagged" })).toHaveAttribute("aria-current", /.+/);
  expect(await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().folderId)).toBe(before);
  await expect(page.getByRole("region", { name: "Messages" })).toBeVisible();
});

test("calendar shell: the toolbar title follows Today, next and previous in each view", async ({ page }) => {
  await openMonth(page);
  const toolbar = page.getByRole("toolbar", { name: "Calendar" });
  const views = toolbar.getByRole("radiogroup", { name: "View" });
  const cases: [string, string, string, string][] = [
    ["Month", "December 2026", "January 2027", "November 2026"],
    ["Week", "7 – 13 December 2026", "14 – 20 December 2026", "30 November – 6 December 2026"],
    ["Day", "Thursday, 10 December 2026", "Friday, 11 December 2026", "Wednesday, 9 December 2026"],
    ["Agenda", "10 December 2026 – 8 January 2027", "9 January – 7 February 2027", "10 November – 9 December 2026"],
  ];
  for (const [mode, now, next, previous] of cases) {
    await views.getByRole("radio", { name: mode }).click();
    await expect(views.getByRole("radio", { name: mode })).toHaveAttribute("aria-checked", "true");
    await expect(page.getByRole("region", { name: `${mode} view` })).toBeVisible();
    await expect(title(page)).toHaveText(now);
    await toolbar.getByRole("button", { name: "Next" }).click();
    await expect(title(page)).toHaveText(next);
    await toolbar.getByRole("button", { name: "Today" }).click();
    await expect(title(page)).toHaveText(now);
    await toolbar.getByRole("button", { name: "Previous" }).click();
    await expect(title(page)).toHaveText(previous);
    await toolbar.getByRole("button", { name: "Today" }).click();
  }
});

test("calendar shell: the mini month marks today and a click moves the range", async ({ page }) => {
  await openMonth(page);
  const month = nav(page).getByRole("group", { name: "December 2026" });
  await expect(month.getByRole("button", { name: /10 December 2026/ })).toHaveAttribute("aria-current", "date");
  await page.getByRole("radiogroup", { name: "View" }).getByRole("radio", { name: "Week" }).click();
  await month.getByRole("button", { name: /22 December 2026/ }).click();
  await expect(title(page)).toHaveText("21 – 27 December 2026");
  await nav(page).getByRole("button", { name: "Next month" }).click();
  await expect(nav(page).getByRole("group", { name: "January 2027" })).toBeVisible();
});

test("calendar shell: calendars are grouped by account, and hiding one calls set_calendar_shown", async ({ page }) => {
  await openMonth(page);
  await expect(nav(page).getByRole("group", { name: "Personal · Gmail" }).getByRole("checkbox")).toHaveCount(3);
  await expect(nav(page).getByRole("group", { name: "Work · Microsoft" }).getByRole("checkbox")).toHaveCount(2);
  await expect(nav(page).getByRole("checkbox", { name: "Team absences" })).not.toBeChecked();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = [];
    const real = w.hankomail.backend.setCalendarShown.bind(w.hankomail.backend);
    w.hankomail.backend.setCalendarShown = (...a: unknown[]) => (w.calls.push(a), real(...a));
  });
  const family = nav(page).getByRole("checkbox", { name: "Family" });
  await expect(family).toBeChecked();
  await family.click();
  await expect(family).not.toBeChecked();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).calls)).toEqual([[2, false]]);
  await nav(page).getByRole("checkbox", { name: "Team absences" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).calls)).toEqual([[2, false], [5, true]]);
});

test("calendar shell: g c, g m, t, j, k, the arrows and d w m a", async ({ page }) => {
  await openShell(page);
  await page.locator("body").click({ position: { x: 700, y: 500 } });
  await page.keyboard.press("g");
  await page.keyboard.press("c");
  await expect(nav(page)).toBeVisible();
  await expect(title(page)).toHaveText("December 2026");
  await page.keyboard.press("w");
  await expect(title(page)).toHaveText("7 – 13 December 2026");
  await page.keyboard.press("j");
  await expect(title(page)).toHaveText("14 – 20 December 2026");
  await page.keyboard.press("ArrowRight");
  await expect(title(page)).toHaveText("21 – 27 December 2026");
  await page.keyboard.press("k");
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await expect(title(page)).toHaveText("30 November – 6 December 2026");
  await page.keyboard.press("t");
  await expect(title(page)).toHaveText("7 – 13 December 2026");
  await page.keyboard.press("d");
  await expect(title(page)).toHaveText("Thursday, 10 December 2026");
  await page.keyboard.press("a");
  await expect(page.getByRole("region", { name: "Agenda view" })).toBeVisible();
  await page.keyboard.press("m");
  await expect(title(page)).toHaveText("December 2026");
  await page.keyboard.press("g");
  await page.keyboard.press("m");
  await expect(page.getByRole("navigation", { name: "Folders" })).toBeVisible();
  // Back in mail, the calendar's single keys do nothing.
  await page.keyboard.press("j");
  await expect(nav(page)).toHaveCount(0);
  await page.keyboard.press("?");
  const sheet = page.getByRole("dialog", { name: "Keyboard shortcuts" });
  const calendar = sheet.getByRole("region", { name: "In the calendar" });
  for (const row of ["Go to today", "Next or previous period", "Day view", "Week view", "Month view", "Agenda"]) await expect(calendar.getByText(row, { exact: true })).toBeVisible();
  for (const row of ["Go to the calendar", "Go to mail"]) await expect(sheet.getByText(row, { exact: true })).toBeVisible();
});

test("calendar shell: the switch is reachable by Tab and announces its state", async ({ page }) => {
  await openShell(page);
  const mail = viewSwitch(page).getByRole("radio", { name: "Mail" });
  const calendar = viewSwitch(page).getByRole("radio", { name: "Calendar" });
  await expect(mail).toHaveAttribute("aria-checked", "true");
  await expect(calendar).toHaveAttribute("aria-checked", "false");
  let reached = false;
  for (let i = 0; i < 20 && !reached; i++) {
    await page.keyboard.press("Tab");
    reached = await mail.evaluate((el) => el === document.activeElement);
  }
  expect(reached).toBe(true);
  await page.keyboard.press("ArrowRight");
  await expect(nav(page)).toBeVisible();
  const now = viewSwitch(page).getByRole("radio", { name: "Calendar" });
  await expect(now).toBeFocused();
  await expect(now).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByRole("navigation", { name: "Folders" })).toBeVisible();
  await expect(viewSwitch(page).getByRole("radio", { name: "Mail" })).toBeFocused();
});

test("calendar shell: the calendar's keys work after a click on a toolbar button or a view", async ({ page }) => {
  await openMonth(page);
  const toolbar = page.getByRole("toolbar", { name: "Calendar" });
  await toolbar.getByRole("button", { name: "Next" }).click();
  await expect(title(page)).toHaveText("January 2027");
  await page.keyboard.press("t");
  await expect(title(page)).toHaveText("December 2026");
  await toolbar.getByRole("radiogroup", { name: "View" }).getByRole("radio", { name: "Week" }).click();
  await expect(title(page)).toHaveText("7 – 13 December 2026");
  await page.keyboard.press("j");
  await expect(title(page)).toHaveText("14 – 20 December 2026");
  // On a radio group the arrows still choose the next view, not the next period.
  await page.keyboard.press("ArrowRight");
  await expect(toolbar.getByRole("radio", { name: "Month" })).toHaveAttribute("aria-checked", "true");
  await expect(title(page)).toHaveText("December 2026");
  // With a modifier the key is not the calendar's.
  await page.keyboard.press("Alt+j");
  await expect(title(page)).toHaveText("December 2026");
  await toolbar.getByRole("button", { name: "Today" }).click();
  await page.keyboard.press("g");
  await page.keyboard.press("m");
  await expect(page.getByRole("navigation", { name: "Folders" })).toBeVisible();
});

test("calendar shell: g c opens the calendar after a click on a folder", async ({ page }) => {
  await openShell(page);
  await page.getByRole("navigation", { name: "Folders" }).getByRole("button", { name: "Flagged" }).click();
  await page.keyboard.press("g");
  await page.keyboard.press("c");
  await expect(nav(page)).toBeVisible();
});

test("calendar shell: with two panes the header holds the switch", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 800 });
  await page.goto("/?screen=shell&theme=light");
  await expect(page.getByRole("region", { name: "Messages" })).toBeVisible();
  await viewSwitch(page).getByRole("radio", { name: "Calendar" }).click();
  await expect(page.getByRole("region", { name: "Calendar", exact: true })).toBeVisible();
  await expect(title(page)).toHaveText("December 2026");
  await viewSwitch(page).getByRole("radio", { name: "Mail" }).click();
  await expect(page.getByRole("region", { name: "Messages" })).toBeVisible();
  await expect(page.getByRole("region", { name: "Calendar", exact: true })).toHaveCount(0);
});

test("calendar shell: at 600 px the top bar says Calendar and the title is whole", async ({ page }) => {
  await page.setViewportSize({ width: 600, height: 800 });
  await page.goto("/?screen=calendar-month&theme=light");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Calendar");
  await expect(title(page)).toHaveText("10 December 2026 – 8 January 2027");
  const whole = await title(page).evaluate((el) => {
    const box = el.getBoundingClientRect();
    const clipped = (n: Element | null): boolean => !!n && n !== document.body && ((n.scrollWidth > n.clientWidth && getComputedStyle(n).overflowX !== "visible") || clipped(n.parentElement));
    return box.right <= window.innerWidth && el.scrollWidth <= el.clientWidth && !clipped(el.parentElement);
  });
  expect(whole).toBe(true);
});

test("calendar shell: the mini month marks the shown day as chosen", async ({ page }) => {
  await openMonth(page);
  const month = nav(page).getByRole("group", { name: "December 2026" });
  await expect(month.getByRole("button", { name: /10 December 2026/ })).toHaveAttribute("aria-pressed", "true");
  await month.getByRole("button", { name: /22 December 2026/ }).click();
  await expect(month.getByRole("button", { name: /22 December 2026/ })).toHaveAttribute("aria-pressed", "true");
  await expect(month.getByRole("button", { name: /10 December 2026/ })).toHaveAttribute("aria-pressed", "false");
  await expect(month.getByRole("button", { name: /10 December 2026/ })).toHaveAttribute("aria-current", "date");
});
