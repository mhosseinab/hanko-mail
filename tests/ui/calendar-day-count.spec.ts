// S8 (R-25): the day view's "N events" counts the day's all-day events too. Runs in two time zones
// (tz-berlin, tz-la); the sample week is Monday 7 to Sunday 13 December 2026, Lisbon all day Sat 12 to Tue 15.
import { test, expect, type Page } from "@playwright/test";

type Store = { getState: () => { calendarStatus: string }; setState: (s: object) => void };
type Win = { hankomail: { store: Store } };

test.use({ locale: "en-GB" });

const day = (page: Page) => page.getByRole("region", { name: "Day view", exact: true });

async function openDay(page: Page, anchor: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-day&theme=light");
  await expect(page.getByRole("navigation", { name: "Calendars" })).toBeVisible();
  await page.evaluate((anchor) => {
    const store = (window as unknown as Win).hankomail.store;
    (store.getState() as unknown as { showDay: (d: string) => void }).showDay(anchor);
  }, anchor);
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
}

test("calendar day: an all-day event alone counts as one event", async ({ page }) => {
  await openDay(page, "2026-12-13");
  await expect(page.getByRole("heading", { level: 2 }).first()).toHaveText("Sunday, 13 December 2026");
  await expect(day(page).getByRole("button", { name: /^Lisbon/ })).toBeVisible();
  await expect(day(page).getByText("1 event", { exact: true })).toBeVisible();
  await expect(day(page).getByText("No events")).toHaveCount(0);
});

test("calendar day: the count takes the all-day event with the timed ones; busy time stays the timed ones'", async ({ page }) => {
  await openDay(page, "2026-12-12");
  await expect(page.getByRole("heading", { level: 2 }).first()).toHaveText("Saturday, 12 December 2026");
  // Lisbon all day (free) and the 07:15 flight of 2 hours 50 minutes.
  await expect(day(page).getByText("2 events · 2 hours 50 minutes busy", { exact: true })).toBeVisible();
});

test("calendar day: a cancelled all-day event is not counted", async ({ page }) => {
  await openDay(page, "2026-12-13");
  await expect(day(page).getByText("1 event", { exact: true })).toBeVisible();
  await page.evaluate(() => {
    const store = (window as unknown as Win).hankomail.store;
    const events = (store.getState() as unknown as { calendarEvents: { title: string; status: string }[] }).calendarEvents;
    store.setState({ calendarEvents: events.map((e) => (e.title === "Lisbon" ? { ...e, status: "cancelled" } : e)) });
  });
  await expect(day(page).getByText("No events", { exact: true })).toBeVisible();
});
