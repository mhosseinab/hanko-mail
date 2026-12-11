// One test per screen of the design and theme: geometry, style, pixels.
// The screens are the references in design/figma/. Runs on the sample backend only.
import { test, expect } from "@playwright/test";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { FIGMA, checkGeometry, checkStyle, hasPng, readRef } from "./checks";

const names = readdirSync(FIGMA).filter((f) => f.endsWith(".json") && f !== "variables.json").map((f) => f.slice(0, -5));
const registry = readFileSync(join(process.cwd(), "src/app/screens.ts"), "utf8");
const taskOf = (name: string) => registry.match(new RegExp(`^\\s*"?${name}"?: todo\\("(R\\d-\\d)"\\)`, "m"))?.[1];
const registered = (name: string) => new RegExp(`^\\s*"?${name}"?:`, "m").test(registry);

/** The pixel threshold (R6-3): the worst screen's difference, narrow-newsletter light at 2.49 % on
 * 2026-12-11, plus a 0.5-point margin. Lower it when the worst screen improves; never raise it. */
const PIXELS = 0.0299;

for (const name of names) {
  for (const theme of ["light", "dark"] as const) {
    test(`${name} ${theme}`, async ({ page }) => {
      test.skip(!registered(name), `to do: ${name} is not in src/app/screens.ts`);
      const task = taskOf(name);
      test.skip(!!task, `not built yet (${task})`);
      const ref = readRef(name);
      if (ref.width && ref.height) await page.setViewportSize({ width: ref.width, height: ref.height });
      await page.goto(`/?screen=${name}&theme=${theme}`);
      await expect(page.locator("html")).toHaveAttribute("data-backend", "sample");
      await expect(page.locator("html")).toHaveAttribute("data-screen", name);
      // Ask for the font by name: `fonts.ready` alone can resolve before the first text asks for it.
      await page.evaluate(() => document.fonts.load('16px "Inter Variable"').then(() => document.fonts.ready));

      const pending: Record<string, string> = JSON.parse((await page.locator("html").getAttribute("data-pending")) ?? "{}");
      for (const [id, t] of Object.entries(pending)) test.info().annotations.push({ type: "pending", description: `${id} (${t})` });
      const pixelsOnly: Record<string, string> = JSON.parse((await page.locator("html").getAttribute("data-pixels-only")) ?? "{}");
      const removed: Record<string, string> = JSON.parse((await page.locator("html").getAttribute("data-removed")) ?? "{}");
      for (const [id, why] of Object.entries(removed)) test.info().annotations.push({ type: "removed", description: `${id} (${why})` });
      const nodes = ref.nodes.filter((n) => !pending[n.id] && !pixelsOnly[n.id] && !removed[n.id]);
      // The font and the mail frame's height arrive after the first paint, later on a busy machine:
      // measure again until the screen has settled, and fail on what it settles to.
      await expect(async () => {
        const geometry = await checkGeometry(page, nodes);
        const style = await checkStyle(page, nodes, theme);
        expect([...geometry, ...style], "geometry and style").toEqual([]);
      }).toPass({ timeout: 10_000 });

      const png = theme === "dark" ? `${name}-dark.png` : `${name}.png`;
      if (ref.width && Object.keys(pending).length === 0 && Object.keys(removed).length === 0 && hasPng(png.replace(/\.png$/, ""))) await expect(page).toHaveScreenshot(png, { maxDiffPixelRatio: PIXELS });
    });
  }
}
