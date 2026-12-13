// The dates for older mail are stored before it is switched on, so that no more is downloaded than was asked for.
import { test, expect, type Page } from "@playwright/test";
import { calls, open, settings, state, unchanged, type Win } from "./meaningpage";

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

/** Lets the writing of dates take a while, or be refused for one of them. */
const writing = (page: Page, o: { wait?: number; refuse?: "from" | "to" }) =>
  page.evaluate(({ wait = 0, refuse }) => {
    const { backend } = (window as unknown as Win).hankomail;
    const real = backend.setSetting;
    backend.setSetting = async (...a: unknown[]) => {
      if (a[0] !== "files_older" && wait) await new Promise((r) => setTimeout(r, wait));
      if (a[0] === `files_older_${refuse}`) {
        (window as unknown as Win).calls.push(["refused", a]);
        throw new Error("The disk is full.");
      }
      return real(...a);
    };
  }, o);
const switchedOn = async (page: Page) => (await calls(page)).some(([, [key]]) => key === "files_older");

test("older files: the dates can be set first, which switches nothing on", async ({ page }) => {
  await storage(page);
  await day(page, "From").fill("2024-01-01");
  await day(page, "To").fill("2024-12-31");
  await expect.poll(() => days(page)).toEqual(["2024-01-01", "2024-12-31"]);
  await expect(toggle(page)).not.toBeChecked();
  expect(await switchedOn(page)).toBe(false);
});

test("older files: pressed twice while a date is refused, it stays off", async ({ page }) => {
  await storage(page);
  await writing(page, { refuse: "to", wait: 300 });
  await day(page, "To").fill("2024-12-31");
  await toggle(page).evaluate((el) => ((el as HTMLElement).click(), (el as HTMLElement).click()));
  await expect(page.getByText("The disk is full.")).toBeVisible();
  await settle(page);
  await expect(toggle(page)).not.toBeChecked();
  expect(await switchedOn(page)).toBe(false);
});

test("older files: a date still waiting is stored before the switch goes on", async ({ page }) => {
  await storage(page);
  await writing(page, { wait: 300 });
  await day(page, "From").fill("2024-01-01");
  await day(page, "To").fill("2024-12-31");
  await toggle(page).click();
  await expect(toggle(page)).toBeChecked();
  expect(await calls(page)).toEqual([["setSetting", ["files_older_from", "2024-01-01"]], ["setSetting", ["files_older_to", "2024-12-31"]], ["setSetting", ["files_older", "on"]]]);
});

test("older files: the switch stays off while From is later than To", async ({ page }) => {
  await storage(page);
  await day(page, "To").fill("2024-12-31");
  await day(page, "From").fill("2025-06-01");
  await toggle(page).click();
  await expect(day(page, "From")).toHaveAccessibleDescription("From is later than To. This date is not used.");
  await settle(page);
  await expect(toggle(page)).not.toBeChecked();
  expect(await switchedOn(page)).toBe(false);
  await day(page, "From").fill("2024-06-01");
  await toggle(page).click();
  await expect(toggle(page)).toBeChecked();
  expect(await days(page)).toEqual(["2024-06-01", "2024-12-31"]);
});

test("older files: the switch stays off while a date is not finished, and the field says so", async ({ page }) => {
  await storage(page);
  await day(page, "From").focus();
  await page.keyboard.type("01");
  // Pressed without leaving the field first, as a screen reader does.
  await toggle(page).evaluate((el) => (el as HTMLElement).click());
  await expect(day(page, "From")).toHaveAccessibleDescription("This date is not complete, so it is not used. Finish it or clear it.");
  await settle(page);
  await expect(toggle(page)).not.toBeChecked();
  await unchanged(page);
  // Typed away again, there is no limit and nothing in the way.
  await day(page, "From").press("ArrowLeft"); // from the day, back to the month
  await page.keyboard.press("Backspace");
  await toggle(page).click();
  await expect(toggle(page)).toBeChecked();
  expect(await calls(page)).toEqual([["setSetting", ["files_older", "on"]]]);
});

for (const slow of [true, false])
  test(`older files: a date that is refused ${slow ? "while the switch waits for it" : "before the switch is let go"} does not switch on`, async ({ page }) => {
    await storage(page);
    await writing(page, { refuse: "from", wait: slow ? 300 : 0 });
    await day(page, "From").fill("2024-01-01");
    await toggle(page).hover();
    await page.mouse.down();
    if (!slow) await expect(day(page, "From")).toHaveValue("");
    await page.mouse.up();
    await expect(page.getByText("The disk is full.")).toBeVisible();
    await expect(day(page, "From")).toHaveValue("");
    await expect(day(page, "From")).toHaveAccessibleDescription("This change could not be stored.");
    await settle(page);
    await expect(toggle(page)).not.toBeChecked();
    expect(await switchedOn(page)).toBe(false);
    // Pressed again, with the stored dates in sight, it goes on.
    await toggle(page).click();
    await expect(toggle(page)).toBeChecked();
  });

test("older files: after a refused date the other one is not stored either, and both show what is stored", async ({ page }) => {
  await storage(page);
  await day(page, "From").fill("2024-01-01");
  await day(page, "To").fill("2024-12-31");
  await toggle(page).click();
  await expect(toggle(page)).toBeChecked();
  await writing(page, { refuse: "from" });
  // From is kept back until To is changed too: then From, which makes the range smaller, goes first.
  await day(page, "From").fill("2025-06-01");
  await day(page, "To").fill("2025-12-31");
  await expect(day(page, "From")).toHaveValue("2024-01-01");
  await expect(day(page, "To")).toHaveValue("2024-12-31");
  await settle(page);
  expect(await days(page)).toEqual(["2024-01-01", "2024-12-31"]);
  expect((await calls(page)).slice(3)).toEqual([["refused", ["files_older_from", "2025-06-01"]]]);
});

test("older files: of two dates kept back, the one that makes the range smaller is stored first", async ({ page }) => {
  await storage(page);
  await day(page, "From").fill("2024-01-01");
  await day(page, "To").fill("2024-12-31");
  await expect.poll(() => days(page)).toEqual(["2024-01-01", "2024-12-31"]);
  await day(page, "From").focus();
  await page.keyboard.press("Backspace"); // not finished
  await day(page, "To").fill("2030-12-31");
  await settle(page);
  expect(await days(page)).toEqual(["2024-01-01", "2024-12-31"]);
  await day(page, "From").fill("2030-01-01");
  await expect.poll(() => days(page)).toEqual(["2030-01-01", "2030-12-31"]);
  expect((await calls(page)).slice(2)).toEqual([["setSetting", ["files_older_from", "2030-01-01"]], ["setSetting", ["files_older_to", "2030-12-31"]]]);
});
