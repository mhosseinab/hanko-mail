// S16: connecting a calendar per account, its sync status, and live updates.
// Runs in two time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026, 10:30.
// The sample's Personal (Gmail) and Work (Outlook) accounts start with Calendar on.
import { test, expect, type Page } from "@playwright/test";

type Fn = (...a: unknown[]) => Promise<unknown>;
type Win = {
  hankomail: { backend: Record<string, Fn>; store: { getState: () => Record<string, Fn> & { calendarAccounts: { accountId: number }[] | null } } };
  calls: unknown[][];
  release?: () => void;
};

test.use({ locale: "en-GB" });

const nav = (page: Page) => page.getByRole("navigation", { name: "Calendars" });
const calendarSwitch = (page: Page, name: string) => page.getByRole("switch", { name: `Calendar for ${name}` });

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
}

/** Records every call of the backend's `name`, then lets the real one answer. */
async function record(page: Page, ...names: string[]) {
  await page.evaluate((names) => {
    const w = window as unknown as Win;
    w.calls = [];
    for (const name of names) {
      const real = w.hankomail.backend[name].bind(w.hankomail.backend);
      w.hankomail.backend[name] = (...a: unknown[]) => (w.calls.push([name, ...a]), real(...a));
    }
  }, names);
}

const calls = (page: Page) => page.evaluate(() => (window as unknown as Win).calls);

/** Switches Calendar off for an account in the sample, as if it had never been on. */
async function switchedOff(page: Page, accountId: number) {
  await page.evaluate(async (id) => {
    const w = window as unknown as Win;
    await w.hankomail.backend.disconnectCalendar(id);
    await w.hankomail.store.getState().loadCalendarAccounts();
  }, accountId);
}

test("calendar connect: switching Calendar on for a Gmail account waits for the browser and then shows it connected", async ({ page }) => {
  await open(page, "settings-accounts");
  await expect(calendarSwitch(page, "Personal")).toBeChecked();
  await switchedOff(page, 1);
  await expect(calendarSwitch(page, "Personal")).not.toBeChecked();
  // The browser answers only when the test says so.
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = [];
    const real = w.hankomail.backend.connectCalendar.bind(w.hankomail.backend);
    w.hankomail.backend.connectCalendar = (...a: unknown[]) => (w.calls.push(a), new Promise((done) => (w.release = () => done(real(...a)))));
  });
  await calendarSwitch(page, "Personal").click();
  const personal = page.getByRole("group", { name: "Calendar for Personal" });
  await expect(personal.getByText("Your browser opens to allow calendar access")).toBeVisible();
  await expect(personal.getByText("Waiting for the browser…")).toBeVisible();
  await expect(personal.getByRole("button", { name: "Cancel" })).toBeVisible();
  const sent = await calls(page);
  expect(sent).toHaveLength(1);
  expect(sent[0].slice(0, 2)).toEqual([1, null]);
  expect(typeof sent[0][2]).toBe("string");
  await page.evaluate(() => (window as unknown as Win).release!());
  await expect(personal.getByText("Waiting for the browser…")).toHaveCount(0);
  await expect(calendarSwitch(page, "Personal")).toBeChecked();
});

test("calendar connect: cancelling the browser wait leaves Calendar off", async ({ page }) => {
  await open(page, "settings-accounts");
  await switchedOff(page, 1);
  await record(page, "connectCalendar", "oauthCancelSignIn");
  await calendarSwitch(page, "Personal").click();
  const personal = page.getByRole("group", { name: "Calendar for Personal" });
  await expect(personal.getByText("Waiting for the browser…")).toBeVisible();
  await personal.getByRole("button", { name: "Cancel" }).click();
  await expect(personal.getByText("Waiting for the browser…")).toHaveCount(0);
  await expect(calendarSwitch(page, "Personal")).not.toBeChecked();
  const sent = await calls(page);
  expect(sent.map((c) => c[0])).toEqual(["connectCalendar", "oauthCancelSignIn"]);
  expect(sent[1][1]).toBe(sent[0][3]);
  // The sample's browser would have answered by now; Calendar stays off and no error shows.
  await page.waitForTimeout(2000);
  await expect(calendarSwitch(page, "Personal")).not.toBeChecked();
  await expect(personal.getByRole("alert")).toHaveCount(0);
});

test("calendar connect: an IMAP account offers an optional server address and the app-password hint", async ({ page }) => {
  await open(page, "settings-calendar-connect");
  const home = page.getByRole("group", { name: "Calendar for Home" });
  await expect(calendarSwitch(page, "Home")).not.toBeChecked();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = [];
    w.hankomail.backend.connectCalendar = (...a: unknown[]) => (w.calls.push(a), Promise.reject("No calendar server answered for this address."));
  });
  await calendarSwitch(page, "Home").click();
  await expect(home.getByText("iCloud, Fastmail and others need an app password: use it as this account's password.")).toBeVisible();
  const server = home.getByRole("textbox", { name: /Calendar server/ });
  await expect(server).toHaveValue("");
  await expect(home.getByText("Your browser opens")).toHaveCount(0);
  await home.getByRole("button", { name: "Connect calendar" }).click();
  await expect(home.getByRole("alert")).toContainText("No calendar server answered for this address.");
  await server.fill("dav.example.net");
  await home.getByRole("button", { name: "Connect calendar" }).click();
  await expect.poll(() => calls(page).then((c) => c.map((a) => a.slice(0, 2)))).toEqual([[3, null], [3, "dav.example.net"]]);
  await expect(calendarSwitch(page, "Home")).not.toBeChecked();
});

test("calendar connect: switching Calendar off asks first and removes that account's calendars from the sidebar", async ({ page }) => {
  // The live app, which opens Settings over the calendar.
  await open(page, "shell");
  await page.getByRole("radiogroup", { name: "Mail or calendar" }).first().getByRole("radio", { name: "Calendar" }).click();
  await expect(nav(page).getByRole("group", { name: "Work · Microsoft" })).toBeVisible();
  await record(page, "disconnectCalendar");
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setDialog("settings", "accounts"));
  await calendarSwitch(page, "Work").click();
  const ask = page.getByRole("dialog", { name: "Remove calendars" });
  await expect(ask.getByText("Remove this account's calendars from HankoMail? Nothing changes on the server.")).toBeVisible();
  await ask.getByRole("button", { name: "Keep them" }).click();
  await expect(ask).toHaveCount(0);
  await expect(calendarSwitch(page, "Work")).toBeChecked();
  expect(await calls(page)).toEqual([]);
  await calendarSwitch(page, "Work").click();
  await page.getByRole("dialog", { name: "Remove calendars" }).getByRole("button", { name: "Remove calendars" }).click();
  await expect(calendarSwitch(page, "Work")).not.toBeChecked();
  expect(await calls(page)).toEqual([["disconnectCalendar", 2]]);
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setDialog(null));
  await expect(nav(page).getByRole("group", { name: "Personal · Gmail" })).toBeVisible();
  await expect(nav(page).getByRole("group", { name: "Work · Microsoft" })).toHaveCount(0);
});

test("calendar connect: a lost grant shows Reconnect calendar in the sidebar and in Settings", async ({ page }) => {
  await open(page, "calendar-reconnect");
  await expect(nav(page).getByRole("status")).toContainText("Work");
  await record(page, "connectCalendar");
  await nav(page).getByRole("button", { name: "Reconnect calendar" }).click();
  await expect.poll(() => calls(page).then((c) => c.map((a) => a.slice(0, 3)))).toEqual([["connectCalendar", 2, null]]);
  await expect(nav(page).getByText("Waiting for the browser…")).toBeVisible();

  await open(page, "settings-calendar-connect");
  const work = page.getByRole("group", { name: "Calendar for Work" });
  await expect(work.getByRole("button", { name: "Reconnect calendar" })).toBeVisible();
  await expect(page.getByRole("group", { name: "Calendar for Personal" }).getByRole("button", { name: "Reconnect calendar" })).toHaveCount(0);
});

test("calendar connect: the calendar's empty state offers Connect calendar for each account", async ({ page }) => {
  await open(page, "calendar-empty");
  const empty = page.getByRole("region", { name: "Connect a calendar" });
  await expect(empty).toBeVisible();
  await expect(page.getByRole("region", { name: "Month view" })).toHaveCount(0);
  await expect(empty.getByRole("button", { name: "Connect calendar" })).toHaveCount(2);
  await record(page, "connectCalendar");
  await empty.getByRole("group", { name: "Work" }).getByRole("button", { name: "Connect calendar" }).click();
  await expect.poll(() => calls(page).then((c) => c.map((a) => a.slice(0, 3)))).toEqual([["connectCalendar", 2, null]]);
  // Once the browser answers, the calendar shows.
  await expect(page.getByRole("region", { name: "Month view" })).toBeVisible({ timeout: 10_000 });
  await expect(nav(page).getByRole("group", { name: "Work · Microsoft" })).toBeVisible();
});

test("calendar connect: Refresh in the toolbar asks for new events", async ({ page }) => {
  await open(page, "calendar-month");
  await expect(nav(page).getByRole("group", { name: "Personal · Gmail" })).toBeVisible();
  await record(page, "refreshCalendars");
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Refresh" }).click();
  await expect.poll(() => calls(page)).toEqual([["refreshCalendars", null]]);
});

test("calendar connect: a calendar-changed event refreshes the open week", async ({ page }) => {
  await open(page, "calendar-week");
  const week = page.getByRole("region", { name: "Week view" });
  await expect(week.getByRole("button", { name: /Roadmap review/ })).toBeVisible();
  await expect(week.getByRole("button", { name: /Board meeting/ })).toHaveCount(0);
  // The engine found a new event on its own; the interface asked for nothing.
  await page.evaluate(async () => {
    const b = (window as unknown as Win).hankomail.backend;
    const real = b.listEvents.bind(b);
    b.listEvents = async (...a: unknown[]) => {
      const events = (await real(...a)) as { title: string; id: number }[];
      const roadmap = events.find((e) => e.title === "Roadmap review");
      return roadmap ? [...events, { ...roadmap, id: 9999, title: "Board meeting" }] : events;
    };
    await b.refreshCalendars(null);
  });
  await expect(week.getByRole("button", { name: /Board meeting/ })).toBeVisible();
});

test("calendar connect: the error banner's Retry asks for new events and lists them again", async ({ page }) => {
  await open(page, "calendar-month");
  await expect(nav(page).getByRole("group", { name: "Personal · Gmail" })).toBeVisible();
  await page.evaluate(() => {
    const b = (window as unknown as Win & { realList: Fn }).hankomail.backend;
    (window as unknown as { realList: Fn }).realList = b.listEvents;
    b.listEvents = () => Promise.reject("The events could not be listed.");
  });
  await page.getByRole("toolbar", { name: "Calendar" }).getByRole("button", { name: "Next" }).click();
  const alert = page.getByRole("region", { name: "Month view" }).getByRole("alert");
  await expect(alert).toContainText("could not be loaded");
  await page.evaluate(() => {
    const w = window as unknown as Win & { realList: Fn };
    w.hankomail.backend.listEvents = w.realList;
  });
  await record(page, "refreshCalendars");
  await alert.getByRole("button", { name: "Retry" }).click();
  await expect.poll(() => calls(page)).toEqual([["refreshCalendars", null]]);
  await expect(alert).toHaveCount(0);
});
