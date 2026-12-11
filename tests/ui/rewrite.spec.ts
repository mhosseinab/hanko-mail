// R3-3: AI writing — Use draft replaces the text in one step; one undo restores it; Discard and a
// failure leave the draft as it was.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { setSetting: (k: string, v: string) => Promise<void>; draft: { html: string } | null } } } };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const text = (page: Page) => pane(page).getByRole("textbox", { name: "Message text" });
const html = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().draft?.html);

async function write(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setSetting("ai_preview", "off"));
  await pane(page).getByRole("button", { name: "Reply", exact: true }).click();
  await text(page).click();
  await page.keyboard.type("Hi Lena, I will take a look at those three items on Friday morning and send my sign-off before 15:00.");
  await expect.poll(() => html(page)).toContain("those three items");
  return (await html(page))!;
}

async function rewrite(page: Page) {
  await pane(page).getByRole("textbox", { name: "Describe your change…" }).fill("Make this shorter");
  await page.keyboard.press("Enter");
  await expect(pane(page).getByRole("region", { name: "Suggested rewrite" })).toBeVisible();
}

test("rewrite: Use draft replaces the text, and one undo restores it", async ({ page }) => {
  const before = await write(page);
  await rewrite(page);
  await expect(pane(page).getByText("YOUR DRAFT")).toBeVisible();
  await pane(page).getByRole("button", { name: "Use draft" }).click();
  await expect(text(page)).toContainText("I’ll review the three open items on Friday morning");
  await expect(text(page)).not.toContainText("those three items");
  await expect(page.getByText("Rewrite applied. Your original is kept.")).toBeVisible();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(text(page)).toContainText("those three items");
  await expect.poll(() => html(page)).toBe(before);
});

test("rewrite: Discard changes nothing", async ({ page }) => {
  const before = await write(page);
  await rewrite(page);
  await pane(page).getByRole("button", { name: "Discard", exact: true }).click();
  await expect(pane(page).getByRole("region", { name: "Suggested rewrite" })).toHaveCount(0);
  expect(await html(page)).toBe(before);
});

test("rewrite: a failure keeps the draft, with Try again", async ({ page }) => {
  const before = await write(page);
  await page.evaluate(() => {
    const b = (window as unknown as Win).hankomail.backend;
    b.aiRun = () => Promise.reject("The AI service could not be reached.");
  });
  await pane(page).getByRole("textbox", { name: "Describe your change…" }).fill("Make this shorter");
  await page.keyboard.press("Enter");
  await expect(pane(page).getByText("AI unavailable")).toBeVisible();
  await expect(pane(page).getByRole("button", { name: "Try again" })).toBeVisible();
  expect(await html(page)).toBe(before);
});

test("rewrite: Stop while it runs leaves the draft", async ({ page }) => {
  const before = await write(page);
  await pane(page).getByRole("textbox", { name: "Describe your change…" }).fill("Polish");
  await page.keyboard.press("Enter");
  await pane(page).getByRole("button", { name: "Stop" }).click();
  await page.waitForTimeout(900);
  await expect(pane(page).getByRole("region", { name: "Suggested rewrite" })).toHaveCount(0);
  expect(await html(page)).toBe(before);
});

test("rewrite: the other changes open beside the chevron that opens them", async ({ page }) => {
  await write(page);
  const chevron = pane(page).getByRole("button", { name: "Other changes" });
  await chevron.click();
  const menu = page.getByRole("menu", { name: "Changes" });
  await expect(menu).toBeVisible();
  const c = (await chevron.boundingBox())!;
  const m = (await menu.boundingBox())!;
  expect(Math.abs(m.x + m.width - (c.x + c.width))).toBeLessThanOrEqual(16); // the bar's padding
});
