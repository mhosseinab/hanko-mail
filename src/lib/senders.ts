// Lists of senders kept in a setting (blocked, priority, images): an address, or "@domain"
// for a whole domain and its subdomains. The engine matches the same way (blocked.rs).

export function senderList(json: string | undefined): string[] {
  try {
    const v: unknown = JSON.parse(json ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

export function matchesSender(entries: string[], address: string): boolean {
  const a = address.trim().toLowerCase();
  const domain = a.split("@")[1] ?? "";
  return entries.some((e) => (e.startsWith("@") ? !!domain && (domain === e.slice(1) || domain.endsWith(`.${e.slice(1)}`)) : e === a));
}

const ADDRESS = /^[^@\s]+@[^@\s]+$/;
const DOMAIN = /^[^@\s]+\.[^@\s]+$/;

/** What a typed entry is kept as: an address, or "@domain" for a whole domain, typed with or without
 * the @ (a bare domain would match nobody). Null for anything else, and for a domain when the list
 * takes `domains` = false (addresses only). */
export function senderEntry(typed: string, domains = true): string | null {
  const v = typed.trim().toLowerCase();
  if (ADDRESS.test(v) && !v.startsWith("@")) return v;
  const domain = v.startsWith("@") ? v.slice(1) : v;
  const ok = v.startsWith("@") ? /^[^@\s]+$/.test(domain) : DOMAIN.test(domain);
  return domains && ok ? `@${domain}` : null;
}

/** The list with `address` added, or, when it already matches, without every entry that matches
 * it (its address, and a domain that covers it), so the sender is no longer on the list. */
export function toggleSender(entries: string[], address: string): string[] {
  const a = address.trim().toLowerCase();
  if (!senderEntry(a, false)) return entries;
  return matchesSender(entries, a) ? entries.filter((e) => !matchesSender([e], a)) : [...entries, a];
}

const words = (s: string) => s.split(/[._+-]+/).filter(Boolean).map((w) => w[0].toUpperCase() + w.slice(1)).join(" ");

/** A list entry's name: the one mail gave it, else one made from the address ("theo.grant@…" →
 * "Theo Grant") or, for "@domain", from the domain's first part ("@studio-north.example" → "Studio North"). */
export function entryName(entry: string, known: Record<string, string>): string {
  if (known[entry]) return known[entry];
  return words(entry.startsWith("@") ? entry.slice(1).split(".")[0] : entry.split("@")[0]) || entry;
}

/** Two initials for an entry's avatar, or "@" for a whole domain. */
export function initialsOf(name: string, entry: string): string {
  if (entry.startsWith("@")) return "@";
  return name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0].toUpperCase()).join("");
}
