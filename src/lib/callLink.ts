import { lookAlike, readableHost } from "./privacy";

/** A call link that may be offered: https only, with no name before an @ (which would hide where
 * it leads). Shown by its host alone, as people read it, and flagged when the host uses look-alike letters. */
export function callLink(raw: string | null): { url: string; host: string; lookAlike: boolean } | null {
  if (!raw) return null;
  try {
    const url = new URL(raw);
    if (url.protocol !== "https:" || url.username || url.password || !url.hostname) return null;
    return { url: url.href, host: readableHost(url.hostname), lookAlike: lookAlike(url.hostname) };
  } catch {
    return null;
  }
}
