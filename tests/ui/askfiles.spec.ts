// Attached files: the AI reads them only after the user agreed.
import { test, expect } from "@playwright/test";
import { calls, dialog, filesSwitch, open, settings, unchanged } from "./settingspage";
import { ask, show, type Win } from "./askpage";

const plain = "Let the AI read attached files?";

test("files: switching on asks, and Not now leaves everything as it was", async ({ page }) => {
  await open(page, { tab: "settings-ai-privacy" });
  await expect(settings(page).getByText("Attached files are found here on this computer. Their text is never sent.")).toBeVisible();
  await filesSwitch(page).click();
  const d = dialog(page, plain);
  await expect(d).toContainText(/Only the parts of a file that fit your question go to \S+\./);
  await expect(d).toContainText("Files of mail you hold back are never sent.");
  await unchanged(page);
  await d.getByRole("button", { name: "Not now" }).click();
  await expect(filesSwitch(page)).not.toBeChecked();
  await unchanged(page);
  await filesSwitch(page).click();
  await page.keyboard.press("Escape");
  await expect(d).toHaveCount(0);
  await unchanged(page);
});

test("files: Turn on stores it, the list of what is left out follows, and off needs no question", async ({ page }) => {
  await open(page, { tab: "settings-ai-privacy" });
  await expect(settings(page).getByText("Attachments", { exact: true })).toBeVisible();
  await filesSwitch(page).click();
  await dialog(page, plain).getByRole("button", { name: "Turn on" }).click();
  await expect(filesSwitch(page)).toBeChecked();
  await expect(settings(page).getByText("Attachments", { exact: true })).toHaveCount(0);
  await expect(settings(page).getByText(/Only the parts of a file that fit your question are sent to/)).toBeVisible();
  await filesSwitch(page).click();
  await expect(filesSwitch(page)).not.toBeChecked();
  expect(await calls(page)).toEqual([["setSetting", ["ai_files", "on"]], ["setSetting", ["ai_files", "off"]]]);
});

test("files: Storage and sync says how far the reading is, only while there is something to read", async ({ page }) => {
  await open(page, { tab: "settings-storage", files: "reading" });
  await expect(settings(page).getByRole("progressbar", { name: "Reading attached files" })).toBeVisible();
  await expect(settings(page).getByText("140 of 620 messages. When it is finished, mail is found by the text of its files too.")).toBeVisible();
  await expect(settings(page).getByText("Reading", { exact: true })).toBeVisible();
  await open(page, { tab: "settings-storage", files: "paused" });
  await expect(settings(page).getByText("410 of 620 messages. The limit for today is reached. Reading goes on tomorrow.")).toBeVisible();
  await expect(settings(page).getByText("Paused", { exact: true })).toBeVisible();
  await open(page, { tab: "settings-storage", files: "idle" });
  await expect(settings(page).getByText("Mail database")).toBeVisible();
  await expect(settings(page).getByText("Reading attached files")).toHaveCount(0);
});

test("files: the foot of the navigation says that files are read", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light&files=reading");
  await expect(page.getByRole("status").getByText("Reading attached files")).toBeVisible();
});

test("files: a search result found in a file says in which, and on what page", async ({ page }) => {
  await page.goto("/?screen=shell&theme=light");
  const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
  await field.fill("notice period lease");
  await field.press("Enter");
  const results = page.getByRole("region", { name: "Search" }).getByRole("list", { name: "Results" });
  await expect(results.getByText(/^in office-lease\.pdf, page \d$/).first()).toBeVisible();
});

test("ask: a source that is a file names it and its page", async ({ page }) => {
  await show(page, ["answer"]);
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    const chat = store.getState().chat as unknown as { result: { sources: object[] } }[];
    store.setState({ chat: chat.map((t) => ({ ...t, result: { ...t.result, sources: t.result.sources.map((s, i) => (i ? { ...s, file: "budget.xlsx", page: null } : { ...s, file: "contract.pdf", page: 3 })) } })) });
  });
  const sources = ask(page).getByRole("list", { name: "Sources" });
  await expect(sources.getByText("in contract.pdf, page 3", { exact: true })).toBeVisible();
  await expect(sources.getByText("in budget.xlsx", { exact: true })).toBeVisible();
});
