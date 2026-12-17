// "Go back" from the empty fill-ins question puts the cursor on the first empty fill-in, ready to type.
import { test, expect } from "@playwright/test";

test("go back selects the first empty fill-in, and typing replaces it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Templates" }).click();
  await page.getByRole("menuitem", { name: /Weekly status/ }).click();
  const text = page.locator('[role="textbox"][aria-multiline="true"]').first();
  await expect(text.locator("mark")).toHaveCount(4);
  // Skip "project": fill "name" and "what shipped", leaving the second and the last empty.
  await page.keyboard.type("Lena");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.type("the beta");
  await expect(text.locator("mark")).toHaveCount(2);
  await page.getByRole("button", { name: "Send", exact: true }).click();
  const ask = page.getByRole("dialog", { name: "Fill-ins are still empty" });
  await ask.getByRole("button", { name: "Go back" }).click();
  await expect(ask).toBeHidden();
  await expect(text).toBeFocused();
  await page.keyboard.type("the launch");
  await expect(text.locator("mark")).toHaveCount(1);
  await expect(text).toContainText("Here is where the launch stands");
});
