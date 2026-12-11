// The composer's tools, as in Gmail: the formatting bar, Help me write on the wand, the link and
// emoji pop-overs, photo, signature, more options, and text direction that follows the writing.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { draft: { html: string; signatureId?: number | null } | null } } }; printed?: number };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const text = (page: Page) => pane(page).getByRole("textbox", { name: "Message text" });
const draft = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().draft);

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("button", { name: "New message" }).click();
  await expect(pane(page).getByRole("heading", { name: "New message" })).toBeVisible();
}

async function typeSelected(page: Page, words: string) {
  await text(page).click();
  await page.keyboard.type(words);
  await page.keyboard.press("Shift+Home");
}

test("compose tools: Aa shows the formatting bar, and its buttons format the text", async ({ page }) => {
  await open(page);
  await pane(page).getByRole("button", { name: "Formatting options" }).click();
  const bar = pane(page).getByRole("toolbar", { name: "Formatting" });
  await expect(bar).toBeVisible();
  await expect(pane(page).getByRole("textbox", { name: "Describe your change…" })).toHaveCount(0);
  await typeSelected(page, "Plan");
  await bar.getByRole("button", { name: "Bold" }).click();
  await bar.getByRole("button", { name: "Underline" }).click();
  await expect(bar.getByRole("button", { name: "Bold" })).toHaveAttribute("aria-pressed", "true");
  await bar.getByRole("button", { name: "Numbered list" }).click();
  await bar.getByRole("button", { name: "Font" }).click();
  await page.getByRole("menuitem", { name: "Serif", exact: true }).click();
  await bar.getByRole("button", { name: "Size" }).click();
  await page.getByRole("menuitem", { name: "Large" }).click();
  await bar.getByRole("button", { name: "Text colour" }).click();
  await page.getByRole("menuitem", { name: "Red" }).click();
  await bar.getByRole("button", { name: "Align" }).click();
  await page.getByRole("menuitem", { name: "Centre" }).click();
  await expect.poll(async () => (await draft(page))!.html).toMatch(/<ol[^>]*>.*text-align: ?center.*<strong>.*<u>/);
  const html = (await draft(page))!.html;
  expect(html).toContain("font-family");
  expect(html).toContain("font-size");
  expect(html).toContain("color");
  await bar.getByRole("button", { name: "Remove formatting" }).click();
  await expect.poll(async () => (await draft(page))!.html).not.toContain("<strong>");
  await pane(page).getByRole("button", { name: "Formatting options" }).click();
  await expect(bar).toHaveCount(0);
});

test("compose tools: the wand shows or hides Help me write, with undo and redo; / opens it from empty text", async ({ page }) => {
  await open(page);
  const wand = pane(page).getByRole("button", { name: "Help me write" });
  const prompt = pane(page).getByRole("textbox", { name: "Describe your change…" });
  await expect(wand).toHaveAttribute("aria-pressed", "true");
  await expect(pane(page).getByRole("button", { name: "Back a step" })).toBeVisible();
  await expect(pane(page).getByRole("button", { name: "Forward a step" })).toBeDisabled();
  await wand.click();
  await expect(prompt).toHaveCount(0);
  await expect(pane(page).getByText("Press / for Help me write")).toBeVisible();
  await text(page).click();
  await page.keyboard.press("/");
  await expect(prompt).toBeFocused();
  await expect(await draft(page)).toMatchObject({ html: "" });
});

test("compose tools: the link pop-over links the selected text", async ({ page }) => {
  await open(page);
  await typeSelected(page, "the plan");
  await pane(page).getByRole("button", { name: "Insert link" }).click();
  const pop = page.getByRole("dialog", { name: "Link" });
  await expect(pop.getByRole("textbox", { name: "Text" })).toHaveValue("the plan");
  await expect(pop.getByRole("button", { name: "Apply" })).toBeDisabled();
  await pop.getByRole("textbox", { name: "Link" }).fill("northstar.example/plan");
  await pop.getByRole("button", { name: "Apply" }).click();
  await expect(pop).toHaveCount(0);
  await expect.poll(async () => (await draft(page))!.html).toContain('href="https://northstar.example/plan"');
});

test("compose tools: the emoji picker searches and inserts", async ({ page }) => {
  await open(page);
  await text(page).click();
  await pane(page).getByRole("button", { name: "Insert emoji" }).click();
  const picker = page.getByRole("dialog", { name: "Emoji" });
  await picker.getByRole("searchbox", { name: "Search emoji" }).fill("heart eyes");
  await picker.getByRole("button", { name: "smiling face with heart-eyes" }).click();
  await expect.poll(async () => (await draft(page))!.html).toContain("😍");
});

test("compose tools: the signature button chooses the signature", async ({ page }) => {
  await open(page);
  await pane(page).getByRole("button", { name: "Insert signature" }).click();
  await page.getByRole("menuitem", { name: "No signature" }).click();
  await expect.poll(async () => (await draft(page))!.signatureId).toBeNull();
  await pane(page).getByRole("button", { name: "Insert signature" }).click();
  await page.getByRole("menuitem", { name: "Work" }).click();
  await expect.poll(async () => (await draft(page))!.signatureId).toBe(1);
});

test("compose tools: a photo is put in the text", async ({ page }) => {
  await open(page);
  await text(page).click();
  const chooser = page.waitForEvent("filechooser");
  await pane(page).getByRole("button", { name: "Insert photo" }).click();
  const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");
  await (await chooser).setFiles({ name: "dot.png", mimeType: "image/png", buffer: png });
  await expect.poll(async () => (await draft(page))!.html).toMatch(/<img[^>]* src="data:image\/png/);
});

test("compose tools: more options — plain text, spelling, print", async ({ page }) => {
  await open(page);
  await page.evaluate(() => ((window as unknown as Win).printed = 0, (window.print = () => void ((window as unknown as Win).printed! += 1))));
  await typeSelected(page, "Plan");
  await page.keyboard.press("Control+b");
  const more = pane(page).getByRole("button", { name: "More options" });
  await more.click();
  await page.getByRole("menuitem", { name: "Check spelling" }).click();
  await expect(text(page)).toHaveAttribute("spellcheck", "false");
  await more.click();
  await page.getByRole("menuitem", { name: "Plain text mode" }).click();
  await expect.poll(async () => (await draft(page))!.html).not.toContain("<strong>");
  await expect(pane(page).getByRole("button", { name: "Formatting options" })).toHaveCount(0);
  await more.click();
  await page.getByRole("menuitem", { name: "Print" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).printed)).toBe(1);
});

test("compose tools: each paragraph runs right-to-left or left-to-right by its own text", async ({ page }) => {
  await open(page);
  await text(page).click();
  await page.keyboard.type("مرحبا لينا");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Hello Lena");
  const paras = text(page).locator("p");
  await expect(paras.nth(0)).toHaveAttribute("dir", "auto");
  expect(await paras.nth(0).evaluate((p) => getComputedStyle(p).direction)).toBe("rtl");
  expect(await paras.nth(1).evaluate((p) => getComputedStyle(p).direction)).toBe("ltr");
  await expect.poll(async () => (await draft(page))!.html).toContain('dir="auto"');
});
