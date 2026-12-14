// The six calendar colours (0 blue, 1 green, 2 orange, 3 purple, 4 red, 5 teal), in both themes:
// event text reaches 4.5:1 on its soft ground and on the surface; the solid colour (the tick box,
// an event's edge) reaches 3:1 on the canvas; and no two hues are the same.
import { describe, expect, it } from "vitest";

const fs = "node:fs";
const { readFileSync } = (await import(/* @vite-ignore */ fs)) as { readFileSync(path: string, enc: string): string };
const css = readFileSync("src/design/tokens.css", "utf8");

const block = (start: string) => {
  const i = css.indexOf(start);
  return css.slice(i, css.indexOf("}", i));
};
const themes = { light: block("@theme"), dark: block(':root[data-theme="dark"]'), "dark (system)": block("prefers-color-scheme: dark") };
const colour = (theme: string, name: string) => {
  const m = theme.match(new RegExp(`--color-${name}:\\s*(#[0-9a-f]{6});`, "i"));
  if (!m) throw new Error(`no --color-${name}`);
  return m[1];
};
const channel = (v: number) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const luminance = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => channel(parseInt(hex.slice(i, i + 2), 16) / 255));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a: string, b: string) => {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};
const HUES = [0, 1, 2, 3, 4, 5];

describe("calendar colours", () => {
  for (const [mode, theme] of Object.entries(themes)) {
    it.each(HUES)(`${mode}: calendar %i's text is at least 4.5:1 on its ground and on the surface`, (i) => {
      expect(contrast(colour(theme, `cal-${i}-ink`), colour(theme, `cal-${i}-bg`))).toBeGreaterThanOrEqual(4.5);
      expect(contrast(colour(theme, `cal-${i}-ink`), colour(theme, "surface"))).toBeGreaterThanOrEqual(4.5);
    });
    it.each(HUES)(`${mode}: calendar %i's colour is at least 3:1 on the canvas, and its tick on it 3:1`, (i) => {
      expect(contrast(colour(theme, `cal-${i}`), colour(theme, "canvas"))).toBeGreaterThanOrEqual(3);
      expect(contrast(colour(theme, "on-accent"), colour(theme, `cal-${i}`))).toBeGreaterThanOrEqual(3);
    });
    it(`${mode}: the six colours are six different ones`, () => {
      expect(new Set(HUES.map((i) => colour(theme, `cal-${i}`).toLowerCase())).size).toBe(6);
    });
  }
});
