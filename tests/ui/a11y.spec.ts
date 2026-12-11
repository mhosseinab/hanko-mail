// R6-4: every screen — tab reaches only named controls, and axe-core finds no serious issue.
import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const registry = readFileSync(join(process.cwd(), "src/app/screens.ts"), "utf8");
const screens = [...registry.matchAll(/^\s{2}"?([a-z][a-z-]*)"?: \{ task:/gm)].map((m) => m[1]).filter((n) => n !== "gallery");

const nameOfFocus = () => {
  const el = document.activeElement as HTMLElement | null;
  if (!el || el === document.body) return { tag: "body", name: "-" };
  const text = (e: Element | null) => (e?.textContent ?? "").replace(/\s+/g, " ").trim();
  const by = el.getAttribute("aria-labelledby");
  const id = el.id;
  const name =
    el.getAttribute("aria-label")?.trim() ||
    (by ? by.split(/\s+/).map((i) => text(document.getElementById(i))).join(" ").trim() : "") ||
    (id ? text(document.querySelector(`label[for="${CSS.escape(id)}"]`)) : "") ||
    text(el.closest("label")) ||
    el.getAttribute("title")?.trim() ||
    (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement ? el.placeholder : "") ||
    (el.tagName === "IFRAME" ? el.getAttribute("title") ?? "" : text(el));
  return { tag: `${el.tagName.toLowerCase()}${el.getAttribute("role") ? `[role=${el.getAttribute("role")}]` : ""}`, name };
};

for (const name of screens) {
  test(`a11y: ${name}`, async ({ page }) => {
    const file = join(process.cwd(), `design/figma/${name}.json`);
    const ref = (existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : { width: 1440, height: 960 }) as { width?: number; height?: number };
    if (ref.width && ref.height) await page.setViewportSize({ width: ref.width, height: ref.height });
    await page.goto(`/?screen=${name}&theme=light`);
    await expect(page.locator("html")).toHaveAttribute("data-screen", name);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(300);

    const unnamed: string[] = [];
    const seen = new Set<string>();
    for (let i = 0; i < 80; i++) {
      await page.keyboard.press("Tab");
      const f = await page.evaluate(nameOfFocus);
      const key = `${f.tag}:${f.name}`;
      if (!f.name) unnamed.push(f.tag);
      if (seen.has(key) && f.tag !== "body") break; // back to where it started
      seen.add(key);
    }
    expect(unnamed, "focusable elements without an accessible name").toEqual([]);

    // The mail frame runs no scripts (its sandbox), so axe cannot look inside; its content is the sender's.
    const scan = await new AxeBuilder({ page }).exclude("iframe[data-mail-frame]").options({ iframes: false }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"]).analyze();
    const serious = scan.violations.filter((v) => v.impact === "serious" || v.impact === "critical").map((v) => `${v.id}: ${v.nodes.slice(0, 3).map((n) => n.target.join(" ")).join(" | ")}`);
    expect(serious, "axe-core serious issues").toEqual([]);
  });
}
