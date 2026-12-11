// R0-4 AC1: every colour (both modes), radius and text style of tokens.css equals Figma's.
import { describe, expect, it } from "vitest";

// Read from disk: Vitest turns CSS imports into empty modules. (No @types/node here, hence the cast.)
const fs = "node:fs";
const { readFileSync } = (await import(/* @vite-ignore */ fs)) as { readFileSync(path: string, enc: string): string };
const css = readFileSync("src/design/tokens.css", "utf8");
import figma from "../../design/figma/variables.json";

const block = (start: string) => {
  const i = css.indexOf(start);
  return css.slice(i, css.indexOf("}", i));
};
const value = (text: string, name: string) => text.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1].trim();
const px = (rem: string | undefined) => (rem ? parseFloat(rem) * 16 : NaN);

describe("tokens.css", () => {
  const light = block("@theme");
  const darkMedia = block(':root:not([data-theme="light"])');
  const darkAttr = block(':root[data-theme="dark"]');

  it.each(figma.colors)("$css equals Figma in light and dark", (c) => {
    expect(value(light, c.css)).toBe(c.light);
    expect(value(darkMedia, c.css)).toBe(c.dark);
    expect(value(darkAttr, c.css)).toBe(c.dark);
  });

  it("has the radius scale", () => {
    const ours = [1, 2, 3, 4, 5, 6].map((i) => value(light, `--radius-${i}`)).concat(value(light, "--radius-pill"));
    expect(ours).toEqual(figma.radius.map((r) => `${r}px`));
  });

  it.each(figma.text)("text style $name equals Figma", (t) => {
    expect(px(value(light, `--text-${t.name}`))).toBe(t.size);
    expect(px(value(light, `--text-${t.name}--line-height`))).toBe(t.lineHeight);
    expect(value(light, `--text-${t.name}--font-weight`)).toBe(String(t.weight));
  });

  it("holds exactly the 21 colours of Figma plus the ones marked as not in Figma", () => {
    const names = [...light.matchAll(/(--color-[\w-]+):/g)].map((m) => m[1]);
    expect(names.sort()).toEqual([...figma.colors.map((c) => c.css), "--color-highlight", "--color-focus", "--color-scrim", "--color-shade", "--color-sheet", "--color-sheet-ink", "--color-sheet-link", "--color-sheet-line", "--color-sheet-ground", "--color-sheet-secondary", "--color-sheet-muted"].sort());
  });
});
