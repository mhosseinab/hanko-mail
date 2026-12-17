// Deadlines the engine changes on its own (a sync removed the mail, another device moved it) show at once.
import { test, expect } from "@playwright/test";

type Win = { hankomail: { backend: { setDeadline: (ids: number[], at: number | null) => Promise<void> } } };

test("the Due count follows deadlines changed outside the app's own menus", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light&deadlines=1");
  const due = page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Due/ });
  await expect(due).toHaveAccessibleName(/3/);
  // As when the engine drops a deadline with its message, and reports changed mail.
  await page.evaluate(async () => {
    const { backend } = (window as unknown as Win).hankomail;
    const all = await (backend as unknown as { listDeadlines: () => Promise<{ id: number }[]> }).listDeadlines();
    await backend.setDeadline([all[0].id], null);
  });
  await expect(due).toHaveAccessibleName(/2/);
});

test("a deleted message with a deadline leaves the Due count", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light&deadlines=1");
  const due = page.getByRole("region", { name: "Folders" }).getByRole("button", { name: /^Due/ });
  await expect(due).toHaveAccessibleName(/3/);
  await page.getByRole("region", { name: "Messages" }).getByRole("button").filter({ hasText: "Launch checklist" }).first().click();
  await page.getByRole("region", { name: "Reading" }).getByRole("button", { name: "Delete" }).first().click();
  await expect(due).toHaveAccessibleName(/2/);
});
