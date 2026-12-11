// R6-3 AC2: every text colour reaches 4.5:1 on each ground it is drawn on, in both themes.
import { describe, expect, it } from "vitest";

const fs = "node:fs";
const { readFileSync } = (await import(/* @vite-ignore */ fs)) as { readFileSync(path: string, enc: string): string };
const css = readFileSync("src/design/tokens.css", "utf8");

const block = (start: string) => {
  const i = css.indexOf(start);
  return css.slice(i, css.indexOf("}", i));
};
const light = block("@theme");
const dark = block(':root[data-theme="dark"]');
const colour = (theme: string, name: string) => (theme.match(new RegExp(`--color-${name}:\\s*(#[0-9a-f]{6});`, "i")) ?? light.match(new RegExp(`--color-${name}:\\s*(#[0-9a-f]{6});`, "i")))![1];

const channel = (v: number) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const luminance = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => channel(parseInt(hex.slice(i, i + 2), 16) / 255));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a: string, b: string) => {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};

/** Text colour → the grounds the components draw it on (src/ui, src/patterns). */
const USED: Record<string, string[]> = {
  primary: ["canvas", "surface", "subtle", "selected", "soft", "ai"],
  secondary: ["canvas", "surface", "subtle", "selected", "soft", "ai", "warning-bg", "danger-bg"],
  muted: ["canvas", "surface", "subtle"],
  "brand-text": ["surface", "subtle", "selected", "soft", "avatar"],
  "ai-ink": ["ai", "surface"],
  success: ["success-bg", "surface"],
  warning: ["warning-bg", "surface"],
  danger: ["danger-bg", "surface"],
  "on-accent": ["brand"],
};
// Formatted mail's sheet is the same in both themes.
const SHEET: [string, string][] = [["sheet-ink", "sheet"], ["sheet-link", "sheet"], ["sheet-secondary", "sheet"], ["sheet-muted", "sheet-ground"]];

describe("text contrast", () => {
  for (const [mode, theme] of [["light", light], ["dark", dark]] as const) {
    const pairs = Object.entries(USED).flatMap(([text, grounds]) => grounds.map((g) => [text, g] as const));
    it.each(pairs)(`${mode}: %s on %s is at least 4.5:1`, (text, ground) => {
      expect(contrast(colour(theme, text), colour(theme, ground))).toBeGreaterThanOrEqual(4.5);
    });
  }
  it.each(SHEET)("the sheet: %s on %s is at least 4.5:1", (text, ground) => {
    expect(contrast(colour(light, text), colour(light, ground))).toBeGreaterThanOrEqual(4.5);
  });
});
