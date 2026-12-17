// "Write a follow-up" on your own sent message goes to whom it was sent to, not back to you.
import { test, expect } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { draft: { to: string } | null; detail: { fromAddress: string; toAddresses: string } | null } } } };

test("write a follow-up is addressed to the recipients only", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Follow up/ }).click();
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: /Re:/ }).first().click();
  const reading = page.getByRole("region", { name: "Reading" });
  const m = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().detail!);
  await reading.getByRole("button", { name: "Write a follow-up" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).hankomail.store.getState().draft?.to ?? "")).not.toBe("");
  const to = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().draft!.to);
  expect(to.toLowerCase()).not.toContain(m.fromAddress.toLowerCase());
  expect(to).toContain(m.toAddresses.split(",")[0].trim());
});
