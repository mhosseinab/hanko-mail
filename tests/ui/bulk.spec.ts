// R2-7: bulk selection — one call for all ticked, Undo restores them, and select the whole folder.
import { test, expect, type Page } from "@playwright/test";

type Api = { moveMessages: (ids: number[], t: object) => Promise<number[]>; listMessageIds: (f: number, a: unknown, b: unknown) => Promise<number[]> };
type Win = { hankomail: { store: { getState: () => { selected: number[]; items: { id: number }[] } }; backend: Api }; calls?: number[][] };
const review = (page: Page) => page.getByRole("region", { name: "Reading" });
const state = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState());

async function open(page: Page, extra = "") {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=bulk&theme=light${extra}`);
  await expect(review(page).getByText("4 conversations selected")).toBeVisible();
}

test("bulk: archive of four calls moveMessages once with four ids, and Undo restores four", async ({ page }) => {
  await open(page);
  const before = (await state(page)).items.length;
  const ticked = (await state(page)).selected;
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const real = w.hankomail.backend.moveMessages.bind(w.hankomail.backend);
    w.calls = [];
    w.hankomail.backend.moveMessages = (ids, t) => (w.calls!.push(ids), real(ids, t));
  });
  await review(page).getByRole("button", { name: "Archive 4 conversations" }).click();
  await page.getByRole("dialog").getByRole("button", { name: /^(Archive|Move|Mark) / }).click();
  await expect.poll(async () => (await state(page)).items.length).toBe(before - 4);
  const calls = await page.evaluate(() => (window as unknown as Win).calls);
  expect(calls).toHaveLength(1);
  expect([...calls![0]].sort()).toEqual([...ticked].sort());
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => (await state(page)).items.length).toBe(before);
});

test("bulk: Mark as unread applies to all four", async ({ page }) => {
  await open(page);
  await review(page).getByRole("button", { name: "Mark as unread" }).click();
  await expect(page.getByText("4 messages marked as unread")).toBeVisible();
});

test("bulk: Select all marks every id of the folder", async ({ page }) => {
  await open(page, "&many=200");
  await page.getByRole("checkbox", { name: "Select all" }).click();
  const link = review(page).getByRole("button", { name: /^Select all \d/ });
  await expect(link).toBeVisible();
  await link.click();
  const all = await page.evaluate(() => (window as unknown as Win).hankomail.backend.listMessageIds(-1, null, null));
  expect(all.length).toBeGreaterThan(50);
  await expect.poll(async () => [...(await state(page)).selected].sort()).toEqual([...all].sort());
});
