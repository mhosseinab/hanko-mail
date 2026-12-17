// A mail row keeps its top line on one line, with the name truncating first, and its quick actions
// (Archive, Delete, Snooze, Flag) never sit on top of anything on that line, on hover or on focus.
// Older dates fit the time column ("9 Nov", "3 Dec 2025"), and a snippet stays one line and
// starts with its text.
import { test, expect, type Locator, type Page } from "@playwright/test";

type Box = { x: number; y: number; width: number; height: number; text: string };
const meets = (a: Box, b: Box) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

const main = (row: Locator) => row.locator("button[aria-current], button:not([aria-label])").first();

/** The boxes of the visible things on the row's top line, quick actions left out. */
const topLine = (row: Locator) =>
  main(row).locator(":scope > span:first-child > *").evaluateAll((els) =>
    els.flatMap((e) => {
      const r = e.getBoundingClientRect();
      return r.width && r.height ? [{ x: r.x, y: r.y, width: r.width, height: r.height, text: e.textContent ?? "" }] : [];
    }),
  );

async function noOverlap(page: Page, row: Locator, how: "hover" | "focus") {
  if (how === "hover") await row.hover();
  else {
    await page.mouse.move(0, 0);
    await main(row).focus();
  }
  const archive = row.getByRole("button", { name: "Archive" });
  await expect(archive).toBeVisible();
  const box = await archive.locator("xpath=..").boundingBox();
  const actions = { ...box!, text: "actions" };
  for (const b of await topLine(row)) expect(meets(actions, b), `${how}: "${b.text}" under the quick actions`).toBe(false);
}

async function archiveRow(page: Page, text: string) {
  const list = page.getByRole("region", { name: "Messages" });
  const row = list.locator("div.group").filter({ hasText: text });
  for (let i = 0; i < 40 && !(await row.count()); i++) await list.locator("div.group").last().scrollIntoViewIfNeeded();
  await row.first().scrollIntoViewIfNeeded();
  return row.first();
}

for (const width of [1440, 390]) {
  test(`row top line and snippet stay on one line, clear of the quick actions (${width} wide)`, async ({ page }) => {
    await page.setViewportSize({ width, height: 960 });
    await page.goto("/?theme=light&rows");
    if (width < 700) await page.getByRole("button", { name: /folders|menu/i }).first().click();
    await page.getByRole("button", { name: "Archive", exact: true }).first().click();
    for (const [name, time] of [["service@greenpower.example", "9 Nov"], ["Alexa aus der Beratungsstelle", "22 Jul"], ["Sairam from The Quiet Garden", "3 Dec 2025"]]) {
      const row = await archiveRow(page, name);
      const line = await topLine(row);
      // One line: every item on the top line sits within the 20 px line.
      for (const b of line) expect(b.height, `"${b.text}" wraps`).toBeLessThanOrEqual(20);
      expect(line.map((b) => b.text)).toContain(time);
      const snippet = main(row).locator(":scope > span").last();
      expect((await snippet.boundingBox())!.height, `${name}: snippet wraps`).toBeLessThanOrEqual(18);
      // Invisible padding before a mailing's text is left out, so the text shows, not a lone "…".
      expect(await snippet.textContent()).toMatch(/^[\p{L}\p{N}]/u);
      await noOverlap(page, row, "hover");
      await noOverlap(page, row, "focus");
    }
  });
}
