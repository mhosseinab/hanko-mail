// S10: the dialog for a new or changed event (frames 33 and 33b), and the details panel's popover
// staying in order while the app re-renders (R-27). Runs in two time zones (tz-berlin, tz-la); the
// sample "now" is Thursday 10 December 2026.
import { test, expect, type Page } from "@playwright/test";

type Event = { id: number; title: string; seriesId: string | null; startUtc: number | null; description: string; descriptionIsHtml: boolean };
type Store = { getState: () => { calendarStatus: string; selected: number[]; selectEvent: (id: number | null) => void }; setState: (s: object) => void };
type Backend = { listEvents: (from: number, to: number) => Promise<Event[]>; getEvent: (id: number) => Promise<Event> };
type Win = { hankomail: { store: Store; backend: Backend }; copied?: string };

test.use({ locale: "en-GB" });

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().calendarStatus)).toBe("ready");
}

/** Re-renders the whole shell, as any change to what it shows does. */
const rerender = (page: Page) => page.evaluate(() => {
  const { store } = (window as unknown as Win).hankomail;
  store.setState({ selected: [...store.getState().selected] });
});

test("calendar dialog: in Week view, a re-render with More open keeps the menu on top: Escape closes only the menu, and Copy link still copies", async ({ page }) => {
  await open(page, "calendar-week");
  await page.evaluate(() => {
    const w = window as unknown as Win;
    Object.defineProperty(navigator, "clipboard", { value: { writeText: async (t: string) => void (w.copied = t) }, configurable: true });
  });
  await page.getByRole("region", { name: "Week view" }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true }).click();
  const details = page.getByRole("dialog", { name: "Event details" });
  const menu = page.getByRole("menu", { name: "More" });
  await details.getByRole("button", { name: "More" }).click();
  await expect(menu).toBeVisible();
  await rerender(page);
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await expect(details).toBeVisible();

  await details.getByRole("button", { name: "More" }).click();
  await expect(menu).toBeVisible();
  await rerender(page);
  await page.getByRole("menuitem", { name: "Copy link" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).copied)).toBe("https://meet.example.com/design-review");
  await expect(page.getByText("Copied", { exact: true })).toBeVisible();
});

const dialog = (page: Page) => page.getByRole("dialog", { name: "New event" });
const week = (page: Page) => page.getByRole("region", { name: "Week view" });
const day = (page: Page, name: string) => week(page).getByRole("group", { name, exact: true });
const time = (page: Page, which: "Starts" | "Ends") => page.getByRole("textbox", { name: `${which} time` });
const date = (page: Page, which: "Starts" | "Ends") => page.getByLabel(`${which} date`);
const newEvent = (page: Page) => page.getByRole("navigation", { name: "Calendars" }).getByRole("button", { name: "New event" });

/** Selects the first sample event called `title` through the store, as a click would. */
async function select(page: Page, title: string) {
  await page.evaluate(async (title) => {
    const { store, backend } = (window as unknown as Win).hankomail;
    const all = await backend.listEvents(0, 2 ** 31);
    store.getState().selectEvent(all.find((e) => e.title === title)!.id);
  }, title);
}

test("calendar dialog: New event opens frame 33 on the title, at the next whole hour; Save puts it in Week view and the focus goes back", async ({ page }) => {
  await open(page, "calendar-week");
  await newEvent(page).click();
  await expect(dialog(page)).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Title" })).toBeFocused();
  await expect(time(page, "Starts")).toHaveValue("11:00");
  await expect(date(page, "Starts")).toHaveValue("2026-12-10");
  await expect(time(page, "Ends")).toHaveValue("12:00");
  await expect(dialog(page).getByText("Ends · 1 hour", { exact: true })).toBeVisible();
  await expect(dialog(page).getByRole("group", { name: "Calendar" }).getByRole("button", { name: "Personal · Gmail" })).toHaveAttribute("aria-pressed", "true");
  await expect(dialog(page).getByRole("group", { name: "Calendar" }).getByRole("button")).toHaveText(["Personal · Gmail", "Family · Gmail", "Work · Microsoft"]);
  await expect(dialog(page).getByRole("button", { name: "Task" })).toBeDisabled();
  // The zone row is there only when asked for: the event is in this computer's zone.
  await expect(dialog(page).getByRole("button", { name: "Time zone", exact: true })).toHaveCount(0);
  await dialog(page).getByRole("button", { name: "Change time zone" }).click();
  await expect(dialog(page).getByText("Same as this computer · change only for events elsewhere")).toBeVisible();
  await page.getByRole("textbox", { name: "Title" }).fill("Pottery class");
  await dialog(page).getByRole("button", { name: "Save" }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(day(page, "Thursday, 10 December 2026").getByRole("button", { name: "Pottery class, 11:00 – 12:00, Personal", exact: true })).toBeVisible();
  await expect(newEvent(page)).toBeFocused();
});

test("calendar dialog: a click on empty time opens it at that slot, and a drag sets the end", async ({ page }) => {
  await open(page, "calendar-week");
  const wed = day(page, "Wednesday, 9 December 2026");
  const box = (await wed.boundingBox())!;
  await page.mouse.click(box.x + 20, box.y + 8 * 52 + 10);
  await expect(time(page, "Starts")).toHaveValue("08:00");
  await expect(date(page, "Starts")).toHaveValue("2026-12-09");
  await expect(time(page, "Ends")).toHaveValue("09:00");
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await page.mouse.move(box.x + 20, box.y + 12 * 52 + 5);
  await page.mouse.down();
  await page.mouse.move(box.x + 20, box.y + 13 * 52 + 20, { steps: 4 });
  await page.mouse.move(box.x + 20, box.y + 14 * 52 + 20, { steps: 4 });
  await page.mouse.up();
  await expect(time(page, "Starts")).toHaveValue("12:00");
  await expect(time(page, "Ends")).toHaveValue("14:30");
});

test("calendar dialog: the end follows the start; an end before the start suggests one, which fixes it", async ({ page }) => {
  await open(page, "calendar-week");
  await newEvent(page).click();
  await time(page, "Starts").fill("15:00");
  await time(page, "Starts").press("Tab");
  await expect(time(page, "Ends")).toHaveValue("16:00");
  await time(page, "Ends").fill("9am");
  await time(page, "Ends").press("Enter");
  await expect(time(page, "Ends")).toHaveValue("09:00");
  const fix = dialog(page).getByRole("button", { name: "Ends at 16:00?" });
  await expect(fix).toBeVisible();
  await fix.click();
  await expect(time(page, "Ends")).toHaveValue("16:00");
  await expect(dialog(page).getByText("Ends · 1 hour", { exact: true })).toBeVisible();
});

test("calendar dialog: Ctrl+Enter saves, and an untitled event shows as (No title)", async ({ page }) => {
  await open(page, "calendar-week");
  await newEvent(page).click();
  await time(page, "Starts").fill("7:00");
  await time(page, "Starts").press("Control+Enter");
  await expect(dialog(page)).toHaveCount(0);
  await expect(day(page, "Thursday, 10 December 2026").getByRole("button", { name: "(No title), 07:00 – 08:00, Personal", exact: true })).toBeVisible();
});

test("calendar dialog: Escape with changes asks first; without changes it just closes", async ({ page }) => {
  await open(page, "calendar-week");
  await newEvent(page).click();
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
  await newEvent(page).click();
  await page.getByRole("textbox", { name: "Title" }).fill("Half-typed");
  await page.keyboard.press("Escape");
  const ask = page.getByRole("dialog", { name: "Discard changes?" });
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Keep editing" }).click();
  await expect(ask).toHaveCount(0);
  await expect(page.getByRole("textbox", { name: "Title" })).toHaveValue("Half-typed");
  await dialog(page).getByRole("button", { name: "Close" }).click();
  await ask.getByRole("button", { name: "Discard" }).click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(week(page).getByText("Half-typed")).toHaveCount(0);
  await expect(newEvent(page)).toBeFocused();
});

test("calendar dialog: guests come from the address book, with where invitations are sent from", async ({ page }) => {
  await open(page, "calendar-week");
  await newEvent(page).click();
  const guests = dialog(page).getByRole("region", { name: "Guests" });
  await guests.getByRole("textbox").fill("marc");
  await page.getByRole("option", { name: /Marcus Lee/ }).first().click();
  await expect(guests.getByText("Marcus Lee", { exact: true })).toBeVisible();
  await expect(guests.getByRole("heading", { name: "Guests · 1" })).toBeVisible();
  await expect(guests.getByText(/^Invitations are sent from .+, your Personal account\.$/)).toBeVisible();
});

test("calendar dialog: Edit of a repeating event asks This event or All events, and changes only this one", async ({ page }) => {
  await open(page, "calendar-week");
  await select(page, "Standup");
  const details = page.getByRole("dialog", { name: "Event details" });
  await details.getByRole("button", { name: "Edit event" }).click();
  const edit = page.getByRole("dialog", { name: "Edit event" });
  await expect(edit.getByRole("textbox", { name: "Title" })).toHaveValue("Standup");
  await edit.getByRole("textbox", { name: "Title" }).fill("Standup (short)");
  await edit.getByRole("button", { name: "Save" }).click();
  const ask = page.getByRole("dialog", { name: "Change repeating event" });
  await ask.getByRole("button", { name: "This event" }).click();
  await expect(edit).toHaveCount(0);
  await expect(day(page, "Monday, 7 December 2026").getByRole("button", { name: /^Standup \(short\), 09:30/ })).toBeVisible();
  await expect(day(page, "Tuesday, 8 December 2026").getByRole("button", { name: /^Standup, 09:30/ })).toBeVisible();
});


const details = (page: Page) => page.getByRole("dialog", { name: "Event details" });
/** Opens More in the details and chooses `item`. */
async function more(page: Page, item: string) {
  await details(page).getByRole("button", { name: "More" }).click();
  await page.getByRole("menu", { name: "More" }).getByRole("menuitem", { name: item }).click();
}

test("calendar dialog: the details header is Edit, More, Close; More holds Delete, and Copy link only with a call link", async ({ page }) => {
  await open(page, "calendar-week");
  await select(page, "Design review");
  await expect(details(page).getByRole("heading", { name: "Design review" })).toBeVisible();
  const header = details(page).getByRole("button", { name: /^(Edit event|More|Close details|Delete event)$/ });
  await expect(header).toHaveCount(3);
  expect(await header.evaluateAll((b) => b.map((x) => x.getAttribute("aria-label")))).toEqual(["Edit event", "More", "Close details"]);
  await details(page).getByRole("button", { name: "More" }).click();
  await expect(page.getByRole("menu", { name: "More" }).getByRole("menuitem")).toHaveText(["Copy link", "Delete event"]);
  await page.keyboard.press("Escape");
  await select(page, "Gym");
  await expect(details(page).getByRole("heading", { name: "Gym" })).toBeVisible();
  await details(page).getByRole("button", { name: "More" }).click();
  await expect(page.getByRole("menu", { name: "More" }).getByRole("menuitem")).toHaveText(["Delete event"]);
});

test("calendar dialog: Delete in More asks which events of a series, and All events removes them", async ({ page }) => {
  await open(page, "calendar-week");
  await select(page, "Standup");
  await more(page, "Delete event");
  await page.getByRole("dialog", { name: "Delete repeating event" }).getByRole("button", { name: "All events" }).click();
  await expect(week(page).getByRole("button", { name: /^Standup,/ })).toHaveCount(0);
  await expect(details(page)).toHaveCount(0);
  await expect(page.getByText("Event deleted", { exact: true })).toBeVisible();
});

test("calendar dialog: Delete of a single event asks first; Escape closes only the question, and Cancel keeps it", async ({ page }) => {
  await open(page, "calendar-week");
  await select(page, "Gym");
  await more(page, "Delete event");
  const ask = page.getByRole("dialog", { name: "Delete event" });
  await expect(ask).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);
  await expect(details(page).getByRole("heading", { name: "Gym" })).toBeVisible();
  await more(page, "Delete event");
  await ask.getByRole("button", { name: "Cancel" }).click();
  await expect(details(page).getByRole("heading", { name: "Gym" })).toBeVisible();
  await more(page, "Delete event");
  await ask.getByRole("button", { name: "Delete" }).click();
  await expect(week(page).getByRole("button", { name: /^Gym,/ })).toHaveCount(0);
});

test("calendar dialog: a click inside the Edit dialog leaves the details popover beneath it open", async ({ page }) => {
  await open(page, "calendar-week");
  await select(page, "Gym");
  await details(page).getByRole("button", { name: "Edit event" }).click();
  const edit = page.getByRole("dialog", { name: "Edit event" });
  await edit.getByRole("textbox", { name: "Location" }).click();
  await edit.getByRole("button", { name: "Close" }).click();
  await expect(edit).toHaveCount(0);
  await expect(details(page).getByRole("heading", { name: "Gym" })).toBeVisible();
  await expect(details(page).getByRole("button", { name: "Edit event" })).toBeFocused();
});

test("calendar dialog: a read-only calendar's event has no Edit, Delete or empty More", async ({ page }) => {
  await open(page, "calendar-week");
  await select(page, "Lantern Day");
  await expect(details(page).getByRole("heading", { name: "Lantern Day" })).toBeVisible();
  await expect(details(page).getByRole("button", { name: "Edit event" })).toHaveCount(0);
  await expect(details(page).getByRole("button", { name: "More" })).toHaveCount(0);
});

test("calendar dialog: Escape on the guest suggestions closes only them; the dialog stays and asks nothing", async ({ page }) => {
  await open(page, "calendar-week");
  await newEvent(page).click();
  const guests = dialog(page).getByRole("region", { name: "Guests" });
  await guests.getByRole("textbox").fill("a");
  await expect(page.getByRole("listbox", { name: "Suggestions" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox", { name: "Suggestions" })).toHaveCount(0);
  await expect(page.getByRole("dialog", { name: "Discard changes?" })).toHaveCount(0);
  await expect(dialog(page)).toBeVisible();
});

test("calendar dialog: Edit of Design review has its four guests and keeps its description", async ({ page }) => {
  await open(page, "calendar-week");
  await select(page, "Design review");
  await details(page).getByRole("button", { name: "Edit event" }).click();
  const edit = page.getByRole("dialog", { name: "Edit event" });
  await expect(edit.getByRole("region", { name: "Guests" }).getByRole("heading", { name: "Guests · 4" })).toBeVisible();
  await expect(edit.getByRole("textbox", { name: "Description" })).toHaveValue(/^Agenda:/);
  await edit.getByRole("textbox", { name: "Title" }).fill("Design review!");
  await edit.getByRole("button", { name: "Save" }).click();
  await page.getByRole("dialog", { name: "Change repeating event" }).getByRole("button", { name: "This event" }).click();
  await expect(edit).toHaveCount(0);
  const kept = await page.evaluate(async () => {
    const { backend } = (window as unknown as Win).hankomail;
    const e = (await backend.listEvents(0, 2 ** 31)).find((x) => x.title === "Design review!")!;
    return (await backend.getEvent(e.id)).description;
  });
  expect(kept).toContain("Bring your open questions.");
});

test("calendar dialog: an HTML description is kept when the event is saved without touching it", async ({ page }) => {
  await open(page, "calendar-week");
  const id = await page.evaluate(async () => {
    const { backend } = (window as unknown as Win).hankomail;
    const e = (await backend.listEvents(0, 2 ** 31)).find((x) => x.title === "Gym")!;
    const full = await backend.getEvent(e.id);
    Object.assign(full, { description: "<p>Bring <b>shoes</b></p>", descriptionIsHtml: true });
    (backend as unknown as { getEvent: (id: number) => Promise<Event> }).getEvent = async () => ({ ...full });
    return e.id;
  });
  await select(page, "Gym");
  await details(page).getByRole("button", { name: "Edit event" }).click();
  const edit = page.getByRole("dialog", { name: "Edit event" });
  await edit.getByRole("textbox", { name: "Title" }).fill("Gym and sauna");
  const sent = page.evaluate(() => new Promise<unknown>((done) => {
    const b = (window as unknown as Win).hankomail.backend as unknown as { updateEvent: (...a: unknown[]) => Promise<void> };
    const real = b.updateEvent;
    b.updateEvent = (...a) => (done(a[1]), real(...a));
  }));
  await edit.getByRole("button", { name: "Save" }).click();
  expect(((await sent) as { description: string | null }).description).toBeNull();
  expect(id).toBeGreaterThan(0);
});

test("calendar dialog: Edit waits for the event's details", async ({ page }) => {
  await open(page, "calendar-week");
  await page.evaluate(() => {
    const b = (window as unknown as Win).hankomail.backend;
    b.getEvent = () => new Promise(() => {});
  });
  await select(page, "Gym");
  await expect(details(page).getByRole("heading", { name: "Gym" })).toBeVisible();
  await expect(details(page).getByRole("button", { name: "Edit event" })).toBeDisabled();
});

test("calendar dialog: Edit of an untitled event leaves the title empty", async ({ page }) => {
  await open(page, "calendar-week");
  await newEvent(page).click();
  await time(page, "Starts").fill("7:00");
  await dialog(page).getByRole("button", { name: "Save" }).click();
  await day(page, "Thursday, 10 December 2026").getByRole("button", { name: "(No title), 07:00 – 08:00, Personal", exact: true }).click();
  await details(page).getByRole("button", { name: "Edit event" }).click();
  await expect(page.getByRole("dialog", { name: "Edit event" }).getByRole("textbox", { name: "Title" })).toHaveValue("");
});

test("calendar dialog: a drag upward spans the dragged range", async ({ page }) => {
  await open(page, "calendar-week");
  const box = (await day(page, "Wednesday, 9 December 2026").boundingBox())!;
  await page.mouse.move(box.x + 20, box.y + 14 * 52 + 20);
  await page.mouse.down();
  await page.mouse.move(box.x + 20, box.y + 13 * 52, { steps: 4 });
  await page.mouse.move(box.x + 20, box.y + 12 * 52 + 5, { steps: 4 });
  await page.mouse.up();
  await expect(time(page, "Starts")).toHaveValue("12:00");
  await expect(time(page, "Ends")).toHaveValue("14:30");
});

test("calendar dialog: the title shows a visible line when it has the focus", async ({ page }) => {
  await open(page, "calendar-week");
  await newEvent(page).click();
  const title = page.getByRole("textbox", { name: "Title" });
  await expect(title).toBeFocused();
  const line = () => title.evaluate((el) => { const s = getComputedStyle(el.parentElement!); return `${s.borderBottomWidth} ${s.borderBottomColor}`; });
  const focused = await line();
  await page.getByRole("textbox", { name: "Location" }).focus();
  const blurred = await line();
  expect(focused).not.toBe(blurred);
  expect(parseFloat(focused)).toBeGreaterThanOrEqual(2);
});
