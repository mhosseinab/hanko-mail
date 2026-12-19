// Ask Hanko maximised on a laptop-sized window: it takes the reading pane's place, the list keeps its width.
import { test, expect, type Page } from "@playwright/test";
import { ask, show, type Win } from "./askpage";

const LAPTOP = { width: 1280, height: 750 };
const maximise = (page: Page) => page.evaluate(() => void (window as unknown as Win).hankomail.store.getState().toggleAskMax());
const width = async (page: Page, name: string) => (await page.getByRole("region", { name }).first().boundingBox())!.width;

test("ask max: on a laptop window it grows, and the list keeps its width", async ({ page }) => {
  await show(page, ["answer"], [], LAPTOP);
  const before = await width(page, "Ask Hanko");
  await maximise(page);
  await expect.poll(() => width(page, "Ask Hanko")).toBeGreaterThan(before + 300);
  expect(Math.round(await width(page, "Messages"))).toBe(300);
});

test("ask max: with the reading pane below, it takes the message's place too", async ({ page }) => {
  await show(page, ["answer"], [], LAPTOP);
  await page.evaluate(() => void (window as unknown as Win).hankomail.store.getState().setSetting("reading_pane", "below"));
  await maximise(page);
  await expect(page.getByRole("region", { name: "Reading" })).toHaveCount(0);
  await expect.poll(() => width(page, "Ask Hanko")).toBeGreaterThan(700);
});
