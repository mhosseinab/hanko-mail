// R1-2 AC2: the inputs work by keyboard (on the gallery screen, sample backend).
import { test, expect } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 });
  await page.goto("/?screen=gallery&theme=light");
});

test("controls: Select changes value by keyboard only", async ({ page }) => {
  const select = page.getByLabel("Undo send");
  await select.focus();
  await expect(select).toHaveValue("10");
  await page.keyboard.press("ArrowDown");
  await expect(select).toHaveValue("30");
});

test("controls: Switch toggles on space", async ({ page }) => {
  const sw = page.getByRole("switch", { name: "Example switch" });
  await sw.focus();
  await expect(sw).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Space");
  await expect(sw).toHaveAttribute("aria-checked", "false");
});

test("controls: Tabs move with the arrow keys", async ({ page }) => {
  const tabs = page.getByRole("tablist", { name: "Message source" });
  await tabs.getByRole("tab", { name: "Headers" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(tabs.getByRole("tab", { name: "Full source" })).toHaveAttribute("aria-selected", "true");
});
