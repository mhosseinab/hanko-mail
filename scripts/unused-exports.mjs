// Lists every export under src/ that no other file imports (R6-5 AC3). Exit 1 when there is one.
// A name is counted as used when another file imports it by name, or re-exports it, or imports the
// module with `import * as`. Tests count as users. Generated files are skipped.
// Usage: node scripts/unused-exports.mjs
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative, dirname, resolve } from "node:path";

const ROOT = resolve(dirname(new URL(import.meta.url).pathname), "..");
const SKIP = new Set(["src/backend/generated.ts", "src/vite-env.d.ts"]);
const files = [];
(function walk(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p);
    else if (/\.(ts|tsx)$/.test(name)) files.push(relative(ROOT, p));
  }
})(join(ROOT, "src"));
for (const extra of ["tests", "scripts"]) {
  try {
    (function walk(dir) {
      for (const name of readdirSync(dir)) {
        const p = join(dir, name);
        if (statSync(p).isDirectory()) walk(p);
        else if (/\.(ts|tsx|mjs)$/.test(name)) files.push(relative(ROOT, p));
      }
    })(join(ROOT, extra));
  } catch {}
}
const text = Object.fromEntries(files.map((f) => [f, readFileSync(join(ROOT, f), "utf8")]));
const resolveFrom = (from, spec) => {
  if (!spec.startsWith(".")) return null;
  const base = relative(ROOT, resolve(ROOT, dirname(from), spec));
  return [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`].find((c) => c in text) ?? null;
};
// Who uses what: module → names imported from it ("*" for all).
const used = {};
const use = (mod, name) => ((used[mod] ??= new Set()).add(name));
for (const [f, src] of Object.entries(text)) {
  for (const m of src.matchAll(/(?:import|export)\s+(type\s+)?([\s\S]*?)\s+from\s+["']([^"']+)["']/g)) {
    const mod = resolveFrom(f, m[3]);
    if (!mod) continue;
    const what = m[2];
    if (/\*/.test(what)) use(mod, "*");
    const braces = what.match(/\{([\s\S]*)\}/);
    if (braces) for (const part of braces[1].split(",")) { const name = part.trim().replace(/^type\s+/, "").split(/\s+as\s+/)[0].trim(); if (name) use(mod, name); }
    const def = what.replace(/\{[\s\S]*\}/, "").replace(/,/g, " ").trim().replace(/^type\s+/, "");
    if (def && !def.startsWith("*")) use(mod, "default");
  }
  for (const m of src.matchAll(/import\(\s*["']([^"']+)["']\s*\)/g)) { const mod = resolveFrom(f, m[1]); if (mod) use(mod, "*"); }
}
const unused = [];
for (const [f, src] of Object.entries(text)) {
  if (!f.startsWith("src/") || SKIP.has(f) || /\.test\.tsx?$/.test(f) || f === "src/main.tsx") continue;
  const names = [...src.matchAll(/^export\s+(?:declare\s+)?(?:default\s+)?(?:async\s+)?(?:function\*?|const|let|class|interface|type|enum)\s+([A-Za-z_$][\w$]*)/gm)].map((m) => m[1]);
  for (const m of src.matchAll(/^export\s+(?:type\s+)?\{([^}]*)\}(?!\s*from)/gm)) for (const p of m[1].split(",")) { const n = p.trim().split(/\s+as\s+/).pop(); if (n) names.push(n); }
  if (/^export\s+default\b/m.test(src)) names.push("default");
  for (const n of new Set(names)) if (!used[f]?.has(n) && !used[f]?.has("*")) unused.push(`${f}: ${n}`);
}
for (const u of unused) console.log(u);
console.log(unused.length ? `unused-exports: ${unused.length} export(s) nothing imports` : "unused-exports: ok");
process.exit(unused.length ? 1 : 0);
