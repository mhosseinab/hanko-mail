// Templates with fill-ins (plan item 4).
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { templates: { name: string; html: string }[]; draft: { html: string } | null; fillWarning: unknown } } } };
const state = (page: Page) => page.evaluate(() => { const s = (window as unknown as Win).hankomail.store.getState(); return { names: s.templates.map((t) => t.name), html: s.draft?.html ?? "", warning: s.fillWarning }; });

test("insert a template, Tab through its fill-ins, and be asked before sending one left empty", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Templates" }).click();
  await page.getByRole("menuitem", { name: /Weekly status/ }).click();
  const text = page.locator('[role="textbox"][aria-multiline="true"]').first();
  await expect(text.locator("mark")).toHaveCount(4);
  // The first fill-in is selected: typing replaces it as plain text.
  await page.keyboard.type("Lena");
  await expect(text.locator("mark")).toHaveCount(3);
  await page.keyboard.press("Tab");
  await page.keyboard.type("the launch");
  await expect(text.locator("mark")).toHaveCount(2);
  await expect(text).toContainText("Hi Lena,");
  await expect(text).toContainText("Here is where the launch stands");
  await page.getByRole("button", { name: "Send", exact: true }).click();
  const ask = page.getByRole("dialog", { name: "Fill-ins are still empty" });
  await expect(ask).toContainText("2 fill-ins are still empty");
  await ask.getByRole("button", { name: "Go back" }).click();
  await expect(ask).toBeHidden();
  expect((await state(page)).warning).toBeNull();
});

test("save the open message as a template, and make one with a fill-in in Settings", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Templates" }).click();
  await page.getByRole("menuitem", { name: "Save this message as a template…" }).click();
  const dialog = page.getByRole("dialog", { name: "Save as a template" });
  await dialog.getByRole("textbox", { name: "Template name" }).fill("Launch reply");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect.poll(async () => (await state(page)).names).toContain("Launch reply");

  await page.goto("/?screen=settings-signatures&theme=light");
  const section = page.getByRole("region", { name: "Templates" });
  await expect(section.getByText("Weekly status")).toBeVisible();
  await section.getByRole("button", { name: "New template" }).click();
  await section.getByRole("textbox", { name: "Template name" }).fill("Thanks");
  const body = section.getByRole("textbox", { name: "Template text" });
  await body.click();
  await page.keyboard.type("Thanks, name.");
  await body.evaluate((el) => {
    const t = el.querySelector("p")!.firstChild!;
    const r = document.createRange();
    r.setStart(t, 8);
    r.setEnd(t, 12);
    const sel = window.getSelection()!;
    sel.removeAllRanges();
    sel.addRange(r);
  });
  await section.getByRole("button", { name: "Fill-in", exact: true }).click();
  await section.getByRole("button", { name: "Save template" }).click();
  await expect.poll(async () => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().templates.find((t) => t.name === "Thanks")?.html)).toContain("<mark>name</mark>");
});

test("in a narrow window Send also asks about empty fill-ins", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Templates" }).click();
  await page.getByRole("menuitem", { name: /Weekly status/ }).click();
  await expect(page.locator('[role="textbox"][aria-multiline="true"]').first().locator("mark")).toHaveCount(4);
  await page.setViewportSize({ width: 420, height: 860 });
  await page.getByRole("button", { name: "Send", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "Fill-ins are still empty" })).toBeVisible();
});
