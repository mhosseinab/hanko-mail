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

async function newsletter(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await set(page, "ai_preview", "off");
  await set(page, "ai_translate_to", "German");
  await set(page, "ai_never_send", "[]");
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Product notes for December" }).first().click();
}

test("translate: a message in HTML is translated with its formatting by default", async ({ page }) => {
  await newsletter(page);
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  const bar = pane(page).getByRole("region", { name: "Translated into German" });
  await expect(bar).toBeVisible();
  const frame = page.frameLocator("iframe[title=Message]");
  await expect(frame.getByRole("heading", { name: "Ein ruhigerer Arbeitsplatz, ein klarerer Posteingang" })).toBeVisible();
  await bar.getByRole("button", { name: "Show original" }).click();
  await expect(frame.getByRole("heading", { name: "A quieter workspace, a clearer inbox" })).toBeVisible();
});

test("translate: Settings can ask for plain text, and the translation then comes without formatting", async ({ page }) => {
  await newsletter(page);
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setDialog: (d: string, t: string) => void } } } }).hankomail.store.getState().setDialog("settings", "ai"));
  await page.getByRole("region", { name: "Settings" }).getByRole("switch", { name: "Translate as plain text" }).click();
  await expect.poll(() => setting(page, "ai_translate_plain")).toBe("on");
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setDialog: (d: null) => void } } } }).hankomail.store.getState().setDialog(null));
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into German" })).toBeVisible();
  await expect(pane(page).getByText("Ein ruhigerer Arbeitsplatz, ein klarerer Posteingang", { exact: false })).toBeVisible();
  await expect(pane(page).locator("iframe[title=Message]")).toHaveCount(0);
});

test("translate: a formatted translation has its trackers taken out, as the message has", async ({ page }) => {
  await newsletter(page);
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into German" })).toBeVisible();
  await page.evaluate(() => {
    type T = Record<string, { result: Record<string, unknown> }>;
    const store = (window as unknown as { hankomail: { store: { getState: () => { translations: T }; setState: (s: { translations: T }) => void } } }).hankomail.store;
    const all = store.getState().translations;
    const [id] = Object.keys(all);
    const html = '<p>Hallo Alex</p><img src="https://track.example/open/a1.gif" width="1" height="1">';
    store.setState({ translations: { ...all, [id]: { ...all[id], result: { ...all[id].result, html } } } });
  });
  await page.route(/^https:\/\/(track|images\.northstar)\.example\//, (r) => r.fulfill({ status: 204 }));
  await pane(page).getByRole("button", { name: "Show images" }).first().click();
  const frame = page.frameLocator("iframe[title=Message]");
  await expect(frame.getByText("Hallo Alex")).toBeVisible();
  await expect(frame.locator('img[src*="track.example"]')).toHaveCount(0);
});

test("translate: a translation into Arabic reads right to left, and the original as it was", async ({ page }) => {
  await lena(page);
  await set(page, "ai_translate_to", "Arabic");
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  const bar = pane(page).getByRole("region", { name: "Translated into Arabic" });
  await expect(bar).toBeVisible();
  await expect(pane(page).locator('[dir="rtl"]').getByText("مرحباً أليكس", { exact: false })).toBeVisible();
  await bar.getByRole("button", { name: "Show original" }).click();
  await expect(pane(page).getByText("Hi Alex", { exact: false })).toBeVisible();
  await expect(pane(page).locator('[dir="rtl"]')).toHaveCount(0);
});

test("translate: a formatted translation into Arabic reads right to left in the frame", async ({ page }) => {
  await newsletter(page);
  await set(page, "ai_translate_to", "Arabic");
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into Arabic" })).toBeVisible();
  const frame = page.frameLocator("iframe[title=Message]");
  await expect(frame.locator('[dir="rtl"]').getByRole("heading", { name: "مساحة عمل أهدأ، وصندوق بريد أوضح" })).toBeVisible();
});

test("translate: a translation into German keeps reading left to right", async ({ page }) => {
  await newsletter(page);
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into German" })).toBeVisible();
  const frame = page.frameLocator("iframe[title=Message]");
  await expect(frame.getByRole("heading", { name: "Ein ruhigerer Arbeitsplatz, ein klarerer Posteingang" })).toBeVisible();
  await expect(frame.locator('[dir="rtl"]')).toHaveCount(0);
});

test("translate: while it runs, the bar says only what it is translating into", async ({ page }) => {
  await lena(page);
  await page.evaluate(() => {
    const w = window as unknown as { hankomail: { backend: Record<string, unknown> } };
    w.hankomail.backend.aiRun = () => new Promise(() => {});
  });
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  const picker = page.getByRole("dialog", { name: "Translate this message" });
  await picker.getByRole("textbox").fill("germ");
  await picker.getByRole("menuitem", { name: /German/ }).click();
  await picker.getByRole("button", { name: "Translate", exact: true }).click();
  const bar = pane(page).getByRole("region", { name: "Translating into German…" });
  await expect(bar).toBeVisible();
  await expect(bar.getByText("may be sent to the AI", { exact: false })).toHaveCount(0);
});

test("translate: the bar has one colour while it runs and another once it is done", async ({ page }) => {
  await lena(page);
  await page.evaluate(() => {
    const w = window as unknown as { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>> }; release?: () => void };
    const real = w.hankomail.backend.aiRun;
    w.hankomail.backend.aiRun = (...a) => new Promise((done) => { w.release = () => done(real(...a)); });
  });
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  const picker = page.getByRole("dialog", { name: "Translate this message" });
  await picker.getByRole("textbox").fill("germ");
  await picker.getByRole("menuitem", { name: /German/ }).click();
  await picker.getByRole("button", { name: "Translate", exact: true }).click();
  const background = (name: string) => pane(page).getByRole("region", { name }).evaluate((e) => getComputedStyle(e).backgroundColor);
  const busy = await background("Translating into German…");
  await page.evaluate(() => (window as unknown as { release: () => void }).release());
  const done = await background("Translated into German");
  expect(done).not.toBe(busy);
});

test("translate: a translated message can be translated again, into another language", async ({ page }) => {
  await lena(page);
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  const picker = page.getByRole("dialog", { name: "Translate this message" });
  await picker.getByRole("menuitem", { name: /German/ }).click();
  await picker.getByRole("button", { name: "Translate", exact: true }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into German" })).toBeVisible();
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  await picker.getByRole("menuitem", { name: /French/ }).click();
  await picker.getByRole("button", { name: "Translate", exact: true }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into French" })).toBeVisible();
  await expect(pane(page).getByRole("region", { name: "Translated into German" })).toHaveCount(0);
});

test("translate: with a saved language, a translated message asks which language to translate it into next", async ({ page }) => {
  await lena(page);
  await set(page, "ai_translate_to", "German");
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into German" })).toBeVisible();
  await pane(page).getByRole("button", { name: "Translate this message" }).click();
  const picker = page.getByRole("dialog", { name: "Translate this message" });
  await picker.getByRole("menuitem", { name: /German/ }).click();
  await picker.getByRole("button", { name: "Translate", exact: true }).click();
  await expect(pane(page).getByRole("region", { name: "Translated into German" })).toBeVisible();
});
