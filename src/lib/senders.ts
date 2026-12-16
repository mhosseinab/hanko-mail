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

/** The list with `address` added, or taken out when it is already there. */
export function toggleSender(entries: string[], address: string): string[] {
  const a = address.trim().toLowerCase();
  return entries.includes(a) ? entries.filter((e) => e !== a) : [...entries, a];
}
