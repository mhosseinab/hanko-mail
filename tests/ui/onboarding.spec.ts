// R5-9: adding an account — a refused password shows the engine's words; Cancel abandons the browser sign-in.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { backend: Record<string, (...a: unknown[]) => Promise<unknown>>; store: { getState: () => { setDialog: (d: "add-account") => void } } }; cancelled: string[] };

async function open(page: Page) {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=shell&theme=light");
  await page.evaluate(() => {
    const w = window as unknown as Win;
    w.cancelled = [];
    const b = w.hankomail.backend;
    b.addAccount = async () => {
      throw "The server refused the password.";
    };
    let reject: (e: unknown) => void = () => {};
    b.oauthSignIn = () => new Promise((_, r) => (reject = r));
    b.oauthCancelSignIn = async (id: unknown) => {
      w.cancelled.push(id as string);
      reject("Sign-in was cancelled.");
    };
    w.hankomail.store.getState().setDialog("add-account");
  });
  await expect(page.getByRole("heading", { name: "Add your email account" })).toBeVisible();
}

test("onboarding: a wrong password shows the banner in the engine's words", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: /Other email account/ }).click();
  await page.getByLabel("Email address").fill("alex@northstar.example");
  await expect(page.getByLabel("Incoming server")).toHaveValue("imap.northstar.example");
  await expect(page.getByLabel("Outgoing server")).toHaveValue("smtp.northstar.example");
  await page.getByLabel("Password").fill("wrong");
  await page.getByRole("button", { name: "Connect account" }).click();
  const banner = page.getByRole("alert").filter({ hasText: "Couldn’t sign in" });
  await expect(banner).toContainText("The server refused the password.");
});

test("onboarding: Cancel returns to the choice", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: /Add Google account/ }).click();
  await page.getByRole("button", { name: "Continue in browser" }).click();
  await expect(page.getByText("Waiting for your browser…")).toBeVisible();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("heading", { name: "Add your email account" })).toBeVisible();
  await expect(page.getByRole("button", { name: /Other email account/ })).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as Win).cancelled.length)).toBe(1);
});

test("onboarding: after success the first sync starts and the inbox opens", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const w = window as unknown as Win & { synced: number };
    w.synced = 0;
    const b = w.hankomail.backend;
    b.addAccount = async () => ({ id: 1 });
    b.syncNow = async () => void w.synced++;
  });
  await page.getByRole("button", { name: /Other email account/ }).click();
  await page.getByLabel("Email address").fill("alex@northstar.example");
  await page.getByLabel("Password").fill("right");
  await page.getByRole("button", { name: "Connect account" }).click();
  await expect(page.getByRole("heading", { name: "Add your email account" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Connect account" })).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { synced: number }).synced)).toBe(1);
});

test("onboarding: leaving the set-up cancels its own waiting sign-in", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: /Add Google account/ }).click();
  await page.getByRole("button", { name: "Continue in browser" }).click();
  await expect(page.getByText("Waiting for your browser…")).toBeVisible();
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setDialog: (d: null) => void } } } }).hankomail.store.getState().setDialog(null));
  await expect.poll(() => page.evaluate(() => (window as unknown as Win).cancelled.length)).toBe(1);
});

test("onboarding: Gmail with an app password is offered beside Google sign-in", async ({ page }) => {
  await open(page);
  await expect(page.getByRole("button", { name: /Add Google account/ })).toBeEnabled();
  await page.getByRole("button", { name: "Use a Gmail app password" }).click();
  await expect(page.getByRole("heading", { name: "Add your Gmail account" })).toBeVisible();
  await expect(page.getByLabel("App password")).toBeVisible();
  await expect(page.getByLabel("Incoming server")).toHaveCount(0);
});

test("onboarding: a POP3 account is set up over TLS on port 995", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const w = window as unknown as Win & { added: unknown[] };
    w.added = [];
    w.hankomail.backend.addAccount = async (a: unknown) => (w.added.push(a), { id: 1 });
  });
  await page.getByRole("button", { name: /Other email account/ }).click();
  await page.getByLabel("Email address").fill("alex@northstar.example");
  await page.getByRole("radio", { name: /POP3/ }).click();
  await expect(page.getByLabel("Incoming server")).toHaveValue("pop.northstar.example");
  await expect(page.getByLabel("Port").first()).toHaveValue("995");
  await page.getByLabel("Password").fill("right");
  await page.getByRole("button", { name: "Connect account" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as { added: unknown[] }).added)).toEqual([expect.objectContaining({ imap: null, pop3: expect.objectContaining({ host: "pop.northstar.example", port: 995, security: "tls" }) })]);
});

test("onboarding: the window can be moved and closed while adding an account", async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const w = window as unknown as Win & { actions: unknown[] };
    w.actions = [];
    w.hankomail.backend.windowAction = async (a: unknown) => void w.actions.push(a);
  });
  await expect(page.locator("[data-tauri-drag-region]").first()).toBeVisible();
  await page.getByRole("button", { name: "Close" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as { actions: unknown[] }).actions)).toEqual(["close"]);
});

test("onboarding: incoming mail is a two-way choice and the server inputs line up", async ({ page }) => {
  await open(page);
  await page.setViewportSize({ width: 1240, height: 800 });
  await page.getByRole("button", { name: /Other email account/ }).click();
  await expect(page.getByRole("radio", { name: /IMAP/ })).toBeChecked();
  await expect(page.getByRole("combobox", { name: "Incoming mail" })).toHaveCount(0);
  for (const host of ["Incoming server", "Outgoing server"]) {
    const row = page.getByLabel(host).locator("xpath=ancestor::div[contains(@class,'flex w-full gap-4')][1]");
    const tops = await row.locator("input, select").evaluateAll((els) => els.map((e) => Math.round(e.getBoundingClientRect().top)));
    expect(new Set(tops).size).toBe(1);
  }
});
