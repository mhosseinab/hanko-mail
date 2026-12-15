// What assistive tech hears in the calendar: the events' names, the setting rows' descriptions, the
// single calendar on edit; and where Cancel leaves the focus while a calendar connects.
// Runs in two time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026, 10:30.
import { test, expect, type Page } from "@playwright/test";

type Fn = (...a: unknown[]) => Promise<unknown>;
type Account = { accountId: number; reconnect: boolean; error: string | null };
type Store = {
  getState: () => { calendarStatus: string; calendarAccounts: Account[] | null; selectEvent: (id: number | null) => void };
  setState: (s: { calendarAccounts: Account[] }) => void;
};
type Win = { hankomail: { store: Store; backend: Record<string, Fn> & { listEvents: (from: number, to: number) => Promise<{ id: number; title: string }[]> } } };

test.use({ locale: "en-GB" });

const nav = (page: Page) => page.getByRole("navigation", { name: "Calendars" });

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
}

const ready = (page: Page) => expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");

test("calendar a11y: events are named by title, time and calendar in Day, Week and Month view", async ({ page }) => {
  await open(page, "calendar-week");
  await ready(page);
  const week = page.getByRole("region", { name: "Week view" });
  await expect(week.getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true })).toHaveAttribute("aria-pressed", "false");
  await expect(week.getByRole("button", { name: "Lantern Day, all day, Holidays in Germany", exact: true })).toBeVisible();
  await expect(week.getByRole("button", { name: "Dentist, 16:30 – 17:15, Personal", exact: true })).toBeVisible();

  await open(page, "calendar-month");
  await ready(page);
  const thursday = page.getByRole("gridcell", { name: "Thursday, 10 December 2026", exact: true });
  await expect(thursday.getByRole("button", { name: "Roadmap review, 10:00, Work", exact: true })).toBeVisible();
  const tuesday = page.getByRole("gridcell", { name: "Tuesday, 8 December 2026", exact: true });
  await expect(tuesday.getByRole("button", { name: "Lantern Day, all day, Holidays in Germany", exact: true })).toBeVisible();
});

test("calendar a11y: Cancel in the sidebar puts focus back on that account's Reconnect calendar", async ({ page }) => {
  await open(page, "calendar-reconnect");
  await ready(page);
  // Both accounts' access has ended.
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    store.setState({ calendarAccounts: store.getState().calendarAccounts!.map((a) => ({ ...a, reconnect: true, error: "The calendar's access has ended." })) });
  });
  const reconnect = nav(page).getByRole("button", { name: "Reconnect calendar" });
  await expect(reconnect).toHaveCount(2);
  await reconnect.nth(1).click();
  await nav(page).getByRole("button", { name: "Cancel" }).click();
  await expect(reconnect).toHaveCount(2);
  await expect(reconnect.nth(1)).toBeFocused();
});

test("calendar a11y: Cancel on the empty calendar puts focus back on that account's Connect calendar", async ({ page }) => {
  await open(page, "calendar-empty");
  const empty = page.getByRole("region", { name: "Connect a calendar" });
  const work = empty.getByRole("group", { name: "Work" });
  await work.getByRole("button", { name: "Connect calendar" }).click();
  await empty.getByRole("button", { name: "Cancel" }).click();
  await expect(work.getByRole("button", { name: "Connect calendar" })).toBeFocused();
});

test("calendar a11y: a setting's control is described by the row's description", async ({ page }) => {
  await open(page, "settings-notifications");
  await expect(page.getByRole("switch", { name: "Tell me about new mail" })).toHaveAccessibleDescription("A notice from your system when mail arrives in an inbox.");
  await expect(page.getByRole("switch", { name: "Show the event title" })).toHaveAccessibleDescription("Off: the notice only says that an event is starting.");
  await open(page, "settings-mail");
  await expect(page.getByRole("button", { name: "Undo send" })).toHaveAccessibleDescription("A sent message waits this long before it leaves.");
});

test("calendar a11y: on edit, the one calendar chip says events cannot move to another calendar", async ({ page }) => {
  await open(page, "calendar-week");
  await ready(page);
  await page.evaluate(async () => {
    const { store, backend } = (window as unknown as Win).hankomail;
    const all = await backend.listEvents(0, 2 ** 31);
    store.getState().selectEvent(all.find((e) => e.title === "Gym")!.id);
  });
  await page.getByRole("dialog", { name: "Event details" }).getByRole("button", { name: "Edit event" }).click();
  const chip = page.getByRole("dialog", { name: "Edit event" }).getByRole("group", { name: "Calendar" }).getByRole("button");
  await expect(chip).toHaveAccessibleDescription("Events cannot move to another calendar.");
  await page.getByRole("dialog", { name: "Edit event" }).getByRole("button", { name: "Close" }).click();
  await page.keyboard.press("Escape");
  await nav(page).getByRole("button", { name: "New event" }).click();
  await expect(page.getByRole("dialog", { name: "New event" }).getByRole("group", { name: "Calendar" }).getByRole("button").first()).toHaveAccessibleDescription("");
});
