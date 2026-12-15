// S9: the event details (frame 35's right panel in Day view, a popover in Week and Month) and
// "Going?". Runs in two time zones (tz-berlin, tz-la); the sample "now" is Thursday 10 December
// 2026, and Monday 7's "Design review" is frame 35's selected event.
import { test, expect, type Page } from "@playwright/test";

type Event = { id: number; title: string; description: string; descriptionIsHtml: boolean };
type Backend = { listEvents: (from: number, to: number) => Promise<Event[]>; getEvent: (id: number) => Promise<Event> };
type Store = { getState: () => { calendarStatus: string; selectedEvent: number | null; selectEvent: (id: number | null) => void } };
type Win = { hankomail: { store: Store; backend: Backend }; opened?: string; pwned?: string };

test.use({ locale: "en-GB" });

const panel = (page: Page) => page.getByRole("region", { name: "Event details" });
const monday = (page: Page) => page.getByRole("group", { name: "Monday, 7 December 2026", exact: true });
const review = (page: Page) => monday(page).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true });

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  await page.evaluate(() => (window.open = ((u: string) => (((window as unknown as Win).opened = u), null)) as typeof window.open));
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
}

/** Selects the sample event called `title` through the store, as a click would. */
async function select(page: Page, title: string) {
  await page.evaluate(async (title) => {
    const { store, backend } = (window as unknown as Win).hankomail;
    const all = await backend.listEvents(0, 2 ** 31);
    store.getState().selectEvent(all.find((e) => e.title === title)!.id);
  }, title);
}

test("calendar details: Enter on a block opens the panel, Tab goes into it, and Escape closes it with the focus back on the block", async ({ page }) => {
  await open(page, "calendar-day");
  await expect(panel(page)).toHaveCount(0);
  await review(page).focus();
  await page.keyboard.press("Enter");
  await expect(panel(page).getByRole("heading", { name: "Design review" })).toBeVisible();
  await expect(review(page)).toBeFocused();
  await expect.poll(async () => {
    await page.keyboard.press("Tab");
    return panel(page).evaluate((p) => p.contains(document.activeElement));
  }).toBe(true);
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
  await expect(review(page)).toBeFocused();
  await expect(review(page)).toHaveAttribute("aria-pressed", "false");
});

test("calendar details: Close puts the focus back on the event", async ({ page }) => {
  await open(page, "calendar-day");
  await review(page).click();
  await panel(page).getByRole("button", { name: "Close details" }).click();
  await expect(panel(page)).toHaveCount(0);
  await expect(review(page)).toBeFocused();
});

test("calendar details: the panel shows frame 35's parts beside the day", async ({ page }) => {
  await open(page, "calendar-details");
  const p = panel(page);
  await expect(p.getByText("Work · Microsoft", { exact: true })).toBeVisible();
  await expect(p.getByText("Monday 7 December · 14:00 – 15:00", { exact: true })).toBeVisible();
  await expect(p.getByText("Repeats", { exact: true })).toBeVisible();
  await expect(p.getByText("meet.example.com", { exact: true })).toBeVisible();
  const guests = p.getByRole("region", { name: "Guests" });
  await expect(guests.getByRole("heading")).toHaveText("GUESTS · 3 yes, 1 awaiting");
  await expect(guests.getByRole("listitem")).toHaveText(["NPNina Park, organiser", "TGTheo Grant", "AMAlex Morgan (you)", "SOSam Okafor · awaiting"]);
  await expect(p.getByRole("group", { name: "Going?" }).getByRole("button", { name: "Yes" })).toHaveAttribute("aria-pressed", "true");
  await expect(p.getByText("10 minutes before", { exact: true })).toBeVisible();
  // A plain-text description keeps its lines.
  const notes = p.getByRole("region", { name: "Description" });
  await expect(notes.getByText("Agenda:")).toBeVisible();
  expect(await notes.getByText("Agenda:").evaluate((el) => (el as HTMLElement).innerText)).toContain("Agenda:\n1. Calendar panel\n2. Settings polish");
  await expect(notes.getByText("Bring your open questions.")).toBeVisible();
  // Panel 360 wide, to the right of the grid.
  const box = (await p.boundingBox())!;
  const grid = (await monday(page).boundingBox())!;
  expect(Math.round(box.width)).toBe(360);
  expect(box.x).toBeGreaterThan(grid.x + grid.width);
  // The call opens through the app's link check (openLink), not inside the app.
  await p.getByRole("button", { name: "Join video call" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).opened)).toBe("https://meet.example.com/design-review");
});

test("calendar details: related mail opens the organizer's message about the event", async ({ page }) => {
  await open(page, "calendar-details");
  const related = panel(page).getByRole("region", { name: "Related mail" });
  await related.getByRole("button", { name: /^Design review moved to 14:00/ }).click();
  await expect(page.getByRole("region", { name: "Reading" }).getByRole("heading", { name: "Design review moved to 14:00" })).toBeVisible();
});

test("calendar details: an event without mail from its organizer has no related mail", async ({ page }) => {
  await open(page, "calendar-day");
  await monday(page).getByRole("button", { name: /^Lunch with Priya, / }).click();
  await expect(panel(page).getByRole("heading", { name: "Lunch with Priya" })).toBeVisible();
  await page.waitForTimeout(200);
  await expect(panel(page).getByRole("region", { name: "Related mail" })).toHaveCount(0);
  await expect(panel(page).getByRole("region", { name: "Guests" })).toHaveCount(0);
  await expect(panel(page).getByRole("group", { name: "Going?" })).toHaveCount(0);
});

test("calendar details: answering No updates the guest count and the pressed choice", async ({ page }) => {
  await open(page, "calendar-details");
  const going = panel(page).getByRole("group", { name: "Going?" });
  await going.getByRole("button", { name: "No" }).click();
  await expect(going.getByRole("button", { name: "No" })).toHaveAttribute("aria-pressed", "true");
  await expect(going.getByRole("button", { name: "Yes" })).toHaveAttribute("aria-pressed", "false");
  await expect(panel(page).getByRole("region", { name: "Guests" }).getByRole("heading")).toHaveText("GUESTS · 2 yes, 1 no, 1 awaiting");
  await expect(panel(page).getByText("Alex Morgan (you) · not going")).toBeVisible();
  await going.getByRole("button", { name: "Maybe" }).click();
  await expect(panel(page).getByRole("region", { name: "Guests" }).getByRole("heading")).toHaveText("GUESTS · 2 yes, 1 maybe, 1 awaiting");
});

test("calendar details: a read-only calendar has no Edit and no Going?", async ({ page }) => {
  await open(page, "calendar-week");
  await page.getByRole("region", { name: "Week view" }).getByRole("button", { name: /^Lantern Day/ }).click();
  const details = page.getByRole("dialog", { name: "Event details" });
  await expect(details.getByRole("heading", { name: "Lantern Day" })).toBeVisible();
  await expect(details.getByText("Tuesday 8 December · All day", { exact: true })).toBeVisible();
  await expect(details.getByRole("button", { name: "Edit event" })).toHaveCount(0);
  await expect(details.getByRole("group", { name: "Going?" })).toHaveCount(0);
  // A calendar that can be written has Edit.
  await page.keyboard.press("Escape");
  await page.getByRole("region", { name: "Week view" }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true }).click();
  await expect(details.getByRole("button", { name: "Edit event" })).toHaveCount(1);
});

test("calendar details: in Week view the details are a popover beside the event; Tab goes into it and Escape returns the focus", async ({ page }) => {
  await open(page, "calendar-week");
  const block = page.getByRole("region", { name: "Week view" }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true });
  await block.click();
  const details = page.getByRole("dialog", { name: "Event details" });
  await expect(details.getByRole("heading", { name: "Design review" })).toBeVisible();
  const b = (await block.boundingBox())!;
  const d = (await details.boundingBox())!;
  // Beside the block: it touches the block's rows and does not cover it.
  expect(d.y).toBeLessThan(b.y + b.height);
  expect(d.y + d.height).toBeGreaterThan(b.y);
  expect(d.x >= b.x + b.width - 1 || d.x + d.width <= b.x + 1).toBe(true);
  await expect(block).toBeFocused();
  await page.keyboard.press("Tab");
  await expect.poll(() => details.evaluate((el) => el.contains(document.activeElement))).toBe(true);
  await page.keyboard.press("Tab");
  await expect(details.getByRole("button", { name: "Edit event" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(details).toHaveCount(0);
  await expect(block).toBeFocused();
});

test("calendar details: in Month view a chip opens the popover, and a click outside closes it", async ({ page }) => {
  await open(page, "calendar-month");
  const chip = page.getByRole("gridcell", { name: "Thursday, 10 December 2026", exact: true }).getByRole("button", { name: /^Roadmap review/ });
  await chip.click();
  const details = page.getByRole("dialog", { name: "Event details" });
  await expect(details.getByRole("heading", { name: "Roadmap review" })).toBeVisible();
  await expect(details.getByText("Work · Microsoft", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Today" }).click();
  await expect(details).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selectedEvent)).toBeNull();
});

test("calendar details: a hostile description runs no script, loads no remote image and has no javascript: link", async ({ page }) => {
  const asked: string[] = [];
  await page.route(/^https:\/\/pixels\.hostile\.example\//, (r) => (asked.push(r.request().url()), r.fulfill({ status: 204 })));
  await open(page, "calendar-day");
  // Made-up hostile HTML, served as the event's description.
  await page.evaluate(() => {
    const { backend } = (window as unknown as Win).hankomail;
    const real = backend.getEvent.bind(backend);
    backend.getEvent = async (id) => ({
      ...(await real(id)),
      descriptionIsHtml: true,
      description: '<p>Quarterly notes</p><script>parent.pwned = "script"</script>'
        + '<img src="https://pixels.hostile.example/banner.jpg" width="600" height="200" onerror="parent.pwned = \'onerror\'" alt="banner">'
        + '<img src="x" onerror="parent.pwned = \'onerror\'">'
        + '<p><a href="javascript:parent.pwned=\'link\'">Claim your prize</a></p>',
    });
  });
  await select(page, "Lunch with Priya");
  const frame = page.frameLocator("iframe[title=Message]");
  await expect(frame.getByText("Quarterly notes")).toBeVisible();
  await expect(frame.getByText("Image hidden").first()).toBeVisible();
  const link = frame.getByText("Claim your prize");
  expect(await link.evaluate((a) => a.getAttribute("href"))).toBeNull();
  await link.click();
  await page.waitForTimeout(300);
  expect(await page.evaluate(() => (window as unknown as Win).pwned)).toBeUndefined();
  expect(await page.evaluate(() => (window as unknown as Win).opened)).toBeUndefined();
  expect(asked).toEqual([]);
});

/** Serves `patch` over every event the backend gives (list and details); `pending` leaves getEvent unanswered. */
async function serve(page: Page, patch: Record<string, unknown>, pending = false) {
  await page.evaluate(({ patch, pending }) => {
    const { backend } = (window as unknown as Win).hankomail;
    const list = backend.listEvents.bind(backend);
    const one = backend.getEvent.bind(backend);
    backend.listEvents = async (from, to) => (await list(from, to)).map((e) => ({ ...e, ...patch }));
    backend.getEvent = pending ? () => new Promise(() => {}) : async (id) => ({ ...(await one(id)), ...patch });
  }, { patch, pending });
}

test("calendar details: before the details arrive, no description is drawn, even if a list carried raw HTML", async ({ page }) => {
  await open(page, "calendar-day");
  // Made-up raw HTML, as an engine that forgot to drop it from the list would give it.
  await serve(page, { descriptionIsHtml: true, description: '<p>Notes</p><iframe src="https://frame.hostile.example/"></iframe><object data="x"></object><form action="https://post.hostile.example/"><input></form><meta http-equiv="refresh" content="0;url=https://go.hostile.example/">' }, true);
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { loadEvents: () => Promise<void> } } } }).hankomail.store.getState().loadEvents());
  await select(page, "Lunch with Priya");
  await expect(panel(page).getByRole("heading", { name: "Lunch with Priya" })).toBeVisible();
  await page.waitForTimeout(300);
  const docs = await page.locator("iframe[title=Message]").evaluateAll((frames) => frames.map((f) => f.getAttribute("srcdoc") ?? ""));
  for (const doc of docs) for (const tag of ["<iframe", "<object", "<form", "<meta http-equiv=\"refresh"]) expect(doc).not.toContain(tag);
  await expect(panel(page).getByRole("region", { name: "Description" })).toHaveCount(0);
});

test("calendar details: a description link that shows one address and leads to another is flagged", async ({ page }) => {
  await open(page, "calendar-day");
  await serve(page, { descriptionIsHtml: true, description: '<p>Join here: <a href="https://evil.example/login">https://teams.microsoft.com/l/meetup-join/abc</a></p>' });
  await select(page, "Lunch with Priya");
  await expect(panel(page).getByText(/leads to evil\.example/)).toBeVisible();
});

test("calendar details: a call link with a name before an @ is not offered", async ({ page }) => {
  await open(page, "calendar-day");
  await serve(page, { videoUrl: "https://meet.google.com%2Fabc-defg-hij@evil.example/x" });
  await select(page, "Lunch with Priya");
  await expect(panel(page).getByRole("heading", { name: "Lunch with Priya" })).toBeVisible();
  await expect(panel(page).getByRole("button", { name: "Join video call" })).toHaveCount(0);
  await panel(page).getByRole("button", { name: "More" }).click(); await expect(page.getByRole("menu", { name: "More" }).getByRole("menuitem", { name: "Copy link" })).toHaveCount(0); await page.keyboard.press("Escape"); await expect(page.getByRole("menu", { name: "More" })).toHaveCount(0);
  await expect(panel(page).getByText(/evil\.example/)).toHaveCount(0);
});

test("calendar details: a call link shows its host only, and a look-alike host is flagged", async ({ page }) => {
  await open(page, "calendar-day");
  await serve(page, { videoUrl: "https://xn--80ak6aa92e.com/meet/123" });
  await select(page, "Lunch with Priya");
  await expect(panel(page).getByRole("button", { name: "Join video call" })).toBeVisible();
  await expect(panel(page).getByText("аррӏе.com", { exact: true })).toBeVisible();
  await expect(panel(page).getByText(/look-alike letters/)).toBeVisible();
});

test("calendar details: in Week view, More then Copy link copies the call link", async ({ page }) => {
  await open(page, "calendar-week");
  await page.evaluate(() => {
    const w = window as unknown as Win & { copied?: string };
    Object.defineProperty(navigator, "clipboard", { value: { writeText: async (t: string) => void (w.copied = t) }, configurable: true });
  });
  await page.getByRole("region", { name: "Week view" }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true }).click();
  const details = page.getByRole("dialog", { name: "Event details" });
  await details.getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Copy link" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as { copied?: string }).copied)).toBe("https://meet.example.com/design-review");
  await expect(page.getByText("Copied", { exact: true })).toBeVisible();
});

test("calendar details: in Week view, Escape closes the More menu first, then the details", async ({ page }) => {
  await open(page, "calendar-week");
  const block = page.getByRole("region", { name: "Week view" }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true });
  await block.click();
  const details = page.getByRole("dialog", { name: "Event details" });
  await details.getByRole("button", { name: "More" }).click();
  await expect(page.getByRole("menu", { name: "More" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu", { name: "More" })).toHaveCount(0);
  await expect(details).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(details).toHaveCount(0);
  await expect(block).toBeFocused();
});

test("calendar details: in Day view, Escape closes the More menu and leaves the panel open", async ({ page }) => {
  await open(page, "calendar-day");
  await review(page).click();
  await panel(page).getByRole("button", { name: "More" }).click();
  await expect(page.getByRole("menu", { name: "More" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu", { name: "More" })).toHaveCount(0);
  await expect(panel(page).getByRole("heading", { name: "Design review" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toHaveCount(0);
});
