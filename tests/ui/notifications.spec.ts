// R5-5: Notifications, Storage, About and What's new — switches write their settings; What's new once.
import { test, expect, type Page } from "@playwright/test";

type Win = { hankomail: { store: { getState: () => { settings: Record<string, string>; init: () => Promise<void>; whatsNew: unknown } } } };
const settings = (page: Page) => page.getByRole("region", { name: "Settings" });
const setting = (page: Page, key: string) => page.evaluate((k) => (window as unknown as Win).hankomail.store.getState().settings[k], key);

test("notifications: each switch writes its setting", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-notifications&theme=light");
  const sw = (name: string) => settings(page).getByRole("switch", { name });
  await sw("Show the sender and subject").click();
  await expect.poll(() => setting(page, "notify_details")).toBe("off");
  await sw("New mail in Work").click();
  await expect.poll(() => setting(page, "notify_muted")).toBe("[2]");
  await sw("Keep running when the window is closed").click();
  await expect.poll(() => setting(page, "close_to_tray")).toBe("off");
  await sw("Start HankoMail when I sign in").click();
  await expect.poll(() => setting(page, "start_at_login")).toBe("on");
  await sw("Tell me about new mail").click();
  await expect.poll(() => setting(page, "notifications")).toBe("off");
  await expect(sw("Show the sender and subject")).toBeDisabled();
});

test("storage: the usage count switch writes its setting", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-storage&theme=light");
  const before = await setting(page, "usage_stats");
  await settings(page).getByRole("switch", { name: "Count this installation" }).click();
  await expect.poll(() => setting(page, "usage_stats")).toBe(before === "on" ? "off" : "on");
});

test("what's new shows once per version, and again from About", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light&whatsnew");
  const dialog = page.getByRole("dialog", { name: "What’s new" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "Got it" }).click();
  await expect.poll(() => setting(page, "seen_version")).toBe("0.2.0");
  await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().init());
  await page.waitForTimeout(300);
  expect(await page.evaluate(() => (window as unknown as Win).hankomail.store.getState().whatsNew)).toBeNull();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByRole("navigation", { name: "Settings" }).getByRole("button", { name: "About HankoMail" }).click();
  await settings(page).getByRole("button", { name: "Show" }).click();
  await expect(dialog).toBeVisible();
});

test("about: the automatic update check can be switched off and on", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=settings-about&theme=light");
  const box = settings(page).getByRole("checkbox", { name: "Check automatically" });
  await expect(box).toBeChecked();
  await box.click({ force: true });
  await expect.poll(() => setting(page, "update_check")).toBe("off");
  await box.click({ force: true });
  await expect.poll(() => setting(page, "update_check")).toBe("on");
});
