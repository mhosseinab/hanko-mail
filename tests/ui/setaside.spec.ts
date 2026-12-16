// Set aside (plan item 3): a snooze with no date, waiting in Snoozed.
import { test, expect } from "@playwright/test";

test("set aside from the snooze menu, then find it in Snoozed under Set aside", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const reading = page.getByRole("region", { name: "Reading" });
  const subject = (await reading.getByRole("heading").first().textContent())!.trim();
  await reading.getByRole("button", { name: "Snooze", exact: true }).click();
  await page.getByRole("menuitem", { name: /Set aside/ }).click();
  await expect(page.getByText("Set aside. It waits in Snoozed until you bring it back.")).toBeVisible();
  const list = page.getByRole("region", { name: "Messages" });
  await expect(list.getByText(subject, { exact: true })).toHaveCount(0);
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Snoozed/ }).click();
  await expect(list.getByText("Set aside", { exact: true })).toBeVisible();
  await expect(list.getByText(subject, { exact: true })).toBeVisible();
});

test("the composer's Send later does not offer Set aside, and E sets aside from the list", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=compose&theme=light");
  await page.getByRole("button", { name: "Send later" }).first().click();
  await expect(page.getByRole("menuitem", { name: /Set aside/ })).toHaveCount(0);
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Nina Park" }).first().click();
  await page.keyboard.press("e");
  await expect(page.getByText("Set aside. It waits in Snoozed until you bring it back.")).toBeVisible();
});

test("a set-aside message is brought back from Snoozed to the inbox", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const reading = page.getByRole("region", { name: "Reading" });
  const subject = (await reading.getByRole("heading").first().textContent())!.trim();
  await reading.getByRole("button", { name: "Snooze", exact: true }).click();
  await page.getByRole("menuitem", { name: /Set aside/ }).click();
  const folders = page.getByRole("region", { name: "Folders" });
  const list = page.getByRole("region", { name: "Messages" });
  await folders.getByRole("button", { name: /^Snoozed/ }).click();
  await list.getByRole("button").filter({ hasText: subject }).first().click();
  await reading.getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Bring back now" }).click();
  await expect(list.getByText(subject, { exact: true })).toHaveCount(0);
  await folders.getByRole("button", { name: /^All inboxes/ }).click();
  await expect(list.getByText(subject, { exact: true })).toBeVisible();
});

test("E on several selected messages sets them all aside, and one Undo brings them all back", async ({ page }) => {
  type Win = { hankomail: { store: { getState: () => { items: { id: number }[]; selected: number[] }; setState: (p: { selected: number[] }) => void } } };
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  const list = page.getByRole("region", { name: "Messages" });
  await list.getByRole("button").filter({ hasText: "Nina Park" }).first().click();
  const before = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().items.length);
  await page.evaluate(() => { const st = (window as unknown as Win).hankomail.store; st.setState({ selected: st.getState().items.slice(0, 3).map((m) => m.id) }); });
  await page.keyboard.press("e");
  await expect(page.getByText("3 messages set aside.", { exact: false })).toBeVisible();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().items.length)).toBe(before);
});
