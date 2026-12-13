// Settings: an account being removed says so, and cannot be used meanwhile.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { accounts: { id: number; name: string }[] }; setState: (s: object) => void } } };

const row = (page: Page, name: string) => page.getByLabel(new RegExp(`^${name}.*, \\S+@`));
async function open(page: Page, screen = "settings-accounts", size = { width: 1440, height: 960 }) {
  await page.setViewportSize(size);
  await page.goto(`/?screen=${screen}&theme=light&removing`);
  await page.waitForFunction(() => !!(window as unknown as Win).hankomail?.store);
}
async function remove(page: Page) {
  await row(page, "Work").getByRole("button", { name: "Remove" }).click();
  await page.getByRole("button", { name: "Remove account" }).click();
}

test("removing an account: its row says so and its buttons cannot be used", async ({ page }) => {
  await open(page);
  await remove(page);
  await expect(row(page, "Work")).toContainText("Removing…");
  await expect(row(page, "Work").locator(".animate-spin")).toBeVisible();
  for (const b of await row(page, "Work").getByRole("button").all()) await expect(b).toBeDisabled();
  await expect(row(page, "Work")).toHaveAttribute("draggable", "false");
  await expect(row(page, "Personal").getByRole("button", { name: "Remove" })).toBeEnabled();
  await expect(page.getByRole("status").filter({ hasText: "Removing Work" })).toHaveCount(1);
});

test("removing an account: its form is not offered, another account's is", async ({ page }) => {
  await open(page);
  await expect(page.getByRole("heading", { name: "Edit account · Work" })).toBeVisible();
  await remove(page);
  await expect(page.getByRole("heading", { name: "Edit account · Personal" })).toBeVisible();
  await page.evaluate(() => (window as unknown as Win).hankomail.store.setState({ removing: [1, 2] }));
  await expect(page.getByRole("heading", { name: /^Edit account/ })).toHaveCount(0);
});

test("removing an account: it cannot be synced from Storage & sync", async ({ page }) => {
  await open(page, "settings-storage");
  await page.evaluate(() => (window as unknown as Win).hankomail.store.setState({ removing: [1, 2] }));
  await expect(page.getByText("Removing…")).toHaveCount(2);
  for (const b of await page.getByRole("button", { name: /Sync now|Reconnect/ }).all()) await expect(b).toBeDisabled();
});

for (const width of [1440, 390, 320])
  test(`removing an account: the rows fit with long names, ${width} wide`, async ({ page }) => {
    await open(page, "settings-accounts", { width, height: 844 });
    await page.evaluate(() => {
      const { store } = (window as unknown as Win).hankomail;
      store.setState({ accounts: store.getState().accounts.map((a) => ({ ...a, name: `${a.name} ${"of the Northstar Accounting and Billing Department ".repeat(4)}` })), removing: [2] });
    });
    await expect(page.getByText("Removing…")).toBeVisible();
    for (const name of ["Personal", "Work"]) {
      const r = row(page, name);
      const box = (await r.boundingBox())!;
      expect(box.x + box.width).toBeLessThanOrEqual(width);
      const title = (await r.getByText(new RegExp(`^${name}`)).boundingBox())!;
      const tag = (await r.getByText(name === "Work" ? "Removing…" : "Up to date").boundingBox())!;
      expect(title.height).toBeLessThan(30);
      expect(title.x + title.width <= tag.x || title.y + title.height <= tag.y).toBe(true);
      for (const b of await r.getByRole("button").all()) {
        const at = (await b.boundingBox())!;
        expect(at.x + at.width).toBeLessThanOrEqual(box.x + box.width + 0.5);
        if (width < 700) {
          expect(at.height).toBe(44);
          expect(at.y).toBeGreaterThanOrEqual(tag.y + tag.height);
        }
      }
    }
  });
