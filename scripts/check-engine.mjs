#!/usr/bin/env node
// The size limits of src-tauri/CLAUDE.md, as a script. No dependency beyond Node.
//   - a file's lines before its first top-level #[cfg(test)]: at most 400;
//   - lib.rs: at most 150 lines;
//   - a fn body (the lines between its braces): at most 60;
//   - a #[tauri::command] body: at most 25.
// Functions are counted outside #[cfg(test)] items; braces inside strings, characters and
// comments are ignored.
// The violations that existed when the check arrived are in scripts/engine-limits-baseline.txt,
// one `path:item:count` per line. A violation fails only when it is new or has grown.
// Usage: node scripts/check-engine.mjs [--list]   (--list prints every violation in baseline form)
//        node scripts/check-engine.mjs --production FILE...   (used by scripts/check-hosts.sh)
import { readFileSync, readdirSync, statSync, existsSync } from "node:fs";
import { join, relative, dirname, resolve } from "node:path";

const ROOT = resolve(dirname(new URL(import.meta.url).pathname), "..");
const ENGINE = join(ROOT, "src-tauri", "src");
const BASELINE = join(ROOT, "scripts", "engine-limits-baseline.txt");
const LIMITS = { lines: 400, lib: 150, fn: 60, command: 25 };

function rustFiles(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return rustFiles(path);
    return name.endsWith(".rs") ? [path] : [];
  });
}

// The text with comments, strings and character literals blanked out; newlines are kept, so
// offsets and line numbers stay those of the file. With keepStrings, only comments are blanked.
function codeOnly(text, { keepStrings = false } = {}) {
  let out = "";
  let i = 0;
  const blankAll = (s) => s.replace(/[^\n]/g, " ");
  const blank = keepStrings ? (s) => s : blankAll;
  while (i < text.length) {
    const rest = text.slice(i);
    let m;
    if (rest.startsWith("//")) {
      const end = text.indexOf("\n", i);
      const stop = end < 0 ? text.length : end;
      out += blankAll(text.slice(i, stop));
      i = stop;
    } else if (rest.startsWith("/*")) {
      let depth = 0;
      let j = i;
      while (j < text.length) {
        if (text.startsWith("/*", j)) { depth++; j += 2; }
        else if (text.startsWith("*/", j)) { depth--; j += 2; if (depth === 0) break; }
        else j++;
      }
      out += blankAll(text.slice(i, j));
      i = j;
    } else if ((m = /^b?r(#*)"/.exec(rest)) && !/[A-Za-z0-9_]/.test(text[i - 1] ?? "")) {
      const close = '"' + m[1];
      const end = text.indexOf(close, i + m[0].length);
      const stop = end < 0 ? text.length : end + close.length;
      out += blank(text.slice(i, stop));
      i = stop;
    } else if (text[i] === '"') {
      let j = i + 1;
      while (j < text.length && text[j] !== '"') j += text[j] === "\\" ? 2 : 1;
      out += blank(text.slice(i, j + 1));
      i = j + 1;
    } else if ((m = /^'(\\(u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^\\'\n])'/.exec(rest))) {
      out += blank(m[0]);
      i += m[0].length;
    } else {
      out += text[i];
      i++;
    }
  }
  return out;
}

const lineAt = (text, offset) => text.slice(0, offset).split("\n").length;

// The offset of the first `{` or `;` at or after `j` that is outside () and [], so the `;` of
// `[u8; 32]` or `Vec<[u8; 32]>` in a signature does not end it. A `{` inside <> opens a const
// generic block, as in `Foo<{ N; 1 }>`, and is skipped to its `}`. (A `;` ends the item whatever
// the <> depth: a `<` can be a comparison or a shift, and a `;` in a type is inside [] or {}.)
function itemEnd(code, j) {
  for (let depth = 0, angle = 0; j < code.length; j++) {
    const c = code[j];
    if (c === "(" || c === "[") depth++;
    else if (c === ")" || c === "]") depth = Math.max(0, depth - 1);
    else if (c === "<") angle++;
    else if (c === ">" && code[j - 1] !== "-" && code[j - 1] !== "=") angle = Math.max(0, angle - 1);
    else if (c === "{" && angle > 0) j = blockEnd(code, j);
    else if ((c === "{" || c === ";") && depth === 0) break;
  }
  return j;
}

// The offset of the `}` that closes the `{` at `j` (or the end of `code`).
function blockEnd(code, j) {
  for (let depth = 0; j < code.length; j++) {
    if (code[j] === "{") depth++;
    else if (code[j] === "}" && --depth === 0) break;
  }
  return j;
}

// `target` (by default `code`) with every #[cfg(test)] item (a test module, a test-only fn or use)
// blanked out; the items are found in `code`, which must have the same offsets.
function withoutTests(code, target = code) {
  const re = /#\[\s*cfg\s*\(\s*test\s*\)\s*\]/g;
  let out = target;
  let m;
  while ((m = re.exec(code))) {
    let j = itemEnd(code, re.lastIndex);
    if (code[j] === "{") {
      for (let depth = 0; j < code.length; j++) {
        if (code[j] === "{") depth++;
        else if (code[j] === "}" && --depth === 0) break;
      }
    }
    out = out.slice(0, m.index) + out.slice(m.index, j + 1).replace(/[^\n]/g, " ") + out.slice(j + 1);
    re.lastIndex = j + 1;
  }
  return out;
}

// The offset of the first #[cfg(test)] outside any braces (a test module or a test-only item),
// or -1. One inside a fn or an impl, on a statement or a method, does not start the tests.
function firstTopLevelTest(code) {
  const re = /#\[\s*cfg\s*\(\s*test\s*\)\s*\]/g;
  let m;
  while ((m = re.exec(code))) {
    let depth = 0;
    for (let i = 0; i < m.index; i++) depth += code[i] === "{" ? 1 : code[i] === "}" ? -1 : 0;
    if (depth === 0) return m.index;
  }
  return -1;
}

// Every fn with a body in `code`: its name, whether it is a command, and its body's line count.
function functions(code) {
  const found = [];
  const re = /\bfn\s+([A-Za-z_][A-Za-z0-9_]*)/g;
  let m;
  while ((m = re.exec(code))) {
    const j = itemEnd(code, re.lastIndex);
    if (code[j] !== "{") continue; // a declaration without a body
    let depth = 0;
    let k = j;
    for (; k < code.length; k++) {
      if (code[k] === "{") depth++;
      else if (code[k] === "}" && --depth === 0) break;
    }
    const before = code.slice(0, m.index);
    const lastItemEnd = Math.max(before.lastIndexOf("}"), before.lastIndexOf(";"));
    const command = /#\[\s*tauri\s*::\s*command\b/.test(before.slice(lastItemEnd + 1));
    found.push({ name: m[1], command, body: lineAt(code, k) - lineAt(code, j) - 1 });
  }
  return found;
}

function violations() {
  const out = [];
  for (const file of rustFiles(ENGINE).sort()) {
    const path = relative(ROOT, file).split("\\").join("/");
    let text = readFileSync(file, "utf8");
    let code = codeOnly(text);
    // The command list in generate_handler![...] grows with every command, so it counts as one line.
    const list = /generate_handler!\s*\[/.exec(code);
    if (list) {
      const close = code.indexOf("]", list.index);
      const join = (s) => s.slice(0, list.index) + s.slice(list.index, close).replace(/\n/g, " ") + s.slice(close);
      text = join(text);
      code = join(code);
    }
    const testAt = firstTopLevelTest(code);
    const headLines = testAt < 0 ? text.split("\n").length - (text.endsWith("\n") ? 1 : 0) : lineAt(code, testAt) - 1;
    if (headLines > LIMITS.lines) out.push({ path, item: "lines before tests", count: headLines, limit: LIMITS.lines });
    if (path === "src-tauri/src/lib.rs") {
      const total = text.split("\n").length - (text.endsWith("\n") ? 1 : 0);
      if (total > LIMITS.lib) out.push({ path, item: "lib.rs lines", count: total, limit: LIMITS.lib });
    }
    const seen = {};
    for (const fn of functions(withoutTests(code))) {
      seen[fn.name] = (seen[fn.name] ?? 0) + 1;
      const name = seen[fn.name] > 1 ? `${fn.name}#${seen[fn.name]}` : fn.name;
      if (fn.body > LIMITS.fn) out.push({ path, item: `fn ${name}`, count: fn.body, limit: LIMITS.fn });
      if (fn.command && fn.body > LIMITS.command)
        out.push({ path, item: `command ${name}`, count: fn.body, limit: LIMITS.command });
    }
  }
  return out;
}

function baseline() {
  const known = new Map();
  if (!existsSync(BASELINE)) return known;
  for (const raw of readFileSync(BASELINE, "utf8").split("\n")) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    const first = line.indexOf(":");
    const last = line.lastIndexOf(":");
    if (first === last) throw new Error(`engine-limits-baseline.txt: not path:item:count: ${line}`);
    known.set(line.slice(0, last), Number(line.slice(last + 1)));
  }
  return known;
}

// --production FILE...: every line of each file outside comments and #[cfg(test)] items, as
// `file<TAB>line`, with string literals kept (scripts/check-hosts.sh reads the hosts in them).
if (process.argv[2] === "--production") {
  for (const file of process.argv.slice(3)) {
    const text = readFileSync(file, "utf8");
    const code = codeOnly(text);
    const comments = codeOnly(text, { keepStrings: true });
    for (const line of withoutTests(code, comments).split("\n")) if (line.trim()) console.log(`${file}\t${line}`);
  }
  process.exit(0);
}

const found = violations();
if (process.argv.includes("--list")) {
  for (const v of found) console.log(`${v.path}:${v.item}:${v.count}`);
  process.exit(0);
}
const known = baseline();
const failing = found.filter((v) => !(known.get(`${v.path}:${v.item}`) >= v.count));
for (const v of failing) {
  const was = known.get(`${v.path}:${v.item}`);
  const why = was === undefined ? "new violation" : `grew from ${was}`;
  console.log(`${v.path}: ${v.item} is ${v.count} lines (limit ${v.limit}; ${why})`);
}
if (failing.length > 0) {
  console.log(`check-engine: ${failing.length} violation(s) over the baseline`);
  process.exit(1);
}
console.log(`check-engine: ok (${found.length} known violation(s) in the baseline)`);
