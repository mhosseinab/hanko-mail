/** Outlook's Safe Links wrap every link in a message: https://<region>.safelinks.protection.outlook.com/?url=<the link>.
 * Link checks compare what a link shows with the address inside, where the click ends up. */
const SAFE_LINKS = /^[a-z0-9-]+\.safelinks\.protection\.outlook\.com$/i;

/** The address a Safe Links link leads to, or the link itself when it is not one. */
export function unwrapped(target: URL): URL {
  if (!SAFE_LINKS.test(target.hostname)) return target;
  try {
    const inner = new URL(target.searchParams.get("url") ?? "");
    return /^https?:$/.test(inner.protocol) ? inner : target;
  } catch {
    return target;
  }
}
