// R4-2: review an AI request — what is edited is what is sent; Cancel sends nothing.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { runAi: (r: object) => Promise<unknown> } } }; runs: unknown[][]; result?: unknown };
const review = (page: Page) => page.getByRole("dialog", { name: "Review AI request" });

async function ask(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(page.getByRole("region", { name: "Reading" }).getByRole("heading", { name: "Launch checklist — final review" })).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.runs = [];
    const real = w.hankomail.backend.aiRun.bind(w.hankomail.backend);
    w.hankomail.backend.aiRun = (...a: unknown[]) => (w.runs.push(a), real(...a));
    void w.hankomail.store.getState().runAi({ kind: "summary", messageId: 1, warned: false }).then((r) => (w.result = r ?? "cancelled"));
  });
  await expect(review(page)).toBeVisible();
}

test("request: the edited text is what reaches aiRun", async ({ page }) => {
  await ask(page);
  await expect(review(page).getByText("Masked locally")).toBeVisible();
  await expect(review(page).locator("mark[title='Stands for: Lena Meyer']")).toHaveCount(1);
  const text = review(page).getByRole("textbox", { name: "The text to send" });
  await text.click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type("\n\nKeep it short.");
  const shown = await text.innerText();
  await review(page).getByRole("button", { name: "Generate summary" }).click();
  await expect(review(page)).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).runs.length)).toBe(1);
  const [, edited] = await page.evaluate(() => (window as unknown as Win).runs[0]);
  expect(edited).toBe(shown);
  expect(String(edited)).toContain("Keep it short.");
});

test("request: Cancel sends nothing", async ({ page }) => {
  await ask(page);
  await review(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(review(page)).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).result)).toBe("cancelled");
  expect(await page.evaluate(() => (window as unknown as Win).runs.length)).toBe(0);
});

test("request: escape cancels too", async ({ page }) => {
  await ask(page);
  await page.keyboard.press("Escape");
  await expect(review(page)).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as Win).runs.length)).toBe(0);
});
