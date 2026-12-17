// The places "Send to" may post to, kept as JSON in the "send_to_places" setting. The engine
// checks the addresses again before it sends, and only saves a list whose addresses are usable.

export interface Place {
  name: string;
  url: string;
}

const isPlace = (p: unknown): p is Place => typeof (p as Place)?.name === "string" && typeof (p as Place)?.url === "string";

/** The places, leaving out any the engine would not post to, so both sides see the same list. */
export function placeList(json: string | undefined): Place[] {
  try {
    const v: unknown = JSON.parse(json ?? "[]");
    return Array.isArray(v) ? v.filter((p): p is Place => isPlace(p) && placeProblem(p.url) === null) : [];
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

/** Why a whole "send_to_places" value can't be saved, or null; never names an address, which
 * can hold a webhook's secret. */
export function placesProblem(json: string): string | null {
  let v: unknown;
  try {
    v = JSON.parse(json);
  } catch {
    v = null;
  }
  const ok = Array.isArray(v) && v.every((p) => isPlace(p) && placeProblem(p.url) === null);
  return ok ? null : "A Send to place needs an https:// address without a user name or password in it.";
}
