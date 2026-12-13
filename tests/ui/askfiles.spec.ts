// Attached files: the AI reads them only after the user agreed, and the server that searches by meaning gets them only after its name was shown.
import { test, expect, type Page } from "@playwright/test";
import { called, calls, dialog, filesSetting, filesSwitch, open, patch, section, settings, state, unchanged } from "./meaningpage";
import { ask, open as openAsk, show, type Win } from "./askpage";

const agreed = async (page: Page) => (await state(page, "meaning"))?.filesAgreed;
const plain = "Let the AI read attached files?";

test("files: switching on asks, and Not now leaves everything as it was", async ({ page }) => {
  await open(page, "off", { tab: "settings-ai-privacy" });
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
  await open(page, "ready", { tab: "settings-ai-privacy" });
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

test("files: while a server searches by meaning it is named, and one answer covers both", async ({ page }) => {
  await open(page, "server", { tab: "settings-ai-privacy" });
  await filesSwitch(page).click();
  const d = dialog(page, plain);
  await expect(d).toContainText("You search by meaning with vectors.example: the text of all your files that can be read is sent there too, and it may charge for that.");
  await d.getByRole("button", { name: "Not now" }).click();
  await unchanged(page);
  expect([await filesSetting(page), await agreed(page)]).toEqual(["off", false]);
  expect([await state(page, "readFilesAsked"), await state(page, "meaningFilesAsked")]).toEqual([false, null]);
  await filesSwitch(page).click();
  await d.getByRole("button", { name: "Turn on" }).click();
  await expect.poll(() => called(page).then((c) => c.sort())).toEqual(["meaningFilesAgreed", "setSetting"]);
  expect([await filesSetting(page), await agreed(page)]).toEqual(["on", true]);
});

test("files: the server is named also when the switch is used before its name has come", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light&meaning=server");
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store.getState().detail);
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const backend = w.hankomail.backend as Record<string, (...a: unknown[]) => Promise<unknown>>;
    const real = backend.meaningStatus;
    backend.meaningStatus = async () => (await new Promise((done) => setTimeout(done, 800)), real());
    w.hankomail.store.getState().setAiTab("privacy");
    w.hankomail.store.getState().setDialog("settings", "ai");
  });
  await filesSwitch(page).click();
  await expect(dialog(page, plain)).toContainText("vectors.example");
});

test("files: a server on this computer is named without a word of a charge", async ({ page }) => {
  await open(page, "server", { tab: "settings-ai-privacy" });
  await page.evaluate(() => {
    const w = window as unknown as Win;
    const backend = w.hankomail.backend as Record<string, () => Promise<object>>;
    const real = backend.meaningStatus;
    backend.meaningStatus = async () => ({ ...(await real()), server: "localhost" });
  });
  await filesSwitch(page).click();
  await expect(dialog(page, plain)).toContainText("localhost");
  await expect(dialog(page, plain)).not.toContainText(/token|charge/i);
});

test("files: already on for the AI, the section offers them for the server, and asks", async ({ page }) => {
  await open(page, "server", { files: "on" });
  await expect(section(page)).toContainText("Attached files are not sent to vectors.example");
  await section(page).getByRole("button", { name: "Include attached files" }).click();
  const d = dialog(page, "Send the text of attached files to vectors.example?");
  await expect(d).toContainText("this server was agreed to for the text of your mail only");
  await d.getByRole("button", { name: "Not now" }).click();
  await unchanged(page);
  await section(page).getByRole("button", { name: "Include attached files" }).click();
  await d.getByRole("button", { name: "Turn on" }).click();
  await expect.poll(() => called(page)).toEqual(["meaningFilesAgreed"]);
  await expect(section(page).getByRole("button", { name: "Include attached files" })).toHaveCount(0);
});

test("files: nothing is offered for a model on this computer, or once agreed", async ({ page }) => {
  await open(page, "ready", { files: "on" });
  await expect(section(page).getByRole("button", { name: "Build again" })).toBeVisible();
  await expect(section(page).getByRole("button", { name: "Include attached files" })).toHaveCount(0);
  await open(page, "server", { files: "on" });
  await patch(page, { filesAgreed: true });
  await expect(section(page).getByRole("button", { name: "Include attached files" })).toHaveCount(0);
});

test("files: Storage and sync says how far the reading is, only while there is something to read", async ({ page }) => {
  await open(page, "off", { tab: "settings-storage", files: "reading" });
  await expect(settings(page).getByRole("progressbar", { name: "Reading attached files" })).toBeVisible();
  await expect(settings(page).getByText("140 of 620 messages. When it is finished, mail is found by the text of its files too.")).toBeVisible();
  await expect(settings(page).getByText("Reading", { exact: true })).toBeVisible();
  await open(page, "off", { tab: "settings-storage", files: "paused" });
  await expect(settings(page).getByText("410 of 620 messages. The limit for today is reached. Reading goes on tomorrow.")).toBeVisible();
  await expect(settings(page).getByText("Paused", { exact: true })).toBeVisible();
  await open(page, "off", { tab: "settings-storage", files: "idle" });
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

const turnWith = (page: Page, patch: { found?: object; result?: object; plan?: object }) =>
  page.evaluate((p) => {
    const { store } = (window as unknown as Win).hankomail;
    const chat = store.getState().chat as unknown as { found: object; result: object; plan: object }[];
    store.setState({ chat: chat.map((t) => ({ ...t, found: { ...t.found, ...p.found }, result: p.result ? { ...t.result, ...p.result } : t.result, plan: { ...t.plan, ...p.plan } })) });
  }, patch);

test("ask: how many were found by meaning, why meaning was not used, and files not read are said", async ({ page }) => {
  await show(page, ["answer"]);
  await turnWith(page, { found: { total: 12, heldBack: 1, byMeaning: 5 } });
  await expect(ask(page).getByText("12 found, 5 of them by meaning · 1 held back")).toBeVisible();
  await turnWith(page, { found: { byMeaning: 0, meaningFailed: "vectors.example refused the key", filesUnread: 2 } });
  await expect(ask(page).getByText("12 messages match · 1 held back")).toBeVisible();
  await expect(ask(page).getByText("Search by meaning was not available, so only words were searched: vectors.example refused the key.")).toBeVisible();
  await expect(ask(page).getByText("2 messages have attached files that are not read yet or cannot be read.")).toBeVisible();
  await turnWith(page, { found: { filesUnread: 1 } });
  await expect(ask(page).getByText("1 message has attached files that are not read yet or cannot be read.")).toBeVisible();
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
