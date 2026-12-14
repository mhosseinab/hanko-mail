// S17: Settings · Notifications has a "Calendar reminders" card with one switch per account whose
// Calendar is on. Runs in two time zones (tz-berlin, tz-la). The sample's Personal (Gmail) and Work
// (Outlook) accounts start with Calendar and reminders on.
import { test, expect, type Page } from "@playwright/test";

type Fn = (...a: unknown[]) => Promise<unknown>;
type Win = {
  hankomail: { backend: Record<string, Fn>; store: { getState: () => Record<string, Fn> } };
  calls: unknown[][];
};

test.use({ locale: "en-GB" });

const card = (page: Page) => page.getByRole("region", { name: "Settings" }).getByRole("region", { name: "Calendar reminders" });
const reminders = (page: Page, name: string) => card(page).getByRole("switch", { name: `Calendar reminders for ${name}` });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-notifications&theme=light");
}

test("calendar reminders: each connected account has a reminders switch that calls setCalendarReminders", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = [];
    const real = w.hankomail.backend.setCalendarReminders.bind(w.hankomail.backend);
    w.hankomail.backend.setCalendarReminders = (...a: unknown[]) => (w.calls.push(a), real(...a));
  });
  await expect(reminders(page, "Personal")).toBeChecked();
  await expect(reminders(page, "Work")).toBeChecked();
  await reminders(page, "Work").click();
  await expect(reminders(page, "Work")).not.toBeChecked();
  await expect(reminders(page, "Personal")).toBeChecked();
  await reminders(page, "Work").click();
  await expect(reminders(page, "Work")).toBeChecked();
  expect(await page.evaluate(() => (window as unknown as Win).calls)).toEqual([[2, false], [2, true]]);
  // What the engine keeps is what the switch shows after a fresh read.
  await reminders(page, "Personal").click();
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().loadCalendarAccounts());
  await expect(reminders(page, "Personal")).not.toBeChecked();
  await expect(reminders(page, "Work")).toBeChecked();
});

test("calendar reminders: an account without Calendar has none", async ({ page }) => {
  await open(page);
  await expect(reminders(page, "Work")).toBeVisible();
  await page.evaluate(async () => {
    const w = window as unknown as Win;
    await w.hankomail.backend.disconnectCalendar(2);
    await w.hankomail.store.getState().loadCalendarAccounts();
  });
  await expect(reminders(page, "Work")).toHaveCount(0);
  await expect(reminders(page, "Personal")).toBeVisible();
  // Its new-mail switch stays.
  await expect(page.getByRole("switch", { name: "New mail in Work" })).toBeVisible();
  await page.evaluate(async () => {
    const w = window as unknown as Win;
    await w.hankomail.backend.disconnectCalendar(1);
    await w.hankomail.store.getState().loadCalendarAccounts();
  });
  await expect(card(page)).toHaveCount(0);
});
