import { test, expect } from "@playwright/test";
import type { Win } from "./askpage";

for (const consent of ["", "yes", "no"]) {
  test(`Today works without a provider when consent is ${consent || "unset"}`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 960 });
    await page.goto("/?screen=inbox&theme=light");
    await page.getByRole("region", { name: "Folders" }).waitFor();
    await page.evaluate(consent => {
      const w = window as unknown as Win;
      const { backend, store } = w.hankomail;
      w.calls = [];
      backend.aiAsk = (...args: unknown[]) => { w.calls.push(["ask", args]); throw Error("Unexpected request"); };
      store.setState({ settings: { ...store.getState().settings, ai_consent: consent, ai_server: "", ai_model: "", ai_providers: "" } });
    }, consent);
    await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Today/ }).click();
    await expect(page.getByPlaceholder("Search mail", { exact: true })).toBeVisible();
    await expect(page.getByRole("button", { name: "Suggest priorities" })).toHaveCount(0);
    await page.getByRole("button", { name: /Choose a task/ }).click();
    await page.getByLabel("New task", { exact: true }).fill("Check the agenda");
    await page.getByRole("button", { name: "Add to today" }).click();
    await expect(page.getByText("1 planned", { exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Ask Hanko", exact: true }).click();
    const ask = page.getByRole("region", { name: "Ask Hanko" });
    await expect(ask.getByRole("textbox")).toHaveCount(0);
    await ask.getByRole("button", { name: "Not now" }).click();
    await expect(ask).toHaveCount(0);
    await expect(page.getByText("Check the agenda", { exact: true })).toBeVisible();
    await page.getByRole("button", { name: "Ask Hanko", exact: true }).click();
    const enabled = consent === "yes";
    await ask.getByRole("button", { name: enabled ? "Choose a provider" : "Set up AI" }).click();
    const settings = page.getByRole("region", { name: "Settings" });
    await expect(settings.getByRole("heading", { name: enabled ? "AI providers" : "Your AI connection" })).toBeVisible();
    if (enabled) await expect(settings.getByText("No model selected")).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as Win).calls)).toEqual([]);
  });
}
