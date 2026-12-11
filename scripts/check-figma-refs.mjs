#!/usr/bin/env node
// Checks design/figma/ against the plan and the task list (task R0-2, AC1 to AC4).
// No dependency beyond Node: PNG sizes are read from the IHDR chunk.
import { readFileSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const DIR = join(ROOT, "design/figma");
const tasks = readFileSync(join(ROOT, "docs/plans/redesign-tasks.md"), "utf8");
const plan = readFileSync(join(ROOT, "docs/plans/redesign-plan.md"), "utf8");
let failed = 0;
const fail = (m) => { console.log(`FAIL ${m}`); failed++; };

// The screen table of redesign-tasks.md: name, frame, size.
const table = tasks.slice(tasks.indexOf("**Screen names.**"), tasks.indexOf("## Phase 0"));
const screens = [];
for (const row of table.split("\n").filter((r) => r.startsWith("| `"))) {
  const cells = row.split("|").slice(1, -1).map((c) => c.trim());
  for (let i = 0; i + 2 < cells.length; i += 4) {
    const names = [...cells[i].matchAll(/`([a-z-]+)`/g)].map((m) => m[1]);
    const size = cells[i + 2].match(/(\d+)×(\d+)/);
    for (const name of names) screens.push({ name, w: size ? +size[1] : null, h: size ? +size[2] : null });
  }
}

const pngSize = (f) => { const b = readFileSync(f); return [b.readUInt32BE(16), b.readUInt32BE(20)]; };

// AC1 and AC2
const ids = new Set();
for (const s of screens) {
  const png = join(DIR, `${s.name}.png`), json = join(DIR, `${s.name}.json`);
  if (!existsSync(png)) { fail(`${s.name}.png missing`); continue; }
  if (!existsSync(json)) { fail(`${s.name}.json missing`); continue; }
  const data = JSON.parse(readFileSync(json, "utf8"));
  data.nodes.forEach((n) => ids.add(n.id));
  const [w, h] = pngSize(png);
  if (s.w && (w !== s.w || h !== s.h)) fail(`${s.name}.png is ${w}×${h}, table says ${s.w}×${s.h}`);
  if (data.darkFrame) {
    const dark = join(DIR, `${s.name}-dark.png`);
    if (!existsSync(dark)) fail(`${s.name}-dark.png missing`);
    else { const [dw, dh] = pngSize(dark); if (dw !== w || dh !== h) fail(`${s.name}-dark.png is ${dw}×${dh}`); }
  }
}
console.log(`AC1/AC2: ${screens.length} screens checked`);

// AC3: every node id of plan sections 6 and 7 is in some json, or listed as not read.
const sections = plan.slice(plan.indexOf("## 6. Shared regions"), plan.indexOf("## 8. State"));
const planIds = new Set([...sections.matchAll(/`(\d+:\d+)`/g)].map((m) => m[1]));
const notRead = JSON.parse(readFileSync(join(DIR, "not-read.json"), "utf8"));
const frames = new Set(screens.map((s) => JSON.parse(readFileSync(join(DIR, `${s.name}.json`), "utf8"))).flatMap((d) => [d.frame, d.darkFrame]));
let unaccounted = 0;
for (const id of planIds) {
  if (ids.has(id) || frames.has(id) || notRead[id]) continue;
  fail(`node ${id} of the plan is in no json and not in not-read.json`);
  unaccounted++;
}
console.log(`AC3: ${planIds.size} plan ids, ${Object.keys(notRead).length} listed as not read, ${unaccounted} unaccounted`);

// AC4: variables.json equals the token table of plan section 4.
const vars = JSON.parse(readFileSync(join(DIR, "variables.json"), "utf8"));
const rows = [...plan.matchAll(/^\| `(color\/[^`]+)` \| `(--[^`]+)` \| `[^`]+` \| `(#[0-9a-f]{6})` \| `(#[0-9a-f]{6})` \|/gm)];
if (rows.length !== 21) fail(`plan table has ${rows.length} colour rows, expected 21`);
for (const [, figma, css, light, dark] of rows) {
  const v = vars.colors.find((c) => c.figma === figma);
  if (!v) fail(`${figma} missing from variables.json`);
  else if (v.css !== css || v.light !== light || v.dark !== dark) fail(`${figma}: plan ${css} ${light} ${dark}, figma ${v.css} ${v.light} ${v.dark}`);
}
if (vars.colors.length !== 21) fail(`variables.json has ${vars.colors.length} colours`);
if (vars.radius.join() !== "4,6,8,12,16,24,999") fail("radius scale differs from plan");
if (vars.space.join() !== "4,8,12,16,20,24,32,40,48") fail("spacing differs from plan");
const type = [...plan.matchAll(/`(\w+)` (\d+)\/(\d+)( semibold| medium)?/g)].map((m) => ({ name: m[1], size: +m[2], lh: +m[3], weight: m[4] === " semibold" ? 600 : m[4] === " medium" ? 500 : 400 }));
if (type.length !== 10) fail(`plan lists ${type.length} text styles`);
for (const t of type) {
  const v = vars.text.find((x) => x.name === t.name);
  if (!v || v.size !== t.size || v.lineHeight !== t.lh || v.weight !== t.weight) fail(`text style ${t.name} differs`);
}
console.log(`AC4: ${rows.length} colours, ${type.length} text styles compared`);
console.log(failed ? `figma refs: ${failed} failure(s)` : "figma refs: ok");
process.exit(failed ? 1 : 0);
