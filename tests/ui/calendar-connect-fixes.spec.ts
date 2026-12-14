// S16 round 1: a CalDAV connect cannot be half-cancelled, a failed Reconnect says why, and Cancel
// leaves focus on the control that started the connect.
import { test, expect, type Page } from "@playwright/test";

type Fn = (...a: unknown[]) => Promise<unknown>;
type Win = { hankomail: { backend: Record<string, Fn> } };

test.use({ locale: "en-GB" });

const nav = (page: Page) => page.getByRole("navigation", { name: "Calendars" });

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
}

test("calendar connect fixes: while a password account's calendar is connecting, its switch is disabled", async ({ page }) => {
  await open(page, "settings-calendar-connect");
  await page.evaluate(() => void ((window as unknown as Win).hankomail.backend.connectCalendar = () => new Promise(() => {})));
  const home = page.getByRole("group", { name: "Calendar for Home" });
  await page.getByRole("switch", { name: "Calendar for Home" }).click();
  await home.getByRole("button", { name: "Connect calendar" }).click();
  await expect(home.getByRole("button", { name: "Connecting…" })).toBeVisible();
  await expect(page.getByRole("switch", { name: "Calendar for Home" })).toBeDisabled();
});

test("calendar connect fixes: a failed Reconnect calendar shows why in the sidebar", async ({ page }) => {
  await open(page, "calendar-reconnect");
  await expect(nav(page).getByRole("button", { name: "Reconnect calendar" })).toBeVisible();
  await page.evaluate(() => void ((window as unknown as Win).hankomail.backend.connectCalendar = () => Promise.reject("The browser window was closed before access was allowed.")));
  await nav(page).getByRole("button", { name: "Reconnect calendar" }).click();
  await expect(nav(page).getByRole("status")).toContainText("The browser window was closed before access was allowed.");
});

test("calendar connect fixes: Cancel in Settings puts focus back on the account's Calendar switch", async ({ page }) => {
  await open(page, "settings-accounts");
  await page.evaluate(async () => {
    const w = window as unknown as Win & { hankomail: { store: { getState: () => Record<string, Fn> } } };
    await w.hankomail.backend.disconnectCalendar(1);
    await w.hankomail.store.getState().loadCalendarAccounts();
  });
  const sw = page.getByRole("switch", { name: "Calendar for Personal" });
  await sw.click();
  const personal = page.getByRole("group", { name: "Calendar for Personal" });
  await personal.getByRole("button", { name: "Cancel" }).click();
  await expect(personal.getByText("Waiting for the browser…")).toHaveCount(0);
  await expect(sw).toBeFocused();
});

test("calendar connect fixes: Cancel in the sidebar puts focus back on Reconnect calendar", async ({ page }) => {
  await open(page, "calendar-reconnect");
  await nav(page).getByRole("button", { name: "Reconnect calendar" }).click();
  await nav(page).getByRole("button", { name: "Cancel" }).click();
  await expect(nav(page).getByRole("button", { name: "Reconnect calendar" })).toBeFocused();
});
