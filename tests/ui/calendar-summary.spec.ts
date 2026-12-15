// The event summary (frame 36a) beside the event, and its full details (frame 36b): a wide window in
// two columns, the description on the left and the guests on the right. The sample "now" is
// Thursday 10 December 2026.
import { test, expect, type Page } from "@playwright/test";

test.use({ locale: "en-GB" });

const card = (page: Page) => page.getByRole("dialog", { name: "Event details" });
const review = (page: Page) => page.getByRole("region", { name: "Week view" }).getByRole("button", { name: "Design review, 14:00 – 15:00, Work", exact: true });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-week&theme=light");
  await review(page).click();
  await expect(card(page).getByRole("heading", { name: "Design review" })).toBeVisible();
}

test("event summary: opens beside the event, 520 wide, with the guest count but not the guest list", async ({ page }) => {
  await open(page);
  const box = (await card(page).boundingBox())!;
  const event = (await review(page).boundingBox())!;
  expect(Math.round(box.width)).toBe(520);
  const beside = box.x >= event.x + event.width - 1 || box.x + box.width <= event.x + 1;
  expect(beside).toBe(true);
  await expect(card(page).getByText("3 guests · 2 going, 1 no answer")).toBeVisible();
  await expect(card(page).getByRole("region", { name: "Guests" })).toHaveCount(0);
  await expect(card(page).getByRole("button", { name: "Open full details" })).toBeVisible();
});

test("event full details: Open full details shows a wide window, the description left of the guests", async ({ page }) => {
  await open(page);
  await card(page).getByRole("button", { name: "Open full details" }).click();
  const box = (await card(page).boundingBox())!;
  expect(Math.round(box.width)).toBe(1080);
  expect(Math.abs(box.x + box.width / 2 - 720)).toBeLessThanOrEqual(1);
  const description = (await card(page).getByRole("region", { name: "Description" }).boundingBox())!;
  const guests = (await card(page).getByRole("region", { name: "Guests" }).boundingBox())!;
  expect(guests.x).toBeGreaterThan(description.x + description.width - 1);
  await page.keyboard.press("Escape");
  await expect(card(page)).toHaveCount(0);
  await expect(review(page)).toBeFocused();
});

test("event summary: Join video call has a video icon before its label", async ({ page }) => {
  await open(page);
  await expect(card(page).getByRole("button", { name: "Join video call" }).locator("svg")).toHaveCount(1);
});

test("event summary: laid out as frame 36a, calendar on top, meeting card, organiser with initials, Going? inline", async ({ page }) => {
  await open(page);
  const c = card(page);
  const label = (await c.getByText("Work · Microsoft", { exact: true }).boundingBox())!;
  const title = (await c.getByRole("heading", { name: "Design review" }).boundingBox())!;
  expect(label.y + label.height).toBeLessThanOrEqual(title.y);
  const meeting = c.getByRole("group", { name: "Video call" });
  await expect(meeting.getByText("meet.example.com")).toBeVisible();
  await expect(meeting.getByRole("button", { name: "Join video call" })).toHaveText("Join");
  await expect(c.getByText("NP", { exact: true })).toBeVisible();
  await expect(c.getByText("Nina Park (organiser)")).toBeVisible();
  await expect(c.getByText("3 guests · 2 going, 1 no answer")).toBeVisible();
  await expect(c.getByText(/^Agenda:/)).toBeVisible();
  await expect(c.getByText("10 minutes before")).toHaveCount(0);
  const going = c.getByRole("group", { name: "Going?" });
  const caption = (await c.getByText("Going?", { exact: true }).boundingBox())!;
  const yes = (await going.getByRole("button", { name: "Yes" }).boundingBox())!;
  expect(Math.abs(caption.y + caption.height / 2 - (yes.y + yes.height / 2))).toBeLessThanOrEqual(2);
  await expect(going.getByRole("button", { name: "Yes" }).locator("svg")).toHaveCount(1);
});

test("event full details: label rows on the left, the organiser and each guest with an answer on the right", async ({ page }) => {
  await open(page);
  await card(page).getByRole("button", { name: "Open full details" }).click();
  const c = card(page);
  for (const label of ["When", "Repeats", "Reminder"]) await expect(c.getByText(label, { exact: true })).toBeVisible();
  await expect(c.getByText("10 minutes before")).toBeVisible();
  const guests = c.getByRole("region", { name: "Guests" });
  await expect(guests.getByText("2 going · 1 no answer")).toBeVisible();
  await expect(guests.getByText("Sam Okafor")).toBeVisible();
  await expect(guests.getByText("No answer", { exact: true })).toBeVisible();
  await expect(c.getByRole("region", { name: "Organiser" }).getByText("Nina Park")).toBeVisible();
  await expect(c.getByRole("button", { name: "Edit event" })).toHaveText("Edit");
});

test("event full details: Reply to organiser starts a message to the organiser about the event", async ({ page }) => {
  // The whole app, so the mail side has its composer.
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=shell&theme=light");
  await page.evaluate(() => (window as unknown as { hankomail: { store: { setState: (s: object) => void } } }).hankomail.store.setState({ view: "calendar", calendarMode: "week" }));
  await review(page).click();
  await card(page).getByRole("button", { name: "Open full details" }).click();
  await card(page).getByRole("button", { name: "Reply to organiser" }).click();
  await expect(page.getByRole("textbox", { name: "Subject" })).toHaveValue("Re: Design review");
  await expect(page.getByText("nina.park@northstar.example").first()).toBeVisible();
});
