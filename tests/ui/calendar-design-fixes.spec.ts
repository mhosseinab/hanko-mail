// Design fixes: the agenda's chips and count, events over several days, calendar notices in a narrow
// window and in Settings, one message for a failed Connect, and the Notifications subtitle. Runs in
// tz-berlin and tz-la; the sample "now" is Thursday 10 December 2026, 10:30.
import { test, expect, type Page } from "@playwright/test";

type Fn = (...a: unknown[]) => Promise<unknown>;
type Account = { accountId: number; error: string | null; reconnect: boolean };
type State = Record<string, Fn> & { calendarStatus: string; calendarAccounts: Account[] | null; calendarEvents: { id: number; title: string; status: string }[] };
type Win = { hankomail: { backend: Record<string, Fn>; store: { getState: () => State; setState: (s: object) => void } }; calls: unknown[][] };

test.use({ locale: "en-GB" });

const agenda = (page: Page) => page.getByRole("region", { name: "Agenda view", exact: true });
const ready = (page: Page) => expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");

async function openAgenda(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-agenda&theme=light");
  await expect(agenda(page)).toBeVisible();
  await ready(page);
}

/** The agenda header's "N events", as a number. */
const count = async (page: Page) => Number((await agenda(page).getByText(/^\d+ events?$/).textContent())!.split(" ")[0]);

test("calendar design: the agenda's count leaves out cancelled events, as the day view does", async ({ page }) => {
  await openAgenda(page);
  const before = await count(page);
  expect(before).toBeGreaterThan(1);
  await page.evaluate(() => {
    const store = (window as unknown as Win).hankomail.store;
    store.setState({ calendarEvents: store.getState().calendarEvents.map((e) => (e.title === "Dentist" ? { ...e, status: "cancelled" } : e)) });
  });
  await expect(agenda(page).getByText(`${before - 1} events`, { exact: true })).toBeVisible();
});

test("calendar design: at 1440 px an agenda chip is no wider than 480 px", async ({ page }) => {
  await openAgenda(page);
  const chip = agenda(page).getByRole("button", { name: /^Roadmap review, / });
  const box = (await chip.boundingBox())!;
  expect(box.width).toBeLessThanOrEqual(480);
  expect(box.width).toBeGreaterThanOrEqual(200);
});

test("calendar design: a timed event over several days shows its dates in the agenda", async ({ page }) => {
  await openAgenda(page);
  await page.evaluate(() => {
    const store = (window as unknown as Win).hankomail.store;
    const [first] = store.getState().calendarEvents;
    const at = (d: number, h: number) => new Date(2026, 11, d, h).getTime() / 1000;
    const trip = { ...first, id: 9001, title: "Night train", location: "", videoUrl: null, startDate: null, endDate: null, startUtc: at(10, 20), endUtc: at(12, 9), status: "confirmed" };
    store.setState({ calendarEvents: [...store.getState().calendarEvents, trip] });
  });
  const row = agenda(page).getByRole("group", { name: "Friday, 11 December 2026", exact: true }).getByRole("listitem").filter({ hasText: "Night train" });
  await expect(row).toContainText("Thu 10 Dec, 20:00 – Sat 12 Dec, 09:00");
});

const setAccounts = (page: Page, change: Partial<Account>) =>
  page.evaluate((change) => {
    const store = (window as unknown as Win).hankomail.store;
    store.setState({ calendarAccounts: store.getState().calendarAccounts!.map((a) => (a.accountId === 2 ? { ...a, ...change } : a)) });
  }, change);

async function openNarrow(page: Page) {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?screen=narrow-calendar&theme=light");
  await expect(agenda(page)).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarAccounts?.length ?? 0)).toBe(2);
}

test("calendar design: in a narrow window a lost grant shows a notice with Reconnect calendar", async ({ page }) => {
  await openNarrow(page);
  await setAccounts(page, { reconnect: true, error: "The calendar's access for this account has ended." });
  const notice = page.getByRole("alert").filter({ hasText: "Work" });
  await expect(notice).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = [];
    w.hankomail.backend.connectCalendar = (...a: unknown[]) => (w.calls.push(a), new Promise(() => {}));
  });
  await notice.getByRole("button", { name: "Reconnect calendar" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).calls.map((c) => c[0]))).toEqual([2]);
});

test("calendar design: in a narrow window a sync error shows a notice", async ({ page }) => {
  await openNarrow(page);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await setAccounts(page, { error: "The calendar server did not answer." });
  await expect(page.getByRole("alert").filter({ hasText: "Work" })).toContainText("The calendar server did not answer.");
});

test("calendar design: a sync error in a Settings row is announced", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-accounts&theme=light");
  const work = page.getByRole("group", { name: "Calendar for Work" });
  await expect(work).toBeVisible();
  await setAccounts(page, { error: "The calendar server did not answer." });
  await expect(work.getByRole("alert")).toHaveText("The calendar server did not answer.");
});

test("calendar design: a failed Connect from the empty calendar says why once", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-empty&theme=light");
  const empty = page.getByRole("region", { name: "Connect a calendar" });
  await expect(empty).toBeVisible();
  await page.evaluate(() => void ((window as unknown as Win).hankomail.backend.connectCalendar = () => Promise.reject("The browser window was closed before access was allowed.")));
  await empty.getByRole("group", { name: "Work" }).getByRole("button", { name: "Connect calendar" }).click();
  await expect(empty.getByRole("alert")).toContainText("The browser window was closed before access was allowed.");
  await expect(page.getByText("The browser window was closed before access was allowed.")).toHaveCount(1);
});

test("calendar design: the Notifications page says it covers calendar reminders", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-notifications&theme=light");
  await expect(page.getByRole("region", { name: "Settings" }).getByText("When HankoMail tells you about new mail and calendar reminders, and what it does in the background.", { exact: true })).toBeVisible();
});
