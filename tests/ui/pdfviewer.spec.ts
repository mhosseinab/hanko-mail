// A PDF opens inside HankoMail, as pictures of its pages. It can still be opened in another app, or saved.
import { test, expect, type Page } from "@playwright/test";

const FILE = "launch-checklist-v3.pdf";
type AttachmentPage = { pages: number; picture: string };
type Attached = { name: string; mimeType: string; size: number };
type Backend = {
  getMessage: (id: number) => Promise<{ fromName: string; attachments: Attached[] }>;
  attachmentPage: (id: number, index: number, page: number, width: number) => Promise<AttachmentPage>;
  closeAttachment: (id: number, index: number) => Promise<void>;
  openAttachment: (id: number, index: number, name: string) => Promise<void>;
  saveAttachment: (id: number, index: number, name: string) => Promise<boolean>;
};
type Win = { hankomail: { backend: Backend }; asked: string[]; answer: (() => void)[] };

const card = (page: Page) => page.getByRole("region", { name: "Reading" }).getByRole("button", { name: new RegExp(`^PDF.*${FILE}`) });
const viewer = (page: Page) => page.getByRole("dialog", { name: FILE });
const picture = (page: Page, n: number, of: number) => viewer(page).getByRole("img", { name: `Page ${n} of ${of}` });
const asked = (page: Page) => page.evaluate(() => (window as unknown as Win).asked);
const answer = (page: Page) => page.evaluate(() => (window as unknown as Win).answer.shift()!());

async function start(page: Page, width = 1440) {
  await page.setViewportSize({ width, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(card(page)).toBeVisible();
}

/** The engine writes down what it was asked. With `wait`, each page waits for `answer`. */
const engine = (page: Page, pages: number, wait = false, broken: Record<number, string> = {}) =>
  page.evaluate(
    ({ pages, wait, broken }) => {
      const win = window as unknown as Win;
      const { backend } = win.hankomail;
      const draw = backend.attachmentPage;
      win.asked = [];
      win.answer = [];
      backend.attachmentPage = async (id, index, page, width) => {
        win.asked.push(`page ${page}`);
        if (wait) await new Promise<void>((go) => win.answer.push(go));
        if (broken[page]) throw broken[page];
        return { pages, picture: page in broken ? "" : (await draw(id, index, page, width)).picture };
      };
      backend.closeAttachment = async (_id, index) => void win.asked.push(`close ${index}`);
      backend.openAttachment = async (_id, index, name) => void win.asked.push(`open ${index} ${name}`);
      backend.saveAttachment = async (_id, index, name) => (win.asked.push(`save ${index} ${name}`), true);
    },
    { pages, wait, broken },
  );

test("pdf: a click shows the first page, and no other app is asked", async ({ page }) => {
  await start(page);
  await engine(page, 1, true);
  await card(page).click();
  await expect(viewer(page)).toContainText("Opening the file…");
  await answer(page);
  await expect(picture(page, 1, 1)).toBeVisible();
  await expect(viewer(page)).toContainText("1 page");
  await expect(viewer(page)).not.toContainText("Opening the file…");
  expect(await asked(page)).toEqual(["page 1"]);
});

test("pdf: pages are drawn one after another, only as far as the reader scrolls", async ({ page }) => {
  await start(page);
  await engine(page, 40);
  await card(page).click();
  await expect(picture(page, 2, 40)).toBeVisible();
  await page.waitForTimeout(300);
  const before = (await asked(page)).length;
  expect(before).toBeLessThan(6);
  await viewer(page).getByRole("region", { name: "Pages" }).evaluate((e) => e.scrollTo(0, e.scrollHeight));
  await expect.poll(async () => (await asked(page)).length).toBeGreaterThan(before);
  const all = await asked(page);
  expect(all).toEqual(all.map((_, i) => `page ${i + 1}`));
});

test("pdf: it can be opened in another app and saved from the viewer, which says so", async ({ page }) => {
  await start(page);
  await engine(page, 1);
  await card(page).click();
  await expect(picture(page, 1, 1)).toBeVisible();
  await viewer(page).getByRole("button", { name: "Open in Default App" }).click();
  await viewer(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(viewer(page).getByText(`${FILE} was saved.`)).toBeVisible();
  expect(await asked(page)).toEqual(["page 1", `open 0 ${FILE}`, `save 0 ${FILE}`]);
});

test("pdf: a file that cannot be shown says why, and both other ways stay", async ({ page }) => {
  await start(page);
  await engine(page, 1, false, { 1: "This PDF needs a password. Open it in the default app to enter it." });
  await card(page).click();
  await expect(viewer(page)).toContainText("This PDF needs a password. Open it in the default app to enter it.");
  await expect(viewer(page).getByRole("button", { name: "Open in Default App" })).toBeEnabled();
  await expect(viewer(page).getByRole("button", { name: "Save", exact: true })).toBeEnabled();
});

test("pdf: a page that cannot be drawn says so, and the next ones follow", async ({ page }) => {
  await start(page);
  await engine(page, 3, false, { 2: "" });
  await card(page).click();
  await expect(viewer(page)).toContainText("Page 2 cannot be shown.");
  await viewer(page).getByRole("region", { name: "Pages" }).evaluate((e) => e.scrollTo(0, e.scrollHeight));
  await expect(picture(page, 3, 3)).toBeVisible();
});

test("pdf: closing forgets the file, after the page that was still on its way", async ({ page }) => {
  await start(page);
  await engine(page, 3, true);
  await card(page).click();
  await expect.poll(() => asked(page)).toEqual(["page 1"]);
  await viewer(page).getByRole("button", { name: "Close" }).click();
  await expect(viewer(page)).toHaveCount(0);
  expect(await asked(page)).toEqual(["page 1"]);
  await answer(page);
  await expect.poll(() => asked(page)).toEqual(["page 1", "close 0"]);
  await expect(card(page)).toBeFocused();
});

test("pdf: keys in the viewer do nothing to the message behind it", async ({ page }) => {
  await start(page);
  await engine(page, 1);
  await card(page).click();
  await expect(picture(page, 1, 1)).toBeVisible();
  await viewer(page).getByRole("region", { name: "Pages" }).focus();
  for (const key of ["e", "Delete", "j"]) await page.keyboard.press(key);
  await page.keyboard.press("Escape");
  await expect(viewer(page)).toHaveCount(0);
  await expect(card(page)).toBeVisible();
  await expect(page.getByText(/archived|deleted/i)).toHaveCount(0);
});

test("pdf: in a narrow window the viewer takes the whole window", async ({ page }) => {
  await start(page, 390);
  await engine(page, 1);
  await card(page).click();
  await expect(picture(page, 1, 1)).toBeVisible();
  expect((await viewer(page).boundingBox())?.width).toBe(390);
  for (const name of ["Open in Default App", "Save"]) await expect(viewer(page).getByRole("button", { name, exact: true })).toBeInViewport({ ratio: 1 });
  await viewer(page).getByRole("button", { name: "Back" }).click();
  await expect(viewer(page)).toHaveCount(0);
});

test("pdf: a file closed while it loads does not show up in the next one", async ({ page }) => {
  await start(page);
  await engine(page, 2, true);
  await page.evaluate(() => {
    const { backend } = (window as unknown as Win).hankomail;
    const read = backend.getMessage;
    backend.getMessage = async (id) => {
      const m = await read(id);
      return m.fromName === "Theo Grant" ? { ...m, attachments: ["first.pdf", "second.pdf"].map((name) => ({ name, mimeType: "application/pdf", size: 4096 })) } : m;
    };
    const win = window as unknown as Win;
    const draw = backend.attachmentPage;
    backend.attachmentPage = (id, index, page, width) => (win.asked.push(`file ${index}`), draw(id, index, page, width));
  });
  const pane = page.getByRole("region", { name: "Conversation" });
  await pane.getByRole("button", { name: /2 earlier messages/ }).click();
  await pane.getByRole("button", { name: /Theo Grant/ }).and(pane.locator("[aria-expanded]")).click();

  await pane.getByRole("button", { name: /^PDF.*first\.pdf/ }).click();
  await page.getByRole("dialog", { name: "first.pdf" }).getByRole("button", { name: "Close" }).click();
  await pane.getByRole("button", { name: /^PDF.*second\.pdf/ }).click();
  const second = page.getByRole("dialog", { name: "second.pdf" });
  await expect.poll(() => asked(page)).toEqual(["file 0", "page 1", "file 1", "page 1"]);

  await answer(page); // the first file, too late
  await expect.poll(async () => (await asked(page)).at(-1)).toBe("close 0");
  await expect(second).toContainText("Opening the file…");
  await expect(second.getByRole("img")).toHaveCount(0);

  await answer(page);
  await expect(second.getByRole("img", { name: "Page 1 of 2" })).toBeVisible();
  expect((await asked(page)).filter((what) => what.startsWith("close"))).toEqual(["close 0"]);
});
