// The Today page's day line: every pin can be opened, meetings open in the calendar, pins never
// overlap at any width, and a long wait stays a short row of dots.
import { test, expect, type Page } from "@playwright/test";

type Store = { getState: () => Record<string, unknown>; setState: (s: object) => void };
type Win = { hankomail: { store: Store; backend: { listMessages: (f: number, fo: null, l: number, o: number, on: null) => Promise<{ id: number }[]> } } };

async function openToday(page: Page, width = 1440) {
  await page.setViewportSize({ width, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.locator("body").click();
  await page.keyboard.press("g");
  await page.keyboard.press("t");
  return page.getByRole("region", { name: "Today" });
}

test("today: every overdue deadline can be opened, even when they share one spot on the line", async ({ page }) => {
  const today = await openToday(page);
  await page.evaluate(async () => {
    const w = window as unknown as Win;
    const ids = (await w.hankomail.backend.listMessages(-1, null, 3, 0, null)).map((m) => m.id);
    const yesterday = Math.floor(Date.now() / 1000) - 86_400;
    w.hankomail.store.setState({ deadlines: Object.fromEntries(ids.map((id) => [id, yesterday])) });
  });
  const line = today.getByRole("region", { name: "Your day in mail" });
  const overdue = line.getByRole("button", { name: /^Overdue · / });
  await expect(overdue).toHaveCount(3);
  for (const pin of await overdue.all()) await expect(pin).toBeVisible();
  await overdue.nth(2).click();
  await expect(page.getByRole("region", { name: "Reading" })).toBeVisible();
});

test("today: a meeting's pin opens it in the calendar", async ({ page }) => {
  await page.clock.install({ time: new Date(2026, 11, 10, 8, 0) });
  const today = await openToday(page);
  await today.getByRole("region", { name: "Your day in mail" }).getByRole("button", { name: /Roadmap review/ }).click();
  await expect(page.getByRole("region", { name: "Event details" })).toContainText("Roadmap review");
});

test("today: in a narrow window no two pins cover each other", async ({ page }) => {
  await page.clock.install({ time: new Date(2026, 11, 10, 8, 0) });
  const today = await openToday(page, 640);
  // A deadline at 13:00: room for it beside the 10:00 meeting on a wide line, not on this one.
  await page.evaluate(async () => {
    const w = window as unknown as Win;
    const [m] = await w.hankomail.backend.listMessages(-1, null, 1, 0, null);
    w.hankomail.store.setState({ deadlines: { [m.id]: Math.floor(new Date(2026, 11, 10, 13, 0).getTime() / 1000) } });
  });
  const line = today.getByRole("region", { name: "Your day in mail" });
  await expect(line.getByRole("button", { name: /Roadmap review/ })).toBeVisible();
  await expect(line.getByRole("button", { name: /^13:00 · / })).toBeVisible();
  const boxes = await Promise.all((await line.getByRole("button").all()).map((b) => b.boundingBox()));
  const shown = boxes.filter((b): b is NonNullable<typeof b> => b !== null);
  expect(shown.length).toBeGreaterThan(2);
  for (const [i, a] of shown.entries())
    for (const b of shown.slice(i + 1)) expect(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y).toBe(true);
});

test("today: a reminder on a message sent long ago keeps its row of dots short", async ({ page }) => {
  const today = await openToday(page);
  const theirs = today.getByRole("region", { name: "Their move" });
  await expect(theirs.getByText(/^To /).first()).toBeVisible();
  await page.evaluate(() => {
    const store = (window as unknown as Win).hankomail.store;
    const t = store.getState().today as { theirMove: { date: number; waitDays: number }[] };
    const old = { ...t.theirMove[0], date: Math.floor(Date.now() / 1000) - 46 * 86_400, waitDays: 46 };
    store.setState({ today: { ...t, theirMove: [old] } });
  });
  await expect(theirs.getByText("46/46 d")).toBeVisible();
  expect(await theirs.getByLabel("46 of 46 days").locator("span").count()).toBeLessThanOrEqual(7);
});
