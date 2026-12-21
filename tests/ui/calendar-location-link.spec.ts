// A meeting link typed or received in the location (as Teams invitations do) joins like a video link.
import { test, expect, type Page } from "@playwright/test";

type Event = { id: number; title: string; location: string; videoUrl: string | null };
type Backend = { listEvents: (from: number, to: number) => Promise<Event[]>; getEvent: (id: number) => Promise<Event> };
type Store = { getState: () => { calendarStatus: string; selectEvent: (id: number | null) => void } };
type Win = { hankomail: { store: Store; backend: Backend }; opened?: string };

test.use({ locale: "en-GB" });

const panel = (page: Page) => page.getByRole("region", { name: "Event details" });

async function openWithLocation(page: Page, location: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-day&theme=light");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
  await page.evaluate(async (location) => {
    const w = window as unknown as Win;
    w.open = ((u: string) => ((w.opened = u), null)) as typeof window.open;
    const { store, backend } = w.hankomail;
    const get = backend.getEvent.bind(backend);
    backend.getEvent = async (id) => ({ ...(await get(id)), location, videoUrl: null });
    const all = await backend.listEvents(0, 2 ** 31);
    store.getState().selectEvent(all.find((e) => e.title === "Dentist")!.id);
  }, location);
}

test("calendar location link: a meeting link in the location shows Join, which opens it, instead of plain text", async ({ page }) => {
  const link = "https://teams.example.com/l/meetup-join/abc";
  await openWithLocation(page, link);
  await panel(page).getByRole("button", { name: "Join video call" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).opened)).toBe(link);
  await expect(panel(page).getByText(link, { exact: true })).toHaveCount(0);
});

test("calendar location link: a place that is not a link stays the place, with no Join", async ({ page }) => {
  await openWithLocation(page, "Elm Street Dental");
  await expect(panel(page).getByText("Elm Street Dental")).toBeVisible();
  await expect(panel(page).getByRole("button", { name: "Join video call" })).toHaveCount(0);
});
