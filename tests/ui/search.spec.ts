// R2-6: search — enter opens the results, filters narrow them, empty state, server search pending.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: { searchServer: (q: string, a: number | null) => Promise<number> } } };
const results = (page: Page) => page.getByRole("region", { name: "Search" });
const rows = (page: Page) => results(page).getByRole("listitem");

async function search(page: Page, q: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=shell&theme=light");
  const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
  await field.fill(q);
  await field.press("Enter");
  return field;
}

test("search: enter opens the results and escape returns", async ({ page }) => {
  const field = await search(page, "launch");
  await expect(results(page).getByRole("heading", { name: "Search results" })).toBeVisible();
  await expect(rows(page).first()).toBeVisible();
  await field.press("Escape");
  await expect(results(page)).toHaveCount(0);
  await expect(page.getByRole("region", { name: "Messages" })).toBeVisible();
});

async function choose(page: Page, button: string, item: string) {
  await page.getByRole("toolbar", { name: "Search filters" }).getByRole("button", { name: button }).click();
  await page.getByRole("menuitem", { name: item }).click();
}

test("search: each filter narrows the results", async ({ page }) => {
  await search(page, "launch");
  await expect(rows(page).first()).toBeVisible();
  const all = await rows(page).count();
  await choose(page, "Has attachment", "Has attachment");
  await expect.poll(() => rows(page).count()).toBeLessThan(all);
  await choose(page, "Has attachment", "With or without files");
  await expect.poll(() => rows(page).count()).toBe(all);
  await choose(page, "From anyone", "Theo Grant");
  await expect.poll(() => rows(page).count()).toBeLessThan(all);
  await expect(rows(page).filter({ hasNotText: "Theo Grant" })).toHaveCount(0);
  await choose(page, "Theo Grant", "From anyone");
  await choose(page, "All accounts", "Personal");
  await expect.poll(() => rows(page).count()).toBeLessThan(all);
  await choose(page, "Personal", "All accounts");
  await choose(page, "Any time", "Older than 2 years");
  await expect(results(page).getByText("No results", { exact: true }).first()).toBeVisible();
});

test("search: nothing found shows the state", async ({ page }) => {
  await search(page, "zzqxnothing");
  await expect(results(page).getByRole("heading", { name: /^No mail matches “/ })).toBeVisible();
  await expect(results(page).getByRole("button", { name: "Search server" })).toBeVisible();
});

test("search: results stay while the server search is pending", async ({ page }) => {
  await search(page, "launch");
  await expect(rows(page).first()).toBeVisible();
  await page.evaluate(() => ((window as unknown as Win).hankomail.backend.searchServer = () => new Promise<number>(() => {})));
  await results(page).getByRole("button", { name: "Search server" }).click();
  await expect(results(page).getByRole("button", { name: "Searching the server…" })).toBeVisible();
  await expect(rows(page).first()).toBeVisible();
});

test("search: a result opens with a way back", async ({ page }) => {
  await search(page, "launch");
  await rows(page).first().getByRole("button").first().click();
  await results(page).getByRole("button", { name: "Back to results" }).click();
  await expect(rows(page).first()).toBeVisible();
});
