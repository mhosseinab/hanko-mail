/** True when the letters of `query` appear in `name` in order, ignoring case ("rcp" finds "Receipts"). */
export function fuzzy(query: string, name: string): boolean {
  const q = query.trim().toLowerCase();
  const n = name.toLowerCase();
  let at = 0;
  for (const ch of q) {
    if (ch === " ") continue;
    at = n.indexOf(ch, at);
    if (at < 0) return false;
    at++;
  }
  return true;
}
