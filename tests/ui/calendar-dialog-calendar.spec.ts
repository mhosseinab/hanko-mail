// R-40: the edit dialog offers only the event's own calendar; a new event may go in any writable
// one. Runs in two time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December 2026.
import { test, expect, type Page } from "@playwright/test";

type Event = { id: number; title: string };
type Win = { hankomail: { store: { getState: () => { calendarStatus: string; selectEvent: (id: number | null) => void } }; backend: { listEvents: (from: number, to: number) => Promise<Event[]> } } };

test.use({ locale: "en-GB" });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-week&theme=light");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
}

test("calendar dialog: Edit offers only the event's own calendar, New offers every writable one", async ({ page }) => {
  await open(page);
  await page.evaluate(async () => {
    const { store, backend } = (window as unknown as Win).hankomail;
    const all = await backend.listEvents(0, 2 ** 31);
    store.getState().selectEvent(all.find((e) => e.title === "Gym")!.id);
  });
  await page.getByRole("dialog", { name: "Event details" }).getByRole("button", { name: "Edit event" }).click();
  const edit = page.getByRole("dialog", { name: "Edit event" });
  const chips = edit.getByRole("group", { name: "Calendar" }).getByRole("button");
  await expect(chips).toHaveCount(1);
  await expect(chips.first()).toHaveAttribute("aria-pressed", "true");
  await edit.getByRole("button", { name: "Close" }).click();
  await expect(edit).toHaveCount(0);
  await page.keyboard.press("Escape");

  await page.getByRole("navigation", { name: "Calendars" }).getByRole("button", { name: "New event" }).click();
  const created = page.getByRole("dialog", { name: "New event" });
  await expect(created.getByRole("group", { name: "Calendar" }).getByRole("button")).toHaveText(["Personal · Gmail", "Family · Gmail", "Work · Microsoft"]);
});
