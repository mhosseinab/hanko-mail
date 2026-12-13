// Reading every match without asking, when requests are not reviewed, and the switch for it.
import { test, expect, type Page } from "@playwright/test";
import { ask, open, type Win } from "./askpage";
import { calls, open as openSettings, settings } from "./meaningpage";

const bills = async (page: Page, set: Record<string, string>) => {
  await open(page);
  await page.evaluate(async (set) => {
    for (const [key, value] of Object.entries(set)) await (window as unknown as Win).hankomail.store.getState().setSetting(key, value);
  }, set);
  await ask(page).getByText("All allowed mail").click();
  const field = ask(page).getByRole("textbox", { name: "Ask about your mail…" });
  await field.fill("Which invoices are due?");
  await field.press("Enter");
};

test("a sum is made from every match, without a question", async ({ page }) => {
  await bills(page, { ai_read_more: "on" });
  await expect(ask(page).getByRole("progressbar")).toBeVisible();
  await expect(ask(page).getByText("The first answer stays here until the new one is ready.")).toHaveCount(0);
  await expect(ask(page).getByText("Read all 15 messages that can be read", { exact: true })).toBeVisible();
  await expect(ask(page).getByText("Total", { exact: true }).first()).toBeVisible();
  await expect(ask(page).getByText("Partial total")).toHaveCount(0);
});

test("with requests reviewed it asks first, and Cancel leaves a way back", async ({ page }) => {
  await bills(page, { ai_read_more: "on", ai_preview: "on" });
  const yes = ask(page).getByRole("region", { name: "Read 15 messages?" });
  await yes.getByRole("button", { name: "Cancel" }).click();
  await expect(yes).toHaveCount(0);
  await ask(page).getByRole("button", { name: "Read every match" }).click();
  await yes.getByRole("button", { name: "Read", exact: true }).click();
  await expect(ask(page).getByText("Read all 15 messages that can be read", { exact: true })).toBeVisible();
});

test("the switch waits for the preview to be off, and is stored", async ({ page }) => {
  await openSettings(page, "off", { tab: "settings-ai-privacy" });
  const more = settings(page).getByRole("switch", { name: "Read more mail without asking" });
  await expect(more).toBeDisabled();
  await expect(more).not.toBeChecked();
  await settings(page).getByRole("switch", { name: "Preview before sharing" }).click();
  await expect(more).toBeEnabled();
  await more.click();
  await more.click();
  expect(await calls(page)).toEqual([["setSetting", ["ai_preview", "off"]], ["setSetting", ["ai_read_more", "on"]], ["setSetting", ["ai_read_more", "off"]]]);
});
