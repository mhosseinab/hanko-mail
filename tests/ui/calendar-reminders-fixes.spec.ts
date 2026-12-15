// S17 round 1: the details switch also hides event titles, so it stays usable while calendar reminders
// are on, and the Calendar reminders card says what a reminder is. Runs in tz-berlin and tz-la.
import { test, expect, type Page } from "@playwright/test";

test.use({ locale: "en-GB" });

const settings = (page: Page) => page.getByRole("region", { name: "Settings" });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-notifications&theme=light");
}

test("calendar reminders: the card says what a reminder is and that its title follows the details switch", async ({ page }) => {
  await open(page);
  const card = settings(page).getByRole("region", { name: "Calendar reminders" });
  await expect(card.getByText("Reminders appear as a notice from your system before an event that has one. The event title shows only when “Show the event title” is on, the same setting as “Show the sender and subject”.")).toBeVisible();
});

type Win = { hankomail: { store: { getState: () => { settings: Record<string, string> } } } };
const setting = (page: Page, key: string) => page.evaluate((k) => (window as unknown as Win).hankomail.store.getState().settings[k], key);

test("calendar reminders: with mail notices off and reminders on, the event title switch stays usable", async ({ page }) => {
  await open(page);
  const card = settings(page).getByRole("region", { name: "Calendar reminders" });
  await settings(page).getByRole("switch", { name: "Tell me about new mail" }).click();
  await expect.poll(() => setting(page, "notifications")).toBe("off");
  await expect(card.getByRole("switch", { name: "Calendar reminders for Personal" })).toBeChecked();
  await expect(card.getByRole("switch", { name: "Show the event title" })).toBeEnabled();
  await expect(settings(page).getByRole("switch", { name: "Show the sender and subject" })).toBeDisabled();
});

test("calendar reminders: the event title switch and the mail details switch are one setting", async ({ page }) => {
  await open(page);
  const title = settings(page).getByRole("region", { name: "Calendar reminders" }).getByRole("switch", { name: "Show the event title" });
  const details = settings(page).getByRole("switch", { name: "Show the sender and subject" });
  await expect(title).toBeChecked();
  await title.click();
  await expect.poll(() => setting(page, "notify_details")).toBe("off");
  await expect(details).not.toBeChecked();
  await details.click();
  await expect.poll(() => setting(page, "notify_details")).toBe("on");
  await expect(title).toBeChecked();
});
