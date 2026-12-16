// Saved AI providers: add one, switch to it in settings or in Ask Hanko, and no key is asked again.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { settings: Record<string, string>; toggleAsk: () => void; setDialog: (d: null) => void } } } };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });
const setting = (page: Page, k: string) => page.evaluate((key) => (window as unknown as Win).hankomail.store.getState().settings[key], k);

async function addLocal(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-ai&theme=light");
  await settings(page).getByRole("button", { name: "Your own model" }).click();
  const list = settings(page).getByRole("list", { name: "AI providers" });
  await expect(list.getByRole("listitem")).toHaveCount(1);
  await expect(list.getByRole("listitem").first()).toContainText("In use");
  await settings(page).getByRole("button", { name: "Add provider" }).click();
  await expect(settings(page).getByRole("heading", { name: "New provider" })).toBeVisible();
  await settings(page).getByRole("textbox", { name: "Name" }).fill("Local");
  await settings(page).getByRole("textbox", { name: "Server address" }).fill("http://localhost:11434/v1");
  await settings(page).getByRole("textbox", { name: "Model" }).fill("llama3.1:8b");
  await settings(page).getByRole("textbox", { name: "API key" }).fill("second");
  await settings(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(list.getByRole("listitem")).toHaveCount(2);
  return list;
}

test("ai providers: a second provider is saved beside the first, which stays in use", async ({ page }) => {
  await addLocal(page);
  expect(await setting(page, "ai_server")).toBe("https://api.example.com/v1");
  await expect(settings(page).getByRole("button", { name: "Use this · Local" })).toBeVisible();
});

test("ai providers: Use this switches the server and model, and switching back keeps the first", async ({ page }) => {
  const list = await addLocal(page);
  await settings(page).getByRole("button", { name: "Use this · Local" }).click();
  await expect.poll(() => setting(page, "ai_server")).toBe("http://localhost:11434/v1");
  await expect.poll(() => setting(page, "ai_model")).toBe("llama3.1:8b");
  await expect(list.getByRole("listitem").nth(1)).toContainText("In use");
  await settings(page).getByRole("button", { name: "Use this · api.example.com" }).click();
  await expect.poll(() => setting(page, "ai_server")).toBe("https://api.example.com/v1");
  await expect.poll(() => setting(page, "ai_model")).toBe("small-model");
});

test("ai providers: Ask Hanko switches between saved providers", async ({ page }) => {
  await addLocal(page);
  await page.evaluate(() => {
    const st = (window as unknown as Win).hankomail.store.getState();
    st.setDialog(null);
    st.toggleAsk();
  });
  const ask = page.getByRole("region", { name: "Ask Hanko" });
  await ask.getByRole("button", { name: "AI provider" }).click();
  await page.getByRole("menuitem", { name: "Local", exact: true }).click();
  await expect.poll(() => setting(page, "ai_server")).toBe("http://localhost:11434/v1");
});
