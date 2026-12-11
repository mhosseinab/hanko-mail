# Exporting the Figma references (read-only)

Nothing here writes to the Figma file. Steps used on 2026-12-10 (task R0-2):

1. `create_session` with file key `bsfg3qgFBQND8NlUaHwe8k`.
2. Variables: a read-only `use_figma` script listing
   `figma.variables.getLocalVariableCollectionsAsync()` with each variable's
   `valuesByMode` (aliases resolved by hand through "HankoMail · Primitives"),
   and `figma.getLocalTextStylesAsync()`. Written to `design/figma/variables.json`.
3. Node boxes: the `use_figma` script below. `FRAMES` maps each frame id of the
   screen table in `docs/plans/redesign-tasks.md` to its screen name; `IDS` is
   every `` `n:m` `` id in sections 6 and 7 of `docs/plans/redesign-plan.md`. It
   returns frames, nodes and missing ids; the nodes were turned into
   `design/figma/<screen>.json`.
4. Pictures: `get_screenshot` per frame with `maxDimension` equal to the frame's
   longer side, downloaded with `curl` straight after (the URLs expire). For
   overlays with a shadow, request the reported `original_width` and crop the
   frame at (24, 16).
5. Run `node scripts/check-figma-refs.mjs`.

```js
const FRAMES = {"7:147": "inbox", "29:2708": "settings-notifications", "7:546": "ask", "29:2930": "settings-storage", "10:487": "compose", "29:3168": "settings-about", "10:884": "rewrite", "31:2857": "settings-ai-connection", "18:2161": "rewrite-applied", "14:1805": "setup", "11:935": "search", "33:3066": "setup-imap", "11:1232": "bulk", "33:3263": "warnings", "13:1308": "settings-ai", "41:3456": "outbox", "13:1537": "settings-ai-privacy", "41:3818": "newsletter", "14:1537": "settings-ai-memory", "14:1891": "ai-request", "26:1937": "settings-accounts", "31:3122": "snooze", "28:2088": "settings-signatures", "31:3173": "move", "28:2359": "settings-mail", "31:3253": "notices", "28:2605": "settings-appearance", "41:4093": "source", "29:2410": "settings-rules", "41:4121": "labels", "41:4201": "whats-new", "49:4362": "shortcuts", "16:2031": "states", "33:4119": "header-mac", "33:4147": "header-windows", "33:4178": "header-linux", "3:3": "gallery", "15:1720": "narrow-inbox", "15:1818": "narrow-read", "15:1899": "narrow-ask", "15:1962": "narrow-compose", "43:4423": "narrow-outbox", "43:4537": "narrow-newsletter", "43:4613": "narrow-source", "43:4643": "narrow-labels", "43:4720": "narrow-whats-new"};
const IDS = [/* every id of plan sections 6 and 7 */];
const varName = async (b) => { if (!b) return null; const v = await figma.variables.getVariableByIdAsync(b.id); return v ? v.name : b.id; };
const paintVar = async (paints) => { if (!Array.isArray(paints)) return null; const p = paints.find(p => p.visible !== false); if (!p) return null; return (await varName(p.boundVariables && p.boundVariables.color)) || (p.type === 'SOLID' ? '#' + [p.color.r, p.color.g, p.color.b].map(v => Math.round(v * 255).toString(16).padStart(2, '0')).join('') : p.type); };
const frames = {};
for (const id of Object.keys(FRAMES)) { const f = await figma.getNodeByIdAsync(id); frames[id] = f ? { name: f.name, type: f.type, w: f.width, h: f.height } : null; }
const nodes = [], missing = [];
for (const id of IDS) {
  if (FRAMES[id]) continue;
  const n = await figma.getNodeByIdAsync(id);
  if (!n || !n.absoluteBoundingBox) { missing.push(id); continue; }
  let a = n.parent; while (a && !FRAMES[a.id]) a = a.parent;
  if (!a) { nodes.push({ id, name: n.name, screen: null }); continue; }
  const fb = a.type === 'PAGE' ? { x: 0, y: 0 } : a.absoluteBoundingBox, b = n.absoluteBoundingBox;
  const o = { id, screen: FRAMES[a.id], name: n.name, type: n.type, x: Math.round(b.x - fb.x), y: Math.round(b.y - fb.y), width: Math.round(b.width), height: Math.round(b.height), component: n.type === 'INSTANCE' ? ((await n.getMainComponentAsync()) || {}).name || null : null };
  if (n.type === 'TEXT') { const st = typeof n.textStyleId === 'string' && n.textStyleId ? await figma.getStyleByIdAsync(n.textStyleId) : null; o.textStyle = st ? st.name : null; o.fill = await paintVar(n.fills); }
  else if ('fills' in n) { o.fill = await paintVar(n.fills); o.stroke = await paintVar(n.strokes); o.radius = typeof n.cornerRadius === 'number' ? n.cornerRadius : null; }
  nodes.push(o);
}
return { frames, nodes, missing };```
