// The geometry and style checks of docs/plans/redesign-plan.md, section 3.
// Each takes the page and a screen's reference json and returns failures, one
// line each, naming the node, its name, the expected and the actual value.
import { readFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";

export const FIGMA = join(process.cwd(), "design/figma");
export const TOLERANCE = 2;

export interface RefNode {
  id: string;
  name: string;
  type: string;
  x: number;
  y: number;
  width: number;
  height: number;
  component: string | null;
  textStyle?: string | null;
  fill?: string | null;
  stroke?: string | null;
  radius?: number | "mixed" | null;
  /** The node keeps the Light variable mode inside the dark frame (formatted mail's sheet). */
  modeInDark?: "light";
}

export interface Ref {
  screen: string;
  frame: string;
  darkFrame: string | null;
  width: number | null;
  height: number | null;
  nodes: RefNode[];
}

interface Variables {
  colors: { figma: string; css: string; light: string; dark: string }[];
  text: { name: string; size: number; lineHeight: number; weight: number }[];
}

export const readRef = (name: string): Ref => JSON.parse(readFileSync(join(FIGMA, `${name}.json`), "utf8"));
export const hasPng = (name: string) => existsSync(join(FIGMA, `${name}.png`));
const variables: Variables = JSON.parse(readFileSync(join(FIGMA, "variables.json"), "utf8"));

/** "#256ef3" → "rgb(37, 110, 243)", as getComputedStyle reports it. */
export function rgb(hex: string): string {
  const n = parseInt(hex.slice(1, 7), 16);
  return `rgb(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255})`;
}

/** The colour a Figma variable ("bg/surface") or hex stands for in a theme, as rgb(). */
export function colourOf(token: string, theme: "light" | "dark"): string | null {
  if (token.startsWith("#")) return rgb(token);
  const c = variables.colors.find((v) => v.figma === `color/${token}`);
  return c ? rgb(c[theme]) : null;
}

type Box = { x: number; y: number; width: number; height: number };
type Styles = { color: string; background: string; border: string; radius: string; size: string; weight: string; lineHeight: string };

async function measure(page: Page, ids: string[]) {
  return page.evaluate((ids) => {
    const out: Record<string, { box: Box; styles: Styles } | null> = {};
    for (const id of ids) {
      const el = document.querySelector(`[data-node="${id}"]`);
      if (!el) { out[id] = null; continue; }
      const r = el.getBoundingClientRect();
      const s = getComputedStyle(el);
      out[id] = {
        box: { x: r.x + scrollX, y: r.y + scrollY, width: r.width, height: r.height },
        styles: { color: s.color, background: s.backgroundColor, border: s.borderTopColor, radius: s.borderTopLeftRadius, size: s.fontSize, weight: s.fontWeight, lineHeight: s.lineHeight },
      };
    }
    return out;
  }, ids);
}

const label = (n: RefNode) => `${n.id} "${n.name}"`;

export async function checkGeometry(page: Page, nodes: RefNode[]): Promise<string[]> {
  const got = await measure(page, nodes.map((n) => n.id));
  const fails: string[] = [];
  for (const n of nodes) {
    const m = got[n.id];
    if (!m) { fails.push(`${label(n)}: no element with data-node`); continue; }
    for (const k of ["x", "y", "width", "height"] as const) {
      const actual = Math.round(m.box[k] * 10) / 10;
      if (Math.abs(actual - n[k]) > TOLERANCE) fails.push(`${label(n)}: ${k} expected ${n[k]}, actual ${actual}`);
    }
  }
  return fails;
}

export async function checkStyle(page: Page, nodes: RefNode[], theme: "light" | "dark"): Promise<string[]> {
  const got = await measure(page, nodes.map((n) => n.id));
  const fails: string[] = [];
  const eq = (n: RefNode, what: string, expected: string | null, actual: string) => {
    if (expected !== null && expected !== actual) fails.push(`${label(n)}: ${what} expected ${expected}, actual ${actual}`);
  };
  const outer = theme;
  for (const n of nodes) {
    const m = got[n.id];
    if (!m) continue; // reported by the geometry check
    const theme = n.modeInDark === "light" ? "light" : outer;
    if (n.type === "TEXT") {
      if (n.fill) eq(n, "color", colourOf(n.fill, theme), m.styles.color);
      const t = n.textStyle ? variables.text.find((v) => v.name === n.textStyle) : null;
      if (t) {
        eq(n, "font-size", `${t.size}px`, m.styles.size);
        eq(n, "font-weight", String(t.weight), m.styles.weight);
        eq(n, "line-height", `${t.lineHeight}px`, m.styles.lineHeight);
      }
    } else {
      if (n.fill) eq(n, "background", colourOf(n.fill, theme), m.styles.background);
      if (n.stroke) eq(n, "border colour", colourOf(n.stroke, theme), m.styles.border);
      if (typeof n.radius === "number" && n.radius > 0) eq(n, "radius", `${Math.min(n.radius, 9999)}px`, m.styles.radius);
    }
  }
  return fails;
}
