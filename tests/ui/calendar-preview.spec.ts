// The event summary (frame 36a) in every view, and its full details (frame 36b): Edit ·
// Copy link · Delete · Close, a middle that scrolls only when the card would not fit, and long
// description links cut to one line. And the event dialog's parts from frame 33: dates written out,
// a title that wraps. Runs in two time zones; the sample "now" is Thursday 10 December 2026.
import { test, expect, type Page } from "@playwright/test";

type Event = { id: number; title: string; description: string; descriptionIsHtml: boolean };
type Backend = { listEvents: (from: number, to: number) => Promise<Event[]>; getEvent: (id: number) => Promise<Event> };
type Store = { getState: () => { calendarStatus: string; selectEvent: (id: number | null) => void } };
type Win = { hankomail: { store: Store; backend: Backend }; copied?: string };

test.use({ locale: "en-GB" });

const card = (page: Page) => page.getByRole("dialog", { name: "Event details" });
const TOOLS = /^(Edit event|Copy link|Delete event|Close details|More)$/;

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
}

async function select(page: Page, title: string) {
  await page.evaluate(async (title) => {
    const { store, backend } = (window as unknown as Win).hankomail;
    const all = await backend.listEvents(0, 2 ** 31);
    store.getState().selectEvent(all.find((e) => e.title === title)!.id);
  }, title);
}

/** Serves `patch` over every event's details. */
async function serve(page: Page, patch: Record<string, unknown>) {
  await page.evaluate((patch) => {
    const { backend } = (window as unknown as Win).hankomail;
    const one = backend.getEvent.bind(backend);
    backend.getEvent = async (id) => ({ ...(await one(id)), ...patch });
  }, patch);
}

/** The summary (frame 36a): 520 wide, inside the window. */
async function expectSummary(page: Page) {
  const box = (await card(page).boundingBox())!;
  expect(Math.round(box.width)).toBe(520);
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(1440);
  expect(box.y + box.height).toBeLessThanOrEqual(960);
}

/** Opens the full details (frame 36b), where the description is. */
const full = (page: Page) => card(page).getByRole("button", { name: "Open full details" }).click();

for (const [screen, title, click] of [
  ["calendar-day", "Design review", (p: Page) => p.getByRole("group", { name: "Monday, 7 December 2026", exact: true }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true })],
  ["calendar-week", "Design review", (p: Page) => p.getByRole("region", { name: "Week view" }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true })],
  ["calendar-month", "Roadmap review", (p: Page) => p.getByRole("gridcell", { name: "Thursday, 10 December 2026", exact: true }).getByRole("button", { name: /^Roadmap review/ })],
] as const) {
  test(`calendar preview: in ${screen} the summary is a card 520 wide, as tall as what it shows`, async ({ page }) => {
    await open(page, screen);
    await click(page).click();
    await expect(card(page).getByRole("heading", { name: title })).toBeVisible();
    await expect(card(page).getByRole("button", { name: "Close details" })).toBeVisible();
    await expectSummary(page);
    const scrolls = await card(page).locator("[data-scroll]").evaluate((m) => m.scrollHeight > m.clientHeight + 1);
    expect(scrolls).toBe(false);
  });
}

test("calendar preview: the agenda opens the same card", async ({ page }) => {
  await open(page, "calendar-week");
  await page.getByRole("radio", { name: "Agenda" }).click();
  await page.getByRole("button", { name: /^Roadmap review, / }).first().click();
  await expect(card(page).getByRole("heading", { name: "Roadmap review" })).toBeVisible();
  await expectSummary(page);
});

test("calendar preview: the toolbar is Edit, Copy link, Delete, Close, each only when it applies", async ({ page }) => {
  await open(page, "calendar-week");
  const labels = () => card(page).getByRole("button", { name: TOOLS }).evaluateAll((b) => b.map((x) => x.getAttribute("aria-label")));
  await select(page, "Design review");
  await expect(card(page).getByRole("heading", { name: "Design review" })).toBeVisible();
  expect(await labels()).toEqual(["Edit event", "Copy link", "Delete event", "Close details"]);
  await select(page, "Gym");
  await expect(card(page).getByRole("heading", { name: "Gym" })).toBeVisible();
  expect(await labels()).toEqual(["Edit event", "Delete event", "Close details"]);
  await select(page, "Lantern Day");
  await expect(card(page).getByRole("heading", { name: "Lantern Day" })).toBeVisible();
  expect(await labels()).toEqual(["Close details"]);
});

test("calendar preview: Copy link copies the call link", async ({ page }) => {
  await open(page, "calendar-week");
  await page.evaluate(() => {
    const w = window as unknown as Win;
    Object.defineProperty(navigator, "clipboard", { value: { writeText: async (t: string) => void (w.copied = t) }, configurable: true });
  });
  await select(page, "Design review");
  await card(page).getByRole("button", { name: "Copy link" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).copied)).toBe("https://meet.example.com/design-review");
  await expect(page.getByText("Copied", { exact: true })).toBeVisible();
});

test("calendar preview: Delete of a series asks which events, and All events removes them", async ({ page }) => {
  await open(page, "calendar-week");
  await select(page, "Standup");
  await card(page).getByRole("button", { name: "Delete event" }).click();
  await page.getByRole("dialog", { name: "Delete repeating event" }).getByRole("button", { name: "All events" }).click();
  await expect(page.getByRole("region", { name: "Week view" }).getByRole("button", { name: /^Standup,/ })).toHaveCount(0);
  await expect(card(page)).toHaveCount(0);
});

test("calendar preview: a long description scrolls in the middle; the toolbar and Going? stay in sight", async ({ page }) => {
  await open(page, "calendar-week");
  const long = Array.from({ length: 80 }, (_, i) => `Line ${i + 1} of the notes.`).join("\n\n");
  await serve(page, { description: long, descriptionIsHtml: false });
  await select(page, "Design review");
  await full(page);
  await expect(card(page).getByText("Line 80 of the notes.")).toBeAttached();
  const box = (await card(page).boundingBox())!;
  expect(box.y).toBeGreaterThanOrEqual(23);
  expect(box.y + box.height).toBeLessThanOrEqual(960 - 23);
  await expect(card(page).getByRole("button", { name: "Close details" })).toBeInViewport();
  await expect(card(page).getByRole("group", { name: "Going?" })).toBeInViewport();
  expect(await card(page).locator("[data-scroll]").evaluate((m) => m.scrollHeight > m.clientHeight)).toBe(true);
});

test("calendar preview: a long description link is cut to one line and shows its address on hover", async ({ page }) => {
  await open(page, "calendar-week");
  const href = `https://docs.example.com/${"very-long-path-segment/".repeat(12)}notes`;
  await serve(page, { descriptionIsHtml: true, description: `<p>Notes: <a href="${href}">${href}</a></p>` });
  await select(page, "Design review");
  await full(page);
  const link = page.frameLocator("iframe[title=Message]").getByRole("link");
  await expect(link).toBeVisible();
  const drawn = await link.evaluate((a) => ({ cut: getComputedStyle(a).textOverflow, lines: Math.round(a.getBoundingClientRect().height / parseFloat(getComputedStyle(a).lineHeight)), title: a.getAttribute("title") }));
  expect(drawn).toEqual({ cut: "ellipsis", lines: 1, title: href });
});

test("event dialog: the dates are written out, not a date field's digits", async ({ page }) => {
  await open(page, "calendar-week");
  await page.getByRole("navigation", { name: "Calendars" }).getByRole("button", { name: "New event" }).click();
  const dialog = page.getByRole("dialog", { name: "New event" });
  await expect(dialog.getByText(/^Thu, 10 Dec 2026$/).first()).toBeVisible();
  await expect(page.getByLabel("Starts date")).toHaveCSS("opacity", "0");
});

test("event dialog: a long title wraps instead of being cut", async ({ page }) => {
  await open(page, "calendar-week");
  await page.getByRole("navigation", { name: "Calendars" }).getByRole("button", { name: "New event" }).click();
  const title = page.getByRole("textbox", { name: "Title" });
  await title.fill("Quarterly planning with the whole design team and the people from engineering");
  const lines = await title.evaluate((t) => Math.round(t.scrollHeight / parseFloat(getComputedStyle(t).lineHeight)));
  expect(lines).toBeGreaterThanOrEqual(2);
  expect(await title.evaluate((t) => t.scrollHeight <= t.clientHeight + 1)).toBe(true);
});
