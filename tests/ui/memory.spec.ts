// R5-8: AI memory — Keep, Dismiss and undo.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: { contactsWithNotes: () => Promise<{ address: string; notes: string[] }[]>; aiPendingNotes: () => Promise<unknown[]> } } };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });
const notesOf = (page: Page, address: string) => page.evaluate(async (a) => (await (window as unknown as Win).hankomail.backend.contactsWithNotes()).find((c) => c.address === a)?.notes ?? [], address);
const pending = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.backend.aiPendingNotes());
const LENA = "lena.meyer@northstar.example";
const NOTE = "Prefers to schedule reviews in the morning.";

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-ai-memory&theme=light");
  await expect(settings(page).getByText(NOTE)).toBeVisible();
}

test("memory: Keep adds the note, and one undo takes it back", async ({ page }) => {
  await open(page);
  expect(await notesOf(page, LENA)).not.toContain(NOTE);
  await settings(page).getByRole("button", { name: "Keep" }).click();
  await expect.poll(() => notesOf(page, LENA)).toContain(NOTE);
  expect(await pending(page)).toEqual([]);
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await expect.poll(() => notesOf(page, LENA)).not.toContain(NOTE);
});

test("memory: Dismiss drops the suggestion and keeps nothing", async ({ page }) => {
  await open(page);
  await settings(page).getByRole("button", { name: "Dismiss" }).click();
  await expect(settings(page).getByText(NOTE)).toHaveCount(0);
  expect(await pending(page)).toEqual([]);
  expect(await notesOf(page, LENA)).not.toContain(NOTE);
});

test("memory: editing a person's notes saves, and undo restores them", async ({ page }) => {
  await open(page);
  await settings(page).getByRole("button", { name: "Edit the notes on Lena Meyer" }).click();
  await settings(page).getByRole("textbox", { name: "Notes on Lena Meyer" }).fill("Leads the launch.");
  await settings(page).getByRole("button", { name: "Save changes" }).click();
  await expect.poll(() => notesOf(page, LENA)).toEqual(["Leads the launch."]);
  await settings(page).getByRole("button", { name: "Undo the last change" }).click();
  await expect.poll(() => notesOf(page, LENA)).toEqual(["Works on Northstar product launches."]);
});
