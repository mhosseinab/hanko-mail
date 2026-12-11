// R1-4 AC2: a 200-character sender and subject stay on one line each, cut with an ellipsis.
import { test, expect } from "@playwright/test";

test("mailrow: long sender and subject are one line each, truncated", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 1000 });
  await page.goto("/?screen=gallery&theme=light");
  const row = page.getByTestId("long-row");
  const lines = await row.evaluate((el) =>
    [...el.querySelectorAll("button span.truncate")].slice(0, 2).map((s) => ({ len: s.textContent!.length, height: s.getBoundingClientRect().height, cut: s.scrollWidth > s.clientWidth })),
  );
  expect(lines).toEqual([{ len: 200, height: 20, cut: true }, { len: 200, height: 20, cut: true }]);
});
