// Background work shows where the folder navigation is not on screen: at the foot of the settings
// navigation, and as a turning ring in the top bars of narrower windows.
import { test, expect, type Locator, type Page } from "@playwright/test";

type State = Record<string, (...a: unknown[]) => unknown> & { items: { id: number }[] };
type Win = { hankomail: { store: { getState: () => State; setState: (s: object) => void } } };

const KINDS = /^(Syncing|Saving|Removing|Reading attached|Downloading|Preparing|Changing)/;
const list = (page: Page) => page.getByRole("dialog", { name: "In the background" });
const sign = (page: Page) => page.getByRole("button", { name: KINDS });
const settingsNav = (page: Page) => page.getByRole("navigation", { name: "Settings" });
const patch = (page: Page, s: object) => page.evaluate((x) => (window as unknown as Win).hankomail.store.setState(x), s);
const sync = (accountId: number, done = 0, total = 0, phase = "bodies") => ({ accountId, phase, done, total, message: "" });
const WORK = { progress: { 1: sync(1, 1240, 5000) } };
const IDLE = { progress: {} };

async function open(page: Page, screen: string, width: number, height = 844) {
  await page.setViewportSize({ width, height });
  await page.goto(`/?screen=${screen}&theme=light`);
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store);
  await patch(page, IDLE);
}
const call = (page: Page, name: string, ...args: unknown[]) => page.evaluate(([n, a]) => void (window as unknown as Win).hankomail.store.getState()[n as string](...(a as unknown[])), [name, args] as const);
/** The places of the controls (and of the tagline), without the line or the sign itself. */
const places = async (page: Page, within = "body") => {
  await page.evaluate(() => document.fonts.ready.then(() => new Promise(requestAnimationFrame)));
  return page.evaluate(([sel, kinds]) => [...document.querySelector(sel)!.querySelectorAll("button, input, a[href], nav > span")]
    .filter((e) => e.getClientRects().length && !new RegExp(kinds).test(e.getAttribute("aria-label") ?? ""))
    .map((e) => { const r = e.getBoundingClientRect(); return [e.getAttribute("aria-label") ?? e.textContent, r.x, r.y, r.width, r.height]; }), [within, KINDS.source] as const);
};
async function clearOfOthers(page: Page, s: Locator, width: number) {
  const box = (await s.boundingBox())!;
  expect(Math.min(box.width, box.height)).toBeGreaterThanOrEqual(40);
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(width);
  for (const [name, x, y, w, h] of (await places(page)) as [string, number, number, number, number][])
    expect(x + w <= box.x + 0.5 || x >= box.x + box.width - 0.5 || y + h <= box.y + 0.5 || y >= box.y + box.height - 0.5, `${name} is under the sign`).toBe(true);
}

test("work in Settings: the foot of the navigation shows it, nothing else moves, and it opens the list", async ({ page }) => {
  await open(page, "settings-appearance", 1440, 960);
  await expect(settingsNav(page)).toBeVisible();
  await expect(settingsNav(page).getByText("All accounts up to date")).toHaveCount(0);
  const before = await places(page, "nav");
  await patch(page, WORK);
  const line = settingsNav(page).getByRole("button", { name: "Syncing Personal, 1,240 of 5,000" });
  await expect(line.locator(".animate-spin")).toBeVisible();
  expect(await places(page, "nav")).toEqual(before);
  const [l, tag] = [(await line.boundingBox())!, (await page.getByText("Your mail, your rules").boundingBox())!];
  expect(l.y + l.height).toBeLessThanOrEqual(tag.y);
  await line.focus();
  await page.keyboard.press("Enter");
  await expect(list(page).getByRole("listitem")).toHaveText([/Syncing Personal.*1,240 of 5,000/]);
  await page.keyboard.press("Escape");
  await expect(line).toBeFocused();
});

test("work in Settings: an account that needs attention is named and leads to the accounts", async ({ page }) => {
  await open(page, "settings-appearance", 1440, 960);
  await patch(page, { progress: { 2: sync(2, 0, 0, "error") } });
  await settingsNav(page).getByRole("button", { name: "Work needs attention" }).click();
  await expect(page.getByRole("heading", { name: "Your accounts" })).toBeVisible();
});

test("work in Settings: the smallest window still shows the whole navigation", async ({ page }) => {
  await open(page, "settings-appearance", 1100, 640);
  await patch(page, WORK);
  const tag = (await page.getByText("Your mail, your rules").boundingBox())!;
  expect(tag.y + tag.height).toBeLessThanOrEqual(640 - 16);
  const last = (await settingsNav(page).getByRole("button", { name: "About HankoMail" }).boundingBox())!;
  expect((await sign(page).boundingBox())!.y).toBeGreaterThanOrEqual(last.y + last.height);
});

const NARROW: [string, string, (page: Page) => Promise<void>][] = [
  ["the mail list", "shell", async () => {}],
  ["an open message", "shell", async (page) => {
    await page.waitForFunction(() => (window as unknown as Win).hankomail.store.getState().items.length > 0);
    await page.evaluate(() => { const s = (window as unknown as Win).hankomail.store.getState(); s.selectMessage(s.items[0].id); });
    await expect(page.getByRole("button", { name: "Archive" })).toBeVisible();
  }],
  ["the composer", "shell", async (page) => {
    await page.getByRole("button", { name: "New message" }).click();
    await expect(page.getByRole("button", { name: "Send", exact: true })).toBeVisible();
  }],
  ["Ask Hanko", "shell", async (page) => {
    await patch(page, { chat: [{ id: 1, question: "Who wrote last?", answer: "Nobody.", busy: false, failed: false, steps: [], sources: [] }] });
    await call(page, "toggleAsk");
    await expect(page.getByRole("button", { name: "Clear the questions" })).toBeVisible();
  }],
  ["the search results", "shell", async (page) => {
    await call(page, "setQuery", "launch");
    await expect(page.getByRole("heading", { name: "Search results" })).toBeVisible();
  }],
  ["Settings", "settings-accounts", async (page) => expect(page.getByRole("heading", { name: "Your accounts" })).toBeVisible()],
  ["a settings page with a switch", "settings-ai", async (page) => expect(page.getByRole("heading", { level: 1 })).toBeVisible()],
];
for (const width of [390, 320])
  for (const [where, screen, go] of NARROW)
    test(`work in a narrow window: ${where} has the ring, ${width} wide`, async ({ page }) => {
      await open(page, screen, width);
      await go(page);
      await expect(sign(page)).toHaveCount(0);
      const before = await places(page);
      await patch(page, WORK);
      await expect(sign(page)).toHaveCount(1);
      await expect(sign(page)).toHaveAccessibleName("Syncing Personal, 1,240 of 5,000");
      await expect(sign(page).locator(".animate-spin")).toBeVisible();
      expect(await places(page)).toEqual(before);
      await clearOfOthers(page, sign(page), width);
      await sign(page).click();
      await expect(list(page).getByRole("listitem")).toHaveText([/Syncing Personal.*1,240 of 5,000/]);
      const box = (await list(page).boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(8);
      expect(box.x + box.width).toBeLessThanOrEqual(width - 8);
      await page.keyboard.press("Escape");
      await expect(sign(page)).toBeFocused();
      await patch(page, IDLE);
      await expect(sign(page)).toHaveCount(0);
      expect(await places(page)).toEqual(before);
    });

for (const screen of ["shell", "settings-appearance"])
  test(`work in a window of 1024: the header has the ring, ${screen}`, async ({ page }) => {
    await open(page, screen, 1024, 768);
    const right = () => places(page).then((all) => all.filter(([name]) => ["Ask Hanko", "Settings", "Account"].includes(name as string)));
    const before = await right();
    expect(before).toHaveLength(3);
    await patch(page, WORK);
    await expect(sign(page)).toHaveCount(1);
    expect(await right()).toEqual(before);
    await clearOfOthers(page, sign(page), 1024);
    await sign(page).click();
    await expect(list(page)).toContainText("1,240 of 5,000");
    await page.setViewportSize({ width: 1440, height: 768 });
    await expect(sign(page)).toHaveCount(1);
  });

test("work in a narrow window: a failed account alone shows no ring, and the list stays while the work ends", async ({ page }) => {
  await open(page, "shell", 390);
  await patch(page, { progress: { 2: sync(2, 0, 0, "error") } });
  await expect(page.getByRole("button", { name: /needs attention/ })).toHaveCount(0);
  await patch(page, WORK);
  await sign(page).click();
  await patch(page, IDLE);
  await expect(list(page)).toContainText("All accounts up to date");
  await page.keyboard.press("Escape");
  await expect(list(page)).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Folders" })).toBeFocused();
});

test("focus: when the line or the ring goes away with the focus, the control before it has it", async ({ page }) => {
  await open(page, "shell", 390);
  await patch(page, WORK);
  await sign(page).focus();
  await patch(page, IDLE);
  await expect(page.getByRole("button", { name: "Folders" })).toBeFocused();
  // Focus that is elsewhere stays there.
  await page.getByRole("searchbox").focus();
  await patch(page, WORK);
  await patch(page, IDLE);
  await expect(page.getByRole("searchbox")).toBeFocused();

  await open(page, "settings-appearance", 1440, 960);
  await patch(page, WORK);
  await sign(page).focus();
  await patch(page, IDLE);
  await expect(settingsNav(page).getByRole("button", { name: "About HankoMail" })).toBeFocused();

  await open(page, "settings-appearance", 390);
  await patch(page, WORK);
  await sign(page).focus();
  await patch(page, IDLE);
  await expect(page.getByRole("heading", { name: "Appearance", level: 1 })).toBeFocused();
});

test("focus: in the folders too, also when the work ends while its list is open", async ({ page }) => {
  await open(page, "inbox", 1440, 960);
  const nav = page.getByRole("navigation", { name: "Folders" });
  const inNav = () => nav.evaluate((n) => n.contains(document.activeElement));
  await patch(page, WORK);
  await sign(page).focus();
  await patch(page, IDLE);
  await expect.poll(inNav).toBe(true);
  await page.evaluate(() => (document.activeElement as HTMLElement).blur());
  await patch(page, WORK);
  await sign(page).focus();
  await page.keyboard.press("Enter");
  await expect(list(page).getByRole("list")).toBeFocused();
  await patch(page, IDLE);
  await page.keyboard.press("Escape");
  await expect.poll(inNav).toBe(true);
});

test("focus: a confirmed removal leaves it on the account's row, then on the page's heading", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-accounts&theme=light&removing");
  const row = page.getByLabel(/^Work, \S+@/);
  await row.getByRole("button", { name: "Remove" }).click();
  await page.keyboard.press("Escape");
  await expect(row.getByRole("button", { name: "Remove" })).toBeFocused();
  await row.getByRole("button", { name: "Remove" }).click();
  await page.getByRole("button", { name: "Remove account" }).click();
  await expect(row).toBeFocused();
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    const accounts = store.getState().accounts as unknown as { name: string }[];
    store.setState({ accounts: accounts.filter((a) => a.name !== "Work"), removing: [] });
  });
  await expect(page.getByRole("heading", { name: "Accounts", level: 1 })).toBeFocused();
});

test("the list: a long title and its amount are both whole", async ({ page }) => {
  for (const width of [1440, 320]) {
    await open(page, width === 320 ? "shell" : "inbox", width);
    await patch(page, { meaning: { state: "downloading", indexed: 0, total: 0, downloaded: 210e6, downloadBytes: 470e6 } });
    await sign(page).click();
    const title = list(page).getByText("Downloading the model");
    expect(await title.evaluate((e) => e.scrollWidth <= e.clientWidth)).toBe(true);
    const [t, c] = [(await title.boundingBox())!, (await list(page).getByText("210 MB of 470 MB").boundingBox())!];
    expect(c.y).toBeGreaterThanOrEqual(t.y + t.height);
  }
});

test("work in Ask: with a conversation, the title stays on one line beside the ring at 320", async ({ page }) => {
  await open(page, "shell", 320);
  await patch(page, { chat: [{ id: 1, question: "Who wrote last?", answer: "Nobody.", busy: false, failed: false, steps: [], sources: [] }] });
  await call(page, "toggleAsk");
  const title = page.getByRole("heading", { name: "Ask Hanko" });
  const height = (await title.boundingBox())!.height;
  await patch(page, WORK);
  await expect(sign(page)).toBeVisible();
  expect((await title.boundingBox())!.height).toBe(height);
});
