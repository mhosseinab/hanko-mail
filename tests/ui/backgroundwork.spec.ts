// The foot of the navigation shows what goes on in the background, moving, with a list of all of it;
// an account being removed says so in its row and cannot be used.
import { test, expect, type Page } from "@playwright/test";

type Store = { getState: () => Record<string, never>; setState: (s: object) => void };
type Win = { hankomail: { store: Store } };

const nav = (page: Page) => page.getByRole("navigation", { name: "Folders" });
const status = (page: Page) => nav(page).getByRole("status");
const line = (page: Page) => nav(page).getByRole("button", { name: /^(Syncing|Saving|Removing|Reading|Downloading|Preparing|Changing)/ });
const list = (page: Page) => page.getByRole("dialog", { name: "In the background" });
const patch = (page: Page, s: object) => page.evaluate((x) => (window as unknown as Win).hankomail.store.setState(x), s);
const sync = (accountId: number, done = 0, total = 0, phase = "bodies") => ({ accountId, phase, done, total, message: "" });

async function open(page: Page, query = "", size = { width: 1440, height: 960 }, theme = "light") {
  await page.setViewportSize(size);
  await page.goto(`/?screen=inbox&theme=${theme}${query}`);
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store);
  await expect(nav(page)).toBeVisible();
}

test("background work: a sync shows that it moves, whose it is and how far it is", async ({ page }) => {
  await open(page, "&syncing");
  await expect(line(page)).toHaveText(/Syncing Personal.*1,240 of 5,000/);
  await expect(line(page).locator(".animate-spin")).toHaveCSS("animation-name", "spin");
});

test("background work: nothing turns when the computer asks for less motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await open(page, "&syncing");
  await expect(line(page).locator(".animate-spin")).toHaveCSS("animation-name", "none");
});

test("background work: each kind has its words", async ({ page }) => {
  await open(page);
  await expect(status(page)).toHaveText("All accounts up to date");
  const meaning = { indexed: 0, total: 0, downloaded: 210e6, downloadBytes: 470e6 };
  for (const [s, words] of [
    [{ saving: true }, /^Saving your change/],
    [{ saving: false, removing: [2] }, /^Removing Work/],
    [{ removing: [], meaningChanging: true }, /^Changing search by meaning/],
    [{ meaningChanging: false, filesProgress: { state: "reading", read: 140, total: 620, reason: null } }, /^Reading attached files, 140 of 620/],
    [{ filesProgress: null, meaning: { ...meaning, state: "downloading" } }, /^Downloading the model, 210 MB of 470 MB/],
    [{ meaning: { ...meaning, state: "indexing", indexed: 1200, total: 2000 } }, /^Preparing your mail, 1,200 of 2,000/],
  ] as const) {
    await patch(page, s);
    await expect(nav(page).getByRole("button", { name: words })).toBeVisible();
  }
  await patch(page, { meaning: null });
  await expect(line(page)).toHaveCount(0);
  await expect(status(page)).toHaveText("All accounts up to date");
});

test("background work: several at once open as a list, by mouse and by keyboard", async ({ page }) => {
  await open(page, "&files=reading&syncing&saving");
  await expect(line(page)).toHaveAccessibleName("Saving your change, 2 more");
  await expect(line(page)).toHaveAttribute("aria-expanded", "false");
  await line(page).click();
  await expect(list(page).getByRole("listitem")).toHaveText([/Saving your change/, /Syncing Personal.*1,240 of 5,000/, /Reading attached files.*140 of 620/]);
  await expect(list(page).getByRole("progressbar", { name: "Syncing Personal" })).toHaveAttribute("aria-valuenow", "1240");
  await line(page).click();
  await expect(list(page)).toHaveCount(0);
  await line(page).focus();
  await page.keyboard.press("Enter");
  await expect(list(page).getByRole("list")).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(list(page).getByRole("list")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(list(page)).toHaveCount(0);
  await expect(line(page)).toBeFocused();
});

test("background work: the open list follows the work, and says when all of it is done", async ({ page }) => {
  await open(page, "&syncing");
  await line(page).click();
  await patch(page, { progress: { 1: sync(1, 2500, 5000) } });
  await expect(list(page)).toContainText("2,500 of 5,000");
  await patch(page, { progress: {} });
  await expect(list(page)).toContainText("All accounts up to date");
  await page.keyboard.press("Escape");
  await expect(list(page)).toHaveCount(0);
  await expect(line(page)).toHaveCount(0);
});

test("background work: a failed account stays first, and the other work can still be opened", async ({ page }) => {
  await open(page, "&syncing&syncerror");
  await patch(page, { progress: { 1: sync(1, 1240, 5000), 2: { ...sync(2, 0, 0, "error"), message: "The server did not answer." } } });
  const failed = nav(page).getByRole("button", { name: "Work needs attention" });
  await expect(failed).toBeVisible();
  const [f, w] = [(await failed.boundingBox())!, (await line(page).boundingBox())!];
  expect(w.y).toBeGreaterThanOrEqual(f.y + f.height);
  await line(page).click();
  await expect(list(page)).toContainText("1,240 of 5,000");
  await page.keyboard.press("Escape");
  await failed.click();
  await expect(page.getByRole("heading", { name: "Your accounts" })).toBeVisible();
});

test("background work: an account being removed no longer asks for attention", async ({ page }) => {
  await open(page, "&syncerror");
  await expect(nav(page).getByRole("button", { name: "Work needs attention" })).toBeVisible();
  await patch(page, { removing: [2] });
  await expect(line(page)).toHaveAccessibleName("Removing Work");
  await expect(nav(page).getByRole("button", { name: "Work needs attention" })).toHaveCount(0);
});

test("background work: a screen reader hears a change of work, not every count", async ({ page }) => {
  await open(page, "&syncing");
  await expect(status(page)).toHaveText("Syncing Personal");
  await status(page).evaluate((el) => {
    const w = window as unknown as { said: number };
    w.said = 0;
    new MutationObserver(() => w.said++).observe(el, { subtree: true, childList: true, characterData: true });
  });
  const said = () => page.evaluate(() => (window as unknown as { said: number }).said);
  await patch(page, { progress: { 1: sync(1, 1300, 5000) } });
  await expect(line(page)).toContainText("1,300 of 5,000");
  expect(await said()).toBe(0);
  await patch(page, { saving: true });
  await expect(status(page)).toHaveText("Saving your change");
  expect(await said()).toBeGreaterThan(0);
});

for (const theme of ["light", "dark"])
  test(`background work: long names are cut, and the height stays the same, ${theme}`, async ({ page }) => {
    await open(page, "", undefined, theme);
    const foot = status(page).locator("..");
    const height = (await foot.boundingBox())!.height;
    const accounts = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().accounts as { id: number; name: string }[]);
    await patch(page, { accounts: accounts.map((a) => ({ ...a, name: `${a.name} of Northstar Accounting and Billing Department` })) });
    const error = { 2: { ...sync(2, 0, 0, "error"), message: "No answer." } };
    for (const s of [{ progress: { 1: sync(1) } }, { progress: { 1: sync(1, 124000, 500000), 2: sync(2) } }, { saving: true, removing: [1] }, { saving: false, removing: [], progress: error }, { progress: { 1: sync(1, 124000, 500000), ...error } }]) {
      await patch(page, s);
      await page.waitForTimeout(50);
      expect((await foot.boundingBox())!.height).toBe(height);
      expect(await nav(page).evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
      // Counts and the number of others are never cut; nothing stands out of the line.
      expect(await foot.evaluate((el) => [...el.querySelectorAll("*")].every((x) => x.closest("[role=status]") || x.getBoundingClientRect().right <= el.getBoundingClientRect().right + 0.5))).toBe(true);
    }
  });

for (const width of [390, 320])
  test(`background work: it fits in the folders of a narrow window, ${width} wide`, async ({ page }) => {
    await page.setViewportSize({ width, height: 844 });
    await page.goto("/?screen=shell&theme=light&syncing&files=reading");
    await page.getByRole("button", { name: "Folders" }).click();
    await line(page).click();
    const box = (await list(page).boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(8);
    expect(box.x + box.width).toBeLessThanOrEqual(width - 8);
    await expect(list(page).getByRole("listitem")).toHaveCount(2);
  });
