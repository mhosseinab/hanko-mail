// An account that stopped syncing says why, and one that signs in with the browser can always sign in again.
import { test, expect, type Page } from "@playwright/test";

type Account = { id: number; name: string; oauth: boolean };
type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { accounts: Account[]; setProgress: (p: object) => void } } }; calls: unknown[][] };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });
const REASON = "Microsoft did not answer the mail server's sign-in: AUTHENTICATE failed.";

/** Settings · Accounts with an account that signs in with the browser stuck on an error that is not a sign-in one. */
async function stuck(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-accounts&theme=light");
  await expect(settings(page).getByRole("heading", { name: /^Edit account · / })).toBeVisible();
  return page.evaluate((reason) => {
    const w = window as unknown as Win;
    w.calls = [];
    w.hankomail.backend.oauthSignIn = async (...a: unknown[]) => void w.calls.push(a);
    const a = w.hankomail.store.getState().accounts.find((x) => x.oauth)!;
    w.hankomail.store.getState().setProgress({ accountId: a.id, phase: "error", done: 0, total: 0, message: reason });
    return a;
  }, REASON);
}

test("account stuck: the page says why the account is not syncing, once", async ({ page }) => {
  const a = await stuck(page);
  await expect(settings(page).getByLabel(new RegExp(`^${a.name}, `)).getByText("Not syncing")).toBeVisible();
  // On its row, or on its form when that is the one open.
  await expect(settings(page).getByText(REASON)).toBeVisible();
});

test("account stuck: another account's form open, the row says why", async ({ page }) => {
  const a = await stuck(page);
  const other = await page.evaluate((id) => (window as unknown as Win).hankomail.store.getState().accounts.find((x) => x.id !== id)!, a.id);
  // The screen opens on that other account's form.
  await expect(settings(page).getByRole("heading", { name: `Edit account · ${other.name}` })).toBeVisible();
  await expect(settings(page).getByLabel(new RegExp(`^${a.name}, `)).getByText(REASON)).toBeVisible();
});

test("account stuck: its form can sign in again with the browser", async ({ page }) => {
  const a = await stuck(page);
  // Open this account's form (the page shows one account's form at a time).
  const edit = settings(page).getByLabel(new RegExp(`^${a.name}, `)).getByRole("button", { name: "Edit" });
  if (await edit.isEnabled()) await edit.click();
  await expect(settings(page).getByRole("heading", { name: `Edit account · ${a.name}` })).toBeVisible();
  await settings(page).getByRole("button", { name: "Sign in again" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).calls.length)).toBe(1);
});
