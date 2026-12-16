// The places "Send to" may post to, kept as JSON in the "send_to_places" setting. The engine
// checks the addresses again before it sends.

export interface Place {
  name: string;
  url: string;
}

export function placeList(json: string | undefined): Place[] {
  try {
    const v: unknown = JSON.parse(json ?? "[]");
    return Array.isArray(v) ? v.filter((p): p is Place => typeof p?.name === "string" && typeof p?.url === "string") : [];
  } catch {
    return [];
  }
}

/** Why an address can't be used, or null when it can: https, a host, no user name or password. */
export function placeProblem(url: string): string | null {
  try {
    const u = new URL(url.trim());
    if (u.protocol === "https:" && u.hostname && !u.username && !u.password) return null;
  } catch {
    // falls through
  }
  return "Use an https:// address without a user name or password in it.";
}
