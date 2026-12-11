// R0-3 AC1: the checks pass on an exact copy of three inbox nodes and fail,
// naming the node, when one of them is 3 px off.
import { test, expect } from "@playwright/test";
import { checkGeometry, checkStyle, colourOf, readRef } from "./checks";

const ref = readRef("inbox");
const nodes = ["7:161", "7:187", "7:327"].map((id) => ref.nodes.find((n) => n.id === id)!);
const sizes: Record<string, [number, number, number]> = { ui: [14, 20, 400], small: [12, 18, 400] };

function html(shift = 0) {
  return nodes
    .map((n, i) => {
      const t = n.textStyle ? sizes[n.textStyle] : null;
      const style = [
        `position:absolute;left:${n.x + (i === 0 ? shift : 0)}px;top:${n.y}px;width:${n.width}px;height:${n.height}px;margin:0`,
        n.type === "TEXT" && n.fill ? `color:${colourOf(n.fill, "light")}` : n.fill ? `background:${colourOf(n.fill, "light")}` : "",
        typeof n.radius === "number" ? `border-radius:${n.radius}px` : "",
        t ? `font-size:${t[0]}px;line-height:${t[1]}px;font-weight:${t[2]}` : "",
      ].join(";");
      return `<div data-node="${n.id}" style="${style}">${n.name}</div>`;
    })
    .join("");
}

test("harness: an exact copy passes", async ({ page }) => {
  await page.setContent(`<body style="margin:0">${html()}</body>`);
  expect(await checkGeometry(page, nodes)).toEqual([]);
  expect(await checkStyle(page, nodes, "light")).toEqual([]);
});

test("harness: a node moved by 3 px fails and is named", async ({ page }) => {
  await page.setContent(`<body style="margin:0">${html(3)}</body>`);
  const fails = await checkGeometry(page, nodes);
  expect(fails).toEqual([`7:161 "Search mail": x expected 220, actual 223`]);
});

test("harness: screen mode runs on the sample backend with a fixed clock", async ({ page }) => {
  const outside: string[] = [];
  page.on("request", (r) => { if (!r.url().startsWith("http://localhost:1420") && !r.url().startsWith("data:")) outside.push(r.url()); });
  await page.goto("/?screen=inbox&theme=dark");
  await expect(page.locator("html")).toHaveAttribute("data-backend", "sample");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  expect(await page.evaluate(() => new Date().toISOString())).toBe(await page.evaluate(() => new Date(2026, 11, 10, 10, 30).toISOString()));
  expect(outside).toEqual([]);
});
