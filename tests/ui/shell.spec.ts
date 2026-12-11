// R2-1 AC2 and AC3: the shell at every width, and the search shortcuts.
import { test, expect } from "@playwright/test";

test("shell: from 360 to 2560 wide, no horizontal scroll and no overlapping panes", async ({ page }) => {
  await page.goto("/?screen=shell&theme=light");
  for (const width of [360, 480, 699, 700, 900, 1099, 1100, 1440, 1920, 2560]) {
    await page.setViewportSize({ width, height: 800 });
    const measure = () => page.evaluate(() => {
      const el = document.scrollingElement!;
      const panes = [...document.querySelectorAll("section[aria-label]")].filter((s) => ["Folders", "Messages", "Ask Hanko"].includes(s.getAttribute("aria-label")!) || s.parentElement?.classList.contains("flex-1"));
      const boxes = panes.map((p) => p.getBoundingClientRect());
      const overlap = boxes.some((a, i) => boxes.some((b, j) => j > i && a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5));
      return { scroll: el.scrollWidth - innerWidth, header: document.querySelector("header")!.scrollWidth - innerWidth, overlap };
    });
    await expect.poll(measure, { message: `at ${width}` }).toEqual({ scroll: 0, header: 0, overlap: false });
  }
});

test("shell: / and ctrl-k focus the search field", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/?screen=shell&theme=light");
  const field = page.getByRole("searchbox", { name: "Search mail or ask a question" });
  await page.locator("body").click();
  await page.keyboard.press("/");
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("");
  await page.locator("body").click({ position: { x: 700, y: 500 } });
  await expect(field).not.toBeFocused();
  await page.keyboard.press("Control+k");
  await expect(field).toBeFocused();
});
