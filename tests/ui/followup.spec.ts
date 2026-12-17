// Follow-up reminders (plan item 5).
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { draft: { followUpAt?: number } | null } } } };
const draftAt = (page: Page) => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().draft?.followUpAt ?? null);

test("the composer's Send later menu sets a reminder, shown as a chip until removed", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Send later" }).first().click();
  await page.getByRole("menuitem", { name: /In 3 days/ }).click();
  await expect.poll(() => draftAt(page)).not.toBeNull();
  await expect(page.getByText(/Remind me .* if no reply/)).toBeVisible();
  await page.getByRole("button", { name: "Don't remind me" }).click();
  await expect.poll(() => draftAt(page)).toBeNull();
});

test("a sent message past its reminder is in Follow up, with No reply yet and Done", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const nav = page.getByRole("region", { name: "Folders" });
  await nav.getByRole("button", { name: /^Follow up/ }).click();
  const list = page.getByRole("region", { name: "Messages" });
  await list.getByRole("button").filter({ hasText: /Re:/ }).first().click();
  const reading = page.getByRole("region", { name: "Reading" });
  await expect(reading.getByText("No reply yet")).toBeVisible();
  await expect(reading.getByRole("button", { name: "Write a follow-up" })).toBeVisible();
  await reading.getByRole("button", { name: "Done" }).click();
  await expect(reading.getByText("No reply yet")).toBeHidden();
  await expect(nav.getByRole("button", { name: /^Follow up/ })).toBeHidden();
});

test("a message you sent can get a reminder from its menu", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Sent/ }).click();
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: /Re:/ }).last().click();
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitem", { name: "Remind me if no reply…" }).click();
  await page.getByRole("menuitem", { name: /Next week/ }).click();
  await expect(page.getByRole("region", { name: "Reading" }).getByText(/You will be reminded .* if nobody replies/)).toBeVisible();
});

test("a reminder chosen in the composer stays on the message once it is sent", async ({ page }) => {
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("button", { name: "New message" }).click();
  const composer = page.getByRole("region", { name: "Reading" });
  await composer.getByRole("textbox", { name: "To", exact: true }).fill("lena@northstar.example");
  await composer.getByRole("textbox", { name: "Subject" }).fill("Budget figures");
  await composer.getByRole("textbox", { name: "Message text" }).click();
  await page.keyboard.type("Could you send the figures?");
  await page.getByRole("button", { name: "Send later" }).first().click();
  await page.getByRole("menuitem", { name: /In 3 days/ }).click();
  await expect(page.getByText(/Remind me .* if no reply/)).toBeVisible();
  await composer.getByRole("textbox", { name: "Message text" }).click();
  await page.keyboard.press("Control+Enter");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Sent/ }).click();
  const sent = page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Budget figures" }).first();
  await expect(sent).toBeVisible({ timeout: 20_000 });
  await sent.click();
  await expect(page.getByRole("region", { name: "Reading" }).getByText(/You will be reminded .* if nobody replies/)).toBeVisible();
});
