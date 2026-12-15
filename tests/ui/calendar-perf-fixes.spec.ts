// What opening the calendar asks the backend for: "Up next" no more often than the shown range, and
// a window that is narrow from the start never the month's range.
// Runs in two time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026, 10:30.
import { test, expect, type Page } from "@playwright/test";

type Store = { getState: () => { calendarStatus: string } };
type Spans = { spans: number[]; hankomail: { store: Store } };

test.use({ locale: "en-GB" });

/** Records the days each listEvents call spans, from the page's first call on. */
const recordFromStart = (page: Page) => page.addInitScript(() => {
  const w = window as unknown as { spans: number[] };
  w.spans = [];
  let handle: unknown;
  Object.defineProperty(window, "hankomail", {
    configurable: true,
    get: () => handle,
    set: (value: { backend: { listEvents: (from: number, to: number) => Promise<unknown> } }) => {
      const real = value.backend.listEvents.bind(value.backend);
      value.backend.listEvents = (from, to) => (w.spans.push(Math.round((to - from) / 86400)), real(from, to));
      handle = value;
    },
  });
});

const settled = async (page: Page) => {
  await expect.poll(() => page.evaluate(() => (window as unknown as Spans).hankomail.store.getState().calendarStatus)).toBe("ready");
  await page.waitForTimeout(500);
  return page.evaluate(() => (window as unknown as Spans).spans);
};

test("calendar: opening the month lists Up next as often as the month, not once more", async ({ page }) => {
  await recordFromStart(page);
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-month&theme=light");
  await expect(page.getByRole("region", { name: "Up next" })).toBeVisible();
  const spans = await settled(page);
  const upNext = spans.filter((d) => d === 60).length;
  const month = spans.filter((d) => d !== 60).length;
  expect(month).toBeGreaterThan(0);
  expect(upNext).toBe(month);
});

test("calendar: a window narrow from the start lists the agenda's range only", async ({ page }) => {
  await recordFromStart(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?screen=narrow-calendar&theme=light");
  await expect(page.getByRole("region", { name: "Agenda view", exact: true })).toBeVisible();
  const own = (await settled(page)).filter((d) => d !== 60);
  expect(own.length).toBeGreaterThan(0);
  expect(own.filter((d) => d !== 30)).toEqual([]);
});
