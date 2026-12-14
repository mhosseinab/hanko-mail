// R2-4: the reading pane — links leave through openLink, hidden images are not fetched, keys and paging.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { selectMessage: (id: number) => Promise<void>; items: { id: number; unread: boolean }[] } } }; opened?: string };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });

async function open(page: Page, id: number, watch?: (url: string) => void) {
  await page.setViewportSize({ width: 1440, height: 960 });
  if (watch) page.on("request", (r) => watch(r.url()));
  await page.goto("/?screen=inbox&theme=light");
  await page.evaluate(() => (window.open = ((u: string) => (((window as unknown as Win).opened = u), null)) as typeof window.open));
  await page.evaluate((id) => (window as unknown as Win).hankomail.store.getState().selectMessage(id), id);
}

test("reading: a link in the body opens through openLink and the frame stays on the message", async ({ page }) => {
  await open(page, 7);
  const frame = page.frameLocator("iframe[title=Message]");
  await frame.getByText("Read the full notes").click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).opened)).toBe("https://northstar.example/notes/december-2026");
  await expect(frame.getByText("A quieter workspace, a clearer inbox")).toBeVisible();
});

test("reading: with images hidden, no remote image is requested", async ({ page }) => {
  // Counted where a request would leave the browser: the frame's policy stops them before that
  // (Chromium still reports them as requests that failed with "csp").
  const asked: string[] = [];
  await page.route("https://images.northstar.example/**", (r) => (asked.push(r.request().url()), r.abort()));
  await open(page, 7);
  await expect(page.frameLocator("iframe[title=Message]").getByText("Pinned mail stays put")).toBeVisible();
  await page.waitForTimeout(300);
  expect(asked).toEqual([]);
});

test("reading: ctrl-u marks the open message unread and its row changes", async ({ page }) => {
  await open(page, 1);
  await page.locator("body").click({ position: { x: 1000, y: 700 } });
  await page.keyboard.press("Control+u");
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().items.find((m) => m.id === 1)?.unread)).toBe(true);
});

test("reading: next and previous follow the list", async ({ page }) => {
  await open(page, 1);
  await expect(pane(page).getByText("1 of 24")).toBeVisible();
  await pane(page).getByRole("button", { name: "Next message" }).click();
  await expect(pane(page).getByRole("heading", { name: "Design review moved to 14:00" })).toBeVisible();
  await expect(pane(page).getByText("2 of 24")).toBeVisible();
  await pane(page).getByRole("button", { name: "Previous message" }).click();
  await expect(pane(page).getByRole("heading", { name: "Launch checklist — final review" })).toBeVisible();
});

test("reading: opening another message starts it at the top", async ({ page }) => {
  await open(page, 7);
  await page.setViewportSize({ width: 1440, height: 420 }); // short, so both messages scroll
  await expect(page.frameLocator("iframe[title=Message]").getByText("Pinned mail stays put")).toBeVisible();
  const conversation = pane(page).getByLabel("Conversation", { exact: true });
  await conversation.evaluate((el) => (el.scrollTop = 400));
  expect(await conversation.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selectMessage(1));
  await expect.poll(() => page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { detail: { id: number } | null } } } }).hankomail.store.getState().detail?.id)).toBe(1);
  const after = pane(page).getByLabel("Conversation", { exact: true });
  expect(await after.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeGreaterThan(0);
  expect(await after.evaluate((el) => el.scrollTop)).toBe(0);
});

for (const [theme, space] of [["dark", 16], ["light", 0]] as const) {
  test(`reading: mail on its white sheet keeps ${space} px from the sheet's edges in the ${theme} theme`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await page.goto(`/?screen=inbox&theme=${theme}`);
    await page.evaluate(() => {
      const { backend } = (window as unknown as { hankomail: { backend: { getMessage: (id: number) => Promise<object> } } }).hankomail;
      const read = backend.getMessage;
      backend.getMessage = async (id) => ({ ...(await read(id)), html: `<div style="color:#000">${"Made-up words that fill the line. ".repeat(20)}</div>` });
    });
    await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selectMessage(7));
    const frame = page.locator("iframe[title=Message]");
    const text = frame.contentFrame().getByText("Made-up words");
    await expect(text).toBeVisible();
    const gaps = async () => {
      const [f, t] = [await frame.boundingBox(), await text.boundingBox()];
      return f && t && [t.x - f.x, t.y - f.y, f.x + f.width - t.x - t.width, f.y + f.height - t.y - t.height].map(Math.round);
    };
    await expect.poll(gaps).toEqual([space, space, space, space]);
  });
}
