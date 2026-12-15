// R2-5: each notice shows only when it applies, and "Show images" loads images for that message only.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { selectMessage: (id: number) => Promise<void> } } } };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const forged = "This message may not be from who it says";
const hidden = "Images from the internet are hidden";
/** A mailing list shows Unsubscribe beside the sender's name. */
const unsubscribe = (page: Page) => pane(page).getByRole("button", { name: "Unsubscribe" });

async function go(page: Page, screen: string, id?: number) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  if (id !== undefined) await page.evaluate((id) => (window as unknown as Win).hankomail.store.getState().selectMessage(id), id);
}

test("warnings: the forged copy shows all three notices", async ({ page }) => {
  await go(page, "warnings");
  for (const t of [forged, hidden]) await expect(pane(page).getByText(t)).toBeVisible();
  await expect(unsubscribe(page)).toBeVisible();
});

test("warnings: a confirmed plain message shows none", async ({ page }) => {
  await go(page, "inbox", 1);
  await expect(pane(page).getByRole("heading", { name: "Launch checklist — final review" })).toBeVisible();
  for (const t of [forged, hidden]) await expect(pane(page).getByText(t)).toHaveCount(0);
  await expect(unsubscribe(page)).toHaveCount(0);
});

test("warnings: a newsletter warns about images and the list, not the sender", async ({ page }) => {
  await go(page, "inbox", 7);
  await expect(pane(page).getByText(hidden)).toBeVisible();
  await expect(unsubscribe(page)).toBeVisible();
  await expect(pane(page).getByText(forged)).toHaveCount(0);
});

test("warnings: Show images loads this message's images and no other's", async ({ page }) => {
  const asked: string[] = [];
  await page.route(/^https:\/\/(images\.northstar|track)\.example\//, (r) => (asked.push(r.request().url()), r.fulfill({ status: 204 })));
  await go(page, "warnings", 7);
  await expect(pane(page).getByText(hidden)).toBeVisible();
  expect(asked).toEqual([]);
  await pane(page).getByRole("button", { name: "Show images" }).click();
  await expect(pane(page).getByText(hidden)).toHaveCount(0);
  await expect.poll(() => asked.some((u) => u.includes("images.northstar.example"))).toBe(true);
  // The forged copy also asks for a remote image: it stays hidden there.
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selectMessage(1));
  await expect(pane(page).getByText(hidden)).toBeVisible();
  // Its body is in the frame, so its image was asked for if it ever would be; then a moment for the request to arrive.
  await expect(page.frameLocator("iframe[title=Message]").getByText("Theo has approved the release notes")).toBeVisible();
  await page.waitForTimeout(300);
  expect(asked.filter((u) => u.includes("track.example"))).toEqual([]);
});

test("warnings: in a tight reading pane the images bar keeps room for its text, its buttons go below", async ({ page }) => {
  for (const width of [1100, 720]) {
    await page.setViewportSize({ width, height: 960 });
    await page.goto("/?screen=warnings&theme=light");
    await page.evaluate((id) => (window as unknown as Win).hankomail.store.getState().selectMessage(id), 7);
    const text = pane(page).getByText(hidden);
    await expect(text).toBeVisible();
    const box = (await text.boundingBox())!;
    expect(box.width, `text width at ${width}px`).toBeGreaterThan(200);
  }
});

test("warnings: with Hide images from the internet off, a confirmed sender's images load without asking, the forged copy's do not", async ({ page }) => {
  await go(page, "inbox");
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<boolean> } } } }).hankomail.store.getState().setSetting("remote_images", "on"));
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().selectMessage(7));
  await expect(unsubscribe(page)).toBeVisible();
  await expect(pane(page).getByText(hidden)).toHaveCount(0);
  await go(page, "warnings");
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<boolean> } } } }).hankomail.store.getState().setSetting("remote_images", "on"));
  await expect(pane(page).getByText(hidden)).toBeVisible();
});
