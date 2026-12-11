// R4-1: summary, Ask Hanko and answers in search — citations open messages, Stop, AI unavailable.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { setSetting: (k: string, v: string) => Promise<void>; toggleAsk: () => void } } } };
const pane = (page: Page) => page.getByRole("region", { name: "Reading" });
const ask = (page: Page) => page.getByRole("region", { name: "Ask Hanko" });

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(pane(page).getByRole("heading", { name: "Launch checklist — final review" })).toBeVisible();
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setSetting("ai_preview", "off"));
}

test("ask: a citation opens its message", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Ask Hanko" }).first().click();
  await ask(page).getByRole("textbox", { name: "Ask about this conversation…" }).fill("What do I need to do?");
  await page.keyboard.press("Enter");
  await expect(ask(page).getByRole("heading", { name: "Your next steps" })).toBeVisible();
  await ask(page).getByRole("button", { name: "Source 2" }).click();
  await expect(pane(page).getByRole("heading", { name: "Release notes are approved" })).toBeVisible();
  // A source card opens its message too.
  await ask(page).getByRole("button", { name: /Launch checklist — final review/ }).click();
  await expect(pane(page).getByRole("heading", { name: "Launch checklist — final review" })).toBeVisible();
});

test("ask: the summary shows citations, and Stop cancels it", async ({ page }) => {
  await open(page);
  const summary = pane(page).getByRole("region", { name: /Catch up on this conversation|Summarizing|Conversation summary/ });
  await pane(page).getByRole("button", { name: "Summarize" }).click();
  await pane(page).getByRole("button", { name: "Stop" }).click();
  await expect(pane(page).getByRole("button", { name: "Summarize" })).toBeVisible();
  await page.waitForTimeout(900);
  await expect(pane(page).getByText("Conversation summary")).toHaveCount(0);
  await pane(page).getByRole("button", { name: "Summarize" }).click();
  await expect(pane(page).getByText("Conversation summary")).toBeVisible();
  await pane(page).getByRole("button", { name: "Source 2" }).click();
  await expect(pane(page).getByRole("heading", { name: /Launch checklist/ })).toBeVisible();
  void summary;
});

test("ask: a failure shows AI unavailable with Try again", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const b = (window as unknown as Win).hankomail.backend;
    const real = b.aiRun.bind(b);
    let fail = true;
    b.aiRun = (...a: unknown[]) => (fail ? ((fail = false), Promise.reject("The AI service could not be reached.")) : real(...a));
  });
  await pane(page).getByRole("button", { name: "Summarize" }).click();
  await expect(pane(page).getByText("AI unavailable")).toBeVisible();
  await pane(page).getByRole("button", { name: "Try again" }).click();
  await expect(pane(page).getByText("Conversation summary")).toBeVisible();
});

test("ask: a question in search shows results at once and the answer when ready", async ({ page }) => {
  await open(page);
  const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
  await field.fill("When does Lena need my sign-off?");
  await field.press("Enter");
  const results = page.getByRole("region", { name: "Search" });
  await expect(results.getByText("Finding an answer in your mail…")).toBeVisible();
  await expect(results.getByRole("region", { name: "Answer from your mail" })).toBeVisible();
  await results.getByRole("button", { name: "Source 1" }).click();
  await expect(results.getByRole("button", { name: "Back to results" })).toBeVisible();
});
