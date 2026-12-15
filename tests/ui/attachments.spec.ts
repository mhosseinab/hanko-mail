// An attached file opens when its card is clicked, and can be saved from the button beside its name.
// PDF, Word, Excel and web pages open inside HankoMail: pdfviewer.spec.ts and docviewer.spec.ts.
import { test, expect, type Locator, type Page } from "@playwright/test";

const FILE = "budget-2027.csv";
type Detail = { id: number; fromName: string; attachments: { name: string }[] };
type Backend = {
  getMessage: (id: number) => Promise<Detail>;
  openAttachment: (id: number, index: number, name: string) => Promise<void>;
  saveAttachment: (id: number, index: number, name: string) => Promise<boolean>;
};
type Win = { hankomail: { backend: Backend }; asked: [string, number, string][]; done: () => void };

const pane = (page: Page) => page.getByRole("region", { name: "Conversation" });
const card = (page: Page) => pane(page).getByRole("button", { name: new RegExp(`^FILE.*${FILE}`) });
const save = (page: Page) => pane(page).getByRole("button", { name: `Save ${FILE}`, exact: true });

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  // The sample mail has a sheet, which would open inside HankoMail.
  await page.evaluate((name) => {
    const { backend } = (window as unknown as Win).hankomail;
    const read = backend.getMessage;
    backend.getMessage = async (id) => {
      const m = await read(id);
      return { ...m, attachments: m.attachments.map((file) => (file.name === "budget-2027.xlsx" ? { ...file, name } : file)) };
    };
  }, FILE);
  const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
  await field.fill("Budget for 2027");
  await field.press("Enter");
  await page.getByRole("region", { name: "Search" }).getByRole("button", { name: /Budget for 2027/ }).first().click();
  await expect(card(page)).toBeVisible();
});

/** The engine as the desktop app has it: it writes down what it was asked, and ends when `done` is called. */
const engine = (page: Page, saved = true) =>
  page.evaluate((saved) => {
    const win = window as unknown as Win;
    const { backend } = win.hankomail;
    win.asked = [];
    const asked = (what: string) => async (_id: number, index: number, name: string) => {
      win.asked.push([what, index, name]);
      await new Promise<void>((done) => (win.done = done));
    };
    backend.openAttachment = asked("open");
    const ask = asked("save");
    backend.saveAttachment = (...file) => ask(...file).then(() => saved);
  }, saved);
const asked = (page: Page) => page.evaluate(() => (window as unknown as Win).asked);
const done = (page: Page) => page.evaluate(() => (window as unknown as Win).done());

test("attachments: a click opens the file, and the card says so until it is open", async ({ page }) => {
  await engine(page);
  await card(page).click();
  await expect(card(page)).toContainText("Opening…");
  await card(page).click(); // a second click while it opens asks for nothing more
  expect(await asked(page)).toEqual([["open", 0, FILE]]);
  await done(page);
  await expect(card(page)).toContainText("24 KB");
  await expect(page.getByText("works in the desktop app")).toHaveCount(0);
});

test("attachments: a file the engine does not open says why, and can be saved", async ({ page }) => {
  await engine(page);
  await page.evaluate(() => {
    (window as unknown as Win).hankomail.backend.openAttachment = () => Promise.reject("For your safety HankoMail does not open this kind of file from mail.");
  });
  await card(page).click();
  await expect(page.getByText("For your safety HankoMail does not open this kind of file from mail.")).toBeVisible();
  await save(page).click();
  await expect(card(page)).toContainText("Saving…");
  expect(await asked(page)).toEqual([["save", 0, FILE]]);
  await done(page);
  await expect(page.getByText(`${FILE} was saved.`)).toBeVisible();
});

test("attachments: a save that was cancelled says nothing", async ({ page }) => {
  await engine(page, false);
  await save(page).click();
  await expect(card(page)).toContainText("Saving…");
  await done(page);
  await expect(card(page)).toContainText("24 KB");
  await expect(page.getByText("was saved.")).toHaveCount(0);
});

test("attachments: a file of an earlier message is opened from that message", async ({ page }) => {
  await page.goto("/?screen=inbox&theme=light");
  await expect(pane(page)).toBeVisible();
  const theo = await page.evaluate(async () => {
    const win = window as unknown as Win;
    const { backend } = win.hankomail;
    const read = backend.getMessage;
    win.asked = [];
    backend.getMessage = async (id) => {
      const m = await read(id);
      return m.fromName === "Theo Grant" ? { ...m, attachments: [{ name: "a.png", mimeType: "image/png", size: 2048 }, { name: "notes.txt", mimeType: "text/plain", size: 4096 }] } : m;
    };
    backend.openAttachment = async (id, index, name) => void win.asked.push([(await read(id)).fromName, index, name]);
    return "Theo Grant";
  });
  await pane(page).getByRole("button", { name: /2 earlier messages/ }).click();
  await pane(page).getByRole("button", { name: /Theo Grant/ }).and(pane(page).locator("[aria-expanded]")).click();
  await pane(page).getByRole("button", { name: /^DOC.*notes\.txt/ }).click();
  await expect.poll(() => asked(page)).toEqual([[theo, 1, "notes.txt"]]);
});

test("attachments: the files are in one row, above the message", async ({ page }) => {
  await page.goto("/?screen=inbox&theme=light");
  await expect(pane(page)).toBeVisible();
  await page.evaluate(() => {
    const { backend } = (window as unknown as Win).hankomail;
    const read = backend.getMessage;
    backend.getMessage = async (id) => {
      const m = await read(id);
      return m.fromName === "Theo Grant" ? { ...m, attachments: [{ name: "a.png", mimeType: "image/png", size: 2048 }, { name: "notes.txt", mimeType: "text/plain", size: 4096 }] } : m;
    };
  });
  await page.getByRole("button", { name: /Theo Grant.*Release notes are approved/ }).first().click();
  const box = async (of: Locator) => (await of.boundingBox())!;
  const first = await box(pane(page).getByRole("button", { name: /^IMG.*a\.png/ }));
  const second = await box(pane(page).getByRole("button", { name: /^DOC.*notes\.txt/ }));
  const body = await box(pane(page).locator("iframe, p").first());
  expect(second.y).toBe(first.y);
  expect(second.x).toBeGreaterThan(first.x + first.width);
  expect(body.y).toBeGreaterThan(first.y + first.height);
});
