// "Up next" cards open the event's details, and the calendar navigation's foot reads cleanly in its
// narrow column. The sample "now" is Thursday 10 December 2026.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { calendarStatus: string } } } };

test.use({ locale: "en-GB" });

async function open(page: Page, width = 1440) {
  await page.setViewportSize({ width, height: 960 });
  await page.goto("/?screen=calendar-month&theme=light");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
}

test("calendar up next: a click on a card opens that event's details", async ({ page }) => {
  await open(page);
  const card = page.getByRole("region", { name: "Up next" }).getByRole("button").first();
  const label = (await card.getAttribute("aria-label"))!;
  await card.click();
  const details = page.getByRole("dialog", { name: "Event details" });
  const heading = (await details.getByRole("heading").first().textContent())!;
  expect(label.startsWith(`${heading}, `)).toBe(true);
  await page.keyboard.press("Escape");
  await expect(details).toHaveCount(0);
  await expect(card).toBeFocused();
});

test("calendar nav: the up-to-date line is a green tick and one line of text, with the time on its own line", async ({ page }) => {
  await open(page, 1280);
  const nav = page.getByRole("navigation", { name: "Calendars" });
  const text = nav.getByText("All calendars up to date");
  await expect(text).toBeVisible();
  const box = (await text.boundingBox())!;
  expect(box.height).toBeLessThan(22);
  const time = nav.getByText(/^Last synced /);
  await expect(time).toBeVisible();
  expect((await time.boundingBox())!.height).toBeLessThan(22);
  const tick = nav.locator('[data-icon="check"]').last();
  await expect(tick).toHaveClass(/text-success/);
});
