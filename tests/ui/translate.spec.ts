// Translating a message: pick a language once or for good, read the translation, go back to the original.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { setSetting: (k: string, v: string) => Promise<void>; settings: Record<string, string> } } } };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const set = (page: Page, key: string, value: string) => page.evaluate(([k, v]) => (window as unknown as Win).hankomail.store.getState().setSetting(k, v), [key, value]);
const setting = (page: Page, key: string) => page.evaluate((k) => (window as unknown as Win).hankomail.store.getState().settings[k] ?? "", key);

async function lena(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await set(page, "ai_preview", "off");
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Launch checklist" }).first().click();
}

test("translate: pick a language for one message, read it, and show the original", async ({ page }) => {
  await lena(page);
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  const picker = page.getByRole("dialog", { name: "Translate this message" });
  await picker.getByRole("textbox").fill("germ");
  await picker.getByRole("menuitem", { name: /German/ }).click();
  await expect(picker.getByText("Always translate into German without asking")).toBeVisible();
  await picker.getByRole("button", { name: "Translate", exact: true }).click();
  const bar = pane(page).getByRole("region", { name: "Translated into German" });
  await expect(bar).toBeVisible();
  await expect(pane(page).getByText("Die aktualisierte Checkliste ist fertig.", { exact: false })).toBeVisible();
  expect(await setting(page, "ai_translate_to")).toBe("");
  await bar.getByRole("button", { name: "Show original" }).click();
  await expect(pane(page).getByText("Die aktualisierte Checkliste", { exact: false })).toHaveCount(0);
  await bar.getByRole("button", { name: "Show translation" }).click();
  await expect(pane(page).getByText("Die aktualisierte Checkliste ist fertig.", { exact: false })).toBeVisible();
});

test("translate: ticking the box saves the language, and the next message is translated without asking", async ({ page }) => {
  await lena(page);
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  const picker = page.getByRole("dialog", { name: "Translate this message" });
  await picker.getByRole("menuitem", { name: /French/ }).click();
  await picker.getByRole("checkbox").click();
  await picker.getByRole("button", { name: "Translate", exact: true }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into French" })).toBeVisible();
  expect(await setting(page, "ai_translate_to")).toBe("French");
  await page.getByRole("list", { name: "Message list" }).getByRole("listitem").filter({ hasText: "Release notes are approved" }).click();
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  await expect(page.getByRole("dialog", { name: "Translate this message" })).toHaveCount(0);
  await expect(pane(page).getByRole("region", { name: "Translated into French" })).toBeVisible();
});

test("translate: Settings, AI & privacy chooses the language or asks each time", async ({ page }) => {
  await lena(page);
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setDialog: (d: string, t: string) => void } } } }).hankomail.store.getState().setDialog("settings", "ai"));
  const into = page.getByRole("region", { name: "Settings" }).getByRole("button", { name: "Translate into" });
  await expect(into).toHaveText(/Ask each time/);
  await into.click();
  await page.getByRole("menuitem", { name: "Spanish", exact: true }).click();
  await expect.poll(() => setting(page, "ai_translate_to")).toBe("Spanish");
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setDialog: (d: null) => void } } } }).hankomail.store.getState().setDialog(null));
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into Spanish" })).toBeVisible();
});
