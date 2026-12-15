// The calendar's "Up next" over the mail (frames 38a-38d): up to three events as chips, a + for a
// new event and Open calendar; no bar when nothing is coming up. The Calendar tab has its own + .
// The sample "now" is Thursday 10 December 2026.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { upNext: unknown[]; view: string; selectedEvent: number | null }; setState: (s: object) => void } } };

test.use({ locale: "en-GB" });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().upNext.length)).toBeGreaterThan(0);
}

test("mail up next: at most three events, a + for a new event, and Open calendar", async ({ page }) => {
  await open(page);
  const bar = page.getByRole("region", { name: "Up next" });
  await expect(bar).toBeVisible();
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    store.setState({ upNext: [...store.getState().upNext, ...store.getState().upNext].map((e, i) => ({ ...(e as object), id: 900 + i, title: "Call", location: null, videoUrl: null })) });
  });
  await expect(bar.getByRole("listitem")).toHaveCount(3);
  await bar.getByRole("button", { name: "New event" }).click();
  await expect(page.getByRole("dialog", { name: /event/i })).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().view)).toBe("mail");
});

test("mail up next: a chip opens that event in the calendar", async ({ page }) => {
  await open(page);
  await page.getByRole("region", { name: "Up next" }).getByRole("listitem").first().getByRole("button").click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().view)).toBe("calendar");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selectedEvent)).not.toBeNull();
});

test("mail up next: Open calendar shows the calendar", async ({ page }) => {
  await open(page);
  await page.getByRole("region", { name: "Up next" }).getByRole("button", { name: "Open calendar" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().view)).toBe("calendar");
});

test("mail up next: with nothing coming up there is no bar, and the Calendar tab's + still adds an event", async ({ page }) => {
  await open(page);
  await page.evaluate(() => (window as unknown as Win).hankomail.store.setState({ upNext: [] }));
  await expect(page.getByRole("region", { name: "Up next" })).toHaveCount(0);
  const folders = page.getByRole("navigation", { name: "Folders" });
  await folders.getByRole("radio", { name: "Calendar" }).hover();
  await folders.getByRole("button", { name: "New event" }).click();
  await expect(page.getByRole("dialog", { name: /event/i })).toBeVisible();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().view)).toBe("mail");
});

test("mail up next: long titles are cut, and the chips take at most half the window", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    const long = "A very long event title that keeps going well past any sensible width for one line in a bar";
    store.setState({ upNext: (store.getState().upNext as { title: string }[]).map((e) => ({ ...e, title: long })) });
  });
  const list = page.getByRole("region", { name: "Up next" }).getByRole("list");
  expect((await list.boundingBox())!.width).toBeLessThanOrEqual(720);
  await expect(page.getByRole("region", { name: "Up next" }).getByRole("button", { name: "Open calendar" })).toBeInViewport();
});

test("mail up next: chips that do not fit are left out whole, the + follows the last one, nothing is clipped", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    const long = "First Interview with the whole hiring panel and everyone else on the team";
    store.setState({ upNext: (store.getState().upNext as { title: string }[]).map((e, i) => (i === 0 ? { ...e, title: long } : e)) });
  });
  const bar = page.getByRole("region", { name: "Up next" });
  const items = bar.getByRole("listitem");
  const last = (await items.last().boundingBox())!;
  const plus = (await bar.getByRole("button", { name: "New event" }).boundingBox())!;
  expect(plus.x - (last.x + last.width)).toBeLessThanOrEqual(12);
  const list = (await bar.getByRole("list").boundingBox())!;
  for (const box of await Promise.all((await items.all()).map((i) => i.boundingBox())))
    expect(box!.y + box!.height).toBeLessThanOrEqual(list.y + list.height + 0.5);
});
