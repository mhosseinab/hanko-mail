// Downloading older mail again for its attached files: off until it is switched on, and never for more days than were given.
import { test, expect, type Page } from "@playwright/test";
import { calls, open, settings, state, unchanged, type Win } from "./meaningpage";
import { ask, show } from "./askpage";

const title = "Read files attached to older mail";
const toggle = (page: Page) => settings(page).getByRole("switch", { name: title });
const day = (page: Page, name: "From" | "To") => settings(page).getByLabel(name, { exact: true });
const days = async (page: Page) => {
  const s = (await state(page, "settings"))!;
  return [s.files_older_from ?? "", s.files_older_to ?? ""];
};
const storage = async (page: Page, o: Parameters<typeof open>[2] = {}) => open(page, "off", { tab: "settings-storage", ...o });
/** Longer than a date waits before it is stored. */
const settle = (page: Page) => page.waitForTimeout(900);

test("older files: off until it is switched on, and opening the page changes nothing", async ({ page }) => {
  await storage(page);
  await expect(toggle(page)).not.toBeChecked();
  await expect(settings(page).getByText("Downloads older mail again from your mail server, at most 500 MB a day for each account, so that search finds the text of its files. Files in new mail are always read.")).toBeVisible();
  await expect(day(page, "From")).toHaveValue("");
  await expect(day(page, "To")).toHaveValue("");
  await expect(settings(page).getByText("Leave empty for no limit. Both days are included.")).toBeVisible();
  await unchanged(page);
});

test("older files: on without dates, and off again, by keyboard", async ({ page }) => {
  await storage(page);
  await toggle(page).focus();
  await page.keyboard.press("Space");
  await expect(toggle(page)).toBeChecked();
  await toggle(page).press("Space");
  await expect(toggle(page)).not.toBeChecked();
  expect(await calls(page)).toEqual([["setSetting", ["files_older", "on"]], ["setSetting", ["files_older", "off"]]]);
});

test("older files: each date is stored, kept, and can be cleared", async ({ page }) => {
  await storage(page);
  await toggle(page).click();
  await day(page, "From").fill("2024-01-01");
  await day(page, "To").fill("2024-12-31");
  await expect.poll(() => days(page)).toEqual(["2024-01-01", "2024-12-31"]);
  await toggle(page).click();
  await toggle(page).click();
  await expect(day(page, "From")).toHaveValue("2024-01-01");
  await day(page, "From").fill("");
  await expect.poll(() => days(page)).toEqual(["", "2024-12-31"]);
});

test("older files: a date is stored when the page is left at once", async ({ page }) => {
  await storage(page);
  await toggle(page).click();
  await day(page, "From").fill("2024-01-01");
  await page.evaluate(() => (window as unknown as { hankomail: { store: { getState: () => { setDialog: (d: null) => void } } } }).hankomail.store.getState().setDialog(null));
  expect(await days(page)).toEqual(["2024-01-01", ""]);
});

test("older files: From later than To is said at the field and not stored", async ({ page }) => {
  await storage(page);
  await toggle(page).click();
  await day(page, "To").fill("2024-12-31");
  await expect.poll(() => days(page)).toEqual(["", "2024-12-31"]);
  await day(page, "From").fill("2025-06-01");
  await expect(day(page, "From")).toHaveAccessibleDescription("From is later than To. This date is not used.");
  await expect(day(page, "From")).toHaveAttribute("aria-invalid", "true");
  await expect(day(page, "To")).toHaveAttribute("aria-invalid", "false");
  await settle(page);
  expect(await days(page)).toEqual(["", "2024-12-31"]);
  // Corrected at the other end, both are stored: the one that was held back first, so that the range is never wider than asked.
  await day(page, "To").fill("2025-12-31");
  await expect(day(page, "From")).toHaveAttribute("aria-invalid", "false");
  await expect.poll(() => days(page)).toEqual(["2025-06-01", "2025-12-31"]);
  expect((await calls(page)).slice(-2)).toEqual([["setSetting", ["files_older_from", "2025-06-01"]], ["setSetting", ["files_older_to", "2025-12-31"]]]);
  await day(page, "To").fill("2025-01-01");
  await expect(day(page, "To")).toHaveAccessibleDescription("To is earlier than From. This date is not used.");
  await settle(page);
  expect(await days(page)).toEqual(["2025-06-01", "2025-12-31"]);
});

test("older files: a date that is not finished is not stored, neither as another year nor as no limit", async ({ page }) => {
  await storage(page);
  await toggle(page).click();
  await day(page, "From").fill("2024-01-01");
  await expect.poll(() => days(page)).toEqual(["2024-01-01", ""]);
  await day(page, "From").focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.type("2"); // the year 2
  await settle(page);
  expect(await days(page)).toEqual(["2024-01-01", ""]);
  await page.keyboard.press("Backspace"); // no year
  await settle(page);
  expect(await days(page)).toEqual(["2024-01-01", ""]);
  await day(page, "To").focus();
  await expect(day(page, "From")).toHaveAccessibleDescription("This date is not complete, so it is not used. Finish it or clear it.");
  await settle(page);
  expect(await days(page)).toEqual(["2024-01-01", ""]);
});

test("older files: how far the reading is, under the switch, and why it waits", async ({ page }) => {
  await storage(page, { files: "reading" });
  await expect(settings(page).getByRole("progressbar", { name: "Reading attached files" })).toBeVisible();
  await expect(settings(page)).toContainText("140 of 620 messages.");
  await storage(page, { files: "paused" });
  await expect(settings(page)).toContainText("410 of 620 messages. The limit for today is reached. Reading goes on tomorrow.");
});

for (const size of [{ width: 390, height: 844 }, { width: 320, height: 700 }])
  test(`older files: fits ${size.width} wide`, async ({ page }) => {
    await storage(page, { files: "paused", size });
    await day(page, "To").fill("2024-12-31");
    await day(page, "From").fill("2025-06-01");
    for (const el of [toggle(page), day(page, "From"), day(page, "To"), settings(page).getByText("From is later than To.")]) {
      await el.scrollIntoViewIfNeeded();
      const box = (await el.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(16);
      expect(box.x + box.width).toBeLessThanOrEqual(size.width - 16);
    }
    const [from, to] = [(await day(page, "From").boundingBox())!, (await day(page, "To").boundingBox())!];
    expect(to.y).toBeGreaterThan(from.y + from.height);
  });

test("older files: the note on files not read yet leads to the setting while it is off", async ({ page }) => {
  await show(page, ["answer"]);
  await page.evaluate(() => {
    const { store } = (window as unknown as Win).hankomail;
    store.setState((s) => ({ chat: (s.chat as { found: object }[]).map((t) => ({ ...t, found: { ...t.found, filesUnread: 3 } })) }));
  });
  const link = ask(page).getByRole("button", { name: "Files in older mail" });
  await expect(link).toBeVisible();
  await page.evaluate(() => (window as unknown as Win).hankomail.store.setState((s) => ({ settings: { ...(s.settings as object), files_older: "on" } })));
  await expect(link).toHaveCount(0);
  await page.evaluate(() => (window as unknown as Win).hankomail.store.setState((s) => ({ settings: { ...(s.settings as object), files_older: "off" } })));
  await link.click();
  await expect(toggle(page)).toBeVisible();
  await expect(toggle(page)).not.toBeChecked();
});

test("older files: on a phone the accounts above it keep their text clear of their buttons", async ({ page }) => {
  await storage(page, { size: { width: 390, height: 844 } });
  for (const [text, button] of [["alex.morgan@gmail.com", "Sync now"], ["Work needs you to sign in again.", "Reconnect"]]) {
    const t = (await settings(page).getByText(text).boundingBox())!;
    const b = (await settings(page).getByRole("button", { name: button }).first().boundingBox())!;
    expect(b.y).toBeGreaterThanOrEqual(t.y + t.height);
    expect(b.x + b.width).toBeLessThanOrEqual(390 - 48);
  }
});

test("older files: on a phone the accounts' buttons are as wide as the row and high enough to touch", async ({ page }) => {
  await storage(page, { size: { width: 390, height: 844 } });
  for (const [tag, button] of [["Up to date", "Sync now"], ["Needs attention", "Reconnect"]]) {
    const t = (await settings(page).getByText(tag, { exact: true }).first().boundingBox())!;
    const b = (await settings(page).getByRole("button", { name: button }).first().boundingBox())!;
    expect(b.height).toBe(44);
    expect(b.width).toBeGreaterThan(200);
    expect(b.y).toBeGreaterThanOrEqual(t.y + t.height);
  }
});

for (const [theme, os, scheme] of [["dark", "light", "dark"], ["light", "dark", "light"], ["system", "dark", "dark"]] as const)
  test(`older files: the calendar button can be seen, theme ${theme} on a ${os} computer`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: os });
    await storage(page, theme === "system" ? {} : { theme });
    if (theme === "system") await page.evaluate(() => document.documentElement.removeAttribute("data-theme"));
    await toggle(page).click();
    // "light dark" follows the computer.
    const used = await day(page, "From").evaluate((el) => getComputedStyle(el).colorScheme);
    expect(used).toBe(theme === "system" ? "light dark" : scheme);
  });
