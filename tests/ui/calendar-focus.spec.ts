// S8 (R-25): keyboard focus draws its ring. Tailwind v4's `outline-none` sets the outline style to
// none, which a focus-visible outline width alone does not undo; the shared focus classes must set it.
// Runs in two time zones (tz-berlin, tz-la), as every calendar spec.
import { test, expect, type Page } from "@playwright/test";

test.use({ locale: "en-GB" });

/** Presses Tab until focus lands on an element `inside` (a CSS selector) holds, then returns how it draws. */
async function tabInto(page: Page, inside: string) {
  for (let i = 0; i < 80; i++) {
    await page.keyboard.press("Tab");
    const found = await page.evaluate((inside) => {
      const el = document.activeElement as HTMLElement | null;
      if (!el || !el.closest(inside)) return null;
      const style = getComputedStyle(el);
      return { name: el.getAttribute("aria-label") || el.textContent, visible: el.matches(":focus-visible"), style: style.outlineStyle, width: style.outlineWidth, offset: style.outlineOffset };
    }, inside);
    if (found) return found;
  }
  throw new Error(`Tab never reached ${inside}`);
}

test("focus: a mail list control reached by Tab shows its outline", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=inbox&theme=light");
  await expect(page.getByRole("region", { name: "Messages" })).toBeVisible();
  const focus = await tabInto(page, "[aria-label=Messages] button");
  expect(focus.visible).toBe(true);
  expect(focus.style).not.toBe("none");
  expect(focus.width).toBe("2px");
  expect(focus.offset).toBe("2px");
});

test("focus: a calendar block and a month chip reached by Tab show their outline", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  await page.goto("/?screen=calendar-week&theme=light");
  await expect(page.getByRole("region", { name: "Week view", exact: true })).toBeVisible();
  const block = await tabInto(page, "[data-testid=time-grid-scroll]");
  expect(block.visible).toBe(true);
  expect(block.style).not.toBe("none");
  expect(block.width).toBe("2px");
  expect(block.offset).toBe("2px");

  await page.goto("/?screen=calendar-month&theme=light");
  await expect(page.getByRole("region", { name: "Month view", exact: true })).toBeVisible();
  const chip = await tabInto(page, "[role=gridcell] button[aria-pressed]");
  expect(chip.visible).toBe(true);
  expect(chip.style).not.toBe("none");
  expect(chip.width).toBe("2px");
  expect(chip.offset).toBe("2px");
});

/** No box-shadow with a visible spread: the selected ring is not drawn. */
const noRing = (shadow: string) => shadow === "none" || !/[1-9]\d*(\.\d+)?px/.test(shadow);

test("focus: a selected block or chip with keyboard focus draws one ring, the focus outline", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 960 });
  for (const [screen, inside] of [["calendar-week", "[data-testid=time-grid-scroll]"], ["calendar-month", "[role=gridcell] button[aria-pressed]"]]) {
    await page.goto(`/?screen=${screen}&theme=light`);
    await expect(page.getByRole("navigation", { name: "Calendars" })).toBeVisible();
    await tabInto(page, inside);
    await page.keyboard.press("Enter");
    const drawn = await page.evaluate(() => {
      const el = document.activeElement as HTMLElement;
      const s = getComputedStyle(el);
      return { pressed: el.getAttribute("aria-pressed"), visible: el.matches(":focus-visible"), outline: s.outlineStyle, shadow: s.boxShadow };
    });
    expect(drawn.pressed).toBe("true");
    expect(drawn.visible).toBe(true);
    expect(drawn.outline).toBe("solid");
    expect(noRing(drawn.shadow)).toBe(true);
  }
});
