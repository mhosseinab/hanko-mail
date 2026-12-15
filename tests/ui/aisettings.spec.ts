// R5-6: Settings · AI features and connection — each control calls its method; AI off shows "AI off" everywhere.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { settings: Record<string, string>; setDialog: (d: null) => void; selectMessage: (id: number) => Promise<void>; toggleAsk: () => void } } }; calls: Record<string, unknown[][]> };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });
const setting = (page: Page, k: string) => page.evaluate((key) => (window as unknown as Win).hankomail.store.getState().settings[key], k);
const calls = (page: Page, n: string) => page.evaluate((name) => (window as unknown as Win).calls[name] ?? [], n);

async function open(page: Page, screen: string) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto(`/?screen=${screen}&theme=light`);
  await expect(settings(page).getByRole("heading", { name: "AI & privacy" })).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = {};
    for (const name of ["aiSetKey", "aiTest"]) {
      const real = w.hankomail.backend[name].bind(w.hankomail.backend);
      w.hankomail.backend[name] = (...a: unknown[]) => ((w.calls[name] ??= []).push(a), real(...a));
    }
  });
}

test("ai settings: the feature switches write their settings", async ({ page }) => {
  await open(page, "settings-ai");
  for (const [name, key] of [["Conversation summaries", "ai_summaries"], ["Writing assistance", "ai_write"], ["Questions about your mail", "ai_ask"]]) {
    await settings(page).getByRole("switch", { name }).click();
    await expect.poll(() => setting(page, key)).toBe("off");
  }
  await settings(page).getByRole("button", { name: "Review privacy" }).click();
  await expect(settings(page).getByRole("tab", { name: "What may be sent" })).toHaveAttribute("aria-selected", "true");
});

test("ai settings: your own model is the only connection, and saves and tests", async ({ page }) => {
  await open(page, "settings-ai");
  await expect(settings(page).getByText("HankoMail AI")).toHaveCount(0);
  await settings(page).getByRole("button", { name: "Your own model" }).click();
  await expect(settings(page).getByRole("heading", { name: "Your own model" })).toBeVisible();
  await expect(settings(page).getByText(/sign in|plan|subscription/i)).toHaveCount(0);
  await settings(page).getByRole("textbox", { name: "Server address" }).fill("http://localhost:11434/v1");
  await settings(page).getByRole("textbox", { name: "Model" }).fill("llama3.1:8b");
  await settings(page).getByRole("textbox", { name: "API key" }).fill("secret");
  await settings(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(() => calls(page, "aiSetKey")).toEqual([["secret"]]);
  await expect.poll(() => setting(page, "ai_server")).toBe("http://localhost:11434/v1");
  await expect.poll(() => setting(page, "ai_model")).toBe("llama3.1:8b");
  await settings(page).getByRole("button", { name: "Test connection" }).click();
  await expect(settings(page).getByText(/^Answered in \d+ ms$/)).toBeVisible();
});

test("ai settings: with AI off, every AI surface says AI off", async ({ page }) => {
  await open(page, "settings-ai");
  await settings(page).getByRole("switch", { name: "Use AI" }).click();
  await expect.poll(() => setting(page, "ai_consent")).toBe("no");
  // Turning it on again asks first.
  await settings(page).getByRole("switch", { name: "Use AI" }).click();
  await expect(page.getByRole("dialog", { name: "Turn on AI" })).toBeVisible();
  await page.getByRole("button", { name: "Not now" }).click();
  await page.evaluate(async () => {
    const st = (window as unknown as Win).hankomail.store.getState();
    st.setDialog(null);
    await st.selectMessage(1);
    st.toggleAsk();
  });
  const pane = page.getByRole("region", { name: "Reading" });
  await expect(pane.getByRole("button", { name: "Set up AI to summarize" })).toBeVisible();
  await expect(page.getByRole("region", { name: "Ask Hanko" }).getByRole("heading", { name: "A little help, when you want it" })).toBeVisible();
  await pane.getByRole("button", { name: "Reply", exact: true }).click();
  await expect(pane.getByText("AI off")).toBeVisible();
});

test("ai settings: the user chooses when the model thinks, and is told what is lost", async ({ page }) => {
  await open(page, "settings-ai");
  const thinking = settings(page).getByRole("button", { name: "Thinking" });
  await expect(thinking).toHaveText(/Always/);
  await expect(settings(page).getByText("The model thinks before each step: slower, and most careful with sums and dates.")).toBeVisible();
  for (const [label, value] of [["Only when planning", "plan"], ["Off", "off"], ["Always", "on"]]) {
    await thinking.click();
    await page.getByRole("menuitem", { name: label, exact: true }).click();
    await expect.poll(() => setting(page, "ai_thinking")).toBe(value);
    if (value !== "on") await expect(settings(page).getByText(/Faster, but sums and dates can come out wrong\./)).toBeVisible();
  }
});
