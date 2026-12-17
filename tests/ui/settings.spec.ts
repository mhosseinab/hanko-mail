// R5-1: Settings · Accounts — Save sends what changed, Remove asks first, a failed test shows on the form.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { accounts: { id: number; displayName: string; imap: unknown; smtp: unknown }[]; setProgress: (p: object) => void } } }; calls: Record<string, unknown[][]> };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });
const calls = (page: Page, name: string) => page.evaluate((n) => (window as unknown as Win).calls[n] ?? [], name);

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-accounts&theme=light");
  await expect(settings(page).getByRole("heading", { name: "Edit account · Work" })).toBeVisible();
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.calls = {};
    const b = w.hankomail.backend;
    b.updateAccount = async (id: unknown, update: unknown) => ((w.calls.updateAccount ??= []).push([id, update]), { ...w.hankomail.store.getState().accounts.find((a) => a.id === id), displayName: (update as { displayName: string }).displayName });
    b.renameAccount = async (id: unknown, name: unknown) => void (w.calls.renameAccount ??= []).push([id, name]);
    b.setSenderName = async (id: unknown, name: unknown) => void (w.calls.setSenderName ??= []).push([id, name]);
    b.removeAccount = async (id: unknown) => void (w.calls.removeAccount ??= []).push([id]);
    b.retryAccount = async (id: unknown) => void (w.calls.retryAccount ??= []).push([id]);
  });
}

test("settings: Save sends only what changed", async ({ page }) => {
  await open(page);
  const before = await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().accounts.find((a) => a.id === 2)!);
  await settings(page).getByRole("textbox", { name: "Account name" }).fill("Office");
  await settings(page).getByRole("button", { name: "Save changes" }).click();
  await expect.poll(() => calls(page, "updateAccount").then((c) => c.length)).toBe(1);
  const [[id, update]] = (await calls(page, "updateAccount")) as [number, { displayName: string; password: string; imap: unknown; smtp: unknown }][];
  expect(id).toBe(2);
  expect(update.displayName).toBe(before.displayName); // the account name is not the sender name
  expect(await calls(page, "renameAccount")).toEqual([[2, "Office"]]);
  expect(update.password).toBe(""); // untouched: the saved one stays
  expect(update.imap).toEqual(before.imap);
  expect(update.smtp).toEqual(before.smtp);
});

test("settings: Remove asks first", async ({ page }) => {
  await open(page);
  await settings(page).getByRole("button", { name: "Remove" }).first().click();
  const ask = page.getByRole("dialog", { name: "Remove account" });
  await expect(ask.getByText("Remove Personal?")).toBeVisible();
  await ask.getByRole("button", { name: "Keep it" }).click();
  expect(await calls(page, "removeAccount")).toEqual([]);
  await settings(page).getByRole("button", { name: "Remove" }).first().click();
  await page.getByRole("dialog", { name: "Remove account" }).getByRole("button", { name: "Remove account" }).click();
  await expect.poll(() => calls(page, "removeAccount")).toEqual([[1]]);
});

test("settings: a failed test shows its message on the form", async ({ page }) => {
  await open(page);
  await settings(page).getByRole("button", { name: "Test connection" }).click();
  await expect.poll(() => calls(page, "retryAccount")).toEqual([[2]]);
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setProgress({ accountId: 2, phase: "error", done: 0, total: 0, message: "The server refused the password. Sign in again." }));
  await expect(settings(page).getByText("The server refused the password. Sign in again.")).toBeVisible();
  await expect(settings(page).getByRole("textbox", { name: "Password" })).toHaveAttribute("aria-invalid", "true");
});

test("settings: the name recipients see is set in Mail", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Mail", exact: true }).click();
  const field = settings(page).getByRole("textbox", { name: "Name shown to recipients from Work" });
  await field.fill("Alex M.");
  await field.blur();
  await expect.poll(() => calls(page, "setSenderName")).toEqual([[2, "Alex M."]]);
});

test("settings: a POP3 account shows its server and chooses whether deleting here deletes on the server", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const w = window as unknown as Win & { hankomail: { store: { setState: (s: object) => void } } };
    const pop = { host: "pop.northstar.example", port: 995, security: "tls", username: "alex" };
    w.hankomail.backend.pop3Settings = async () => ({ server: pop, deleteFromServer: false });
    w.hankomail.backend.setDeleteFromServer = async (id: unknown, on: unknown) => void (w.calls.setDeleteFromServer ??= []).push([id, on]);
    const accounts = w.hankomail.store.getState().accounts.map((a) => (a.id === 2 ? { ...a, kind: "pop3", oauth: false, imap: null } : a));
    w.hankomail.store.setState({ accounts });
  });
  await expect(settings(page).getByLabel("Incoming server (POP3)")).toHaveValue("pop.northstar.example");
  await expect(settings(page).getByLabel("Incoming server (POP3)")).toBeDisabled();
  const option = settings(page).getByLabel("When I delete a message here, also delete it from the server");
  await expect(option).not.toBeChecked();
  await option.check();
  expect(await calls(page, "setDeleteFromServer")).toEqual([[2, true]]);
});

test("settings: removing a POP3 account warns that mail kept only here is lost", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const w = window as unknown as Win & { hankomail: { store: { setState: (s: object) => void } } };
    const accounts = w.hankomail.store.getState().accounts.map((a) => (a.id === 1 ? { ...a, kind: "pop3", oauth: false, imap: null } : a));
    w.hankomail.store.setState({ accounts });
  });
  await settings(page).getByRole("button", { name: "Remove" }).first().click();
  const ask = page.getByRole("dialog", { name: "Remove account" });
  await expect(ask.getByText(/mail that is no longer on the server is lost for good/)).toBeVisible();
  await expect(ask.getByText(/Nothing changes on the server/)).toHaveCount(0);
});

test("settings: an account that cannot reach its server while offline is not asked to sign in again", async ({ page }) => {
  await open(page);
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().setProgress({ accountId: 2, phase: "error", done: 0, total: 0, message: "Could not reach imap.example.com (no connection)." }));
  await expect(settings(page).getByText("Not syncing")).toBeVisible();
  await expect(settings(page).getByRole("button", { name: "Reconnect" })).toHaveCount(0);
});

test("settings: Hide images from the internet can be switched off", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Mail", exact: true }).click();
  const hide = settings(page).getByRole("switch", { name: "Hide images from the internet" });
  await expect(hide).toBeChecked();
  await hide.click();
  await expect(hide).not.toBeChecked();
  await expect.poll(() => page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { settings: Record<string, string> } } } }).hankomail.store.getState().settings.remote_images)).toBe("on");
});

test("settings: the incoming username is shown but fixed, and the outgoing one can change", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const w = window as unknown as Win & { hankomail: { store: { setState: (s: object) => void } } };
    w.hankomail.backend.pop3Settings = async () => ({ server: { host: "pop.northstar.example", port: 995, security: "tls", username: "alex" }, deleteFromServer: false });
    const accounts = w.hankomail.store.getState().accounts.map((a) => (a.id === 2 ? { ...a, kind: "pop3", oauth: false, imap: null } : a));
    w.hankomail.store.setState({ accounts });
  });
  const incoming = settings(page).getByRole("textbox", { name: "Incoming username" });
  await expect(incoming).toHaveValue("alex");
  await expect(incoming).toBeDisabled();
  await settings(page).getByRole("textbox", { name: "Outgoing server (SMTP)" }).fill("smtp.northstar.example");
  await settings(page).getByRole("textbox", { name: "Outgoing username" }).fill("alex-out");
  await settings(page).getByRole("button", { name: "Save changes" }).click();
  await expect.poll(() => calls(page, "updateAccount").then((c) => c.length)).toBe(1);
  const [[, update]] = (await calls(page, "updateAccount")) as [number, { imap: unknown; smtp: unknown }][];
  expect(update.imap).toBeNull();
  expect(update.smtp).toEqual({ host: "smtp.northstar.example", port: 465, security: "tls", username: "alex-out" });
});
