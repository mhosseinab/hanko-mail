// What the reading pane warns about, from the rules in src/lib/privacy.ts, unchanged:
// a sender that may be forged, remote images, and a mailing list.
import { useMemo } from "react";
import { asksForRemoteImages, authProblem, cleanMail, nameProblem, senderConfirmed } from "../../lib/privacy";
import { useApp } from "../../state";
import type { MessageDetail } from "../../types";

/** Senders whose pictures are always shown, as kept in the "image_senders" setting. */
export function imageSenders(setting: string | undefined): string[] {
  try {
    const list: unknown = JSON.parse(setting ?? "[]");
    return Array.isArray(list) ? list.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

/** Whether a message's images load without asking: for a listed sender the server confirmed, or for
 * every message once "Hide images from the internet" is off, except one whose sender checks failed
 * or that is in Junk. */
export function imagesAlwaysLoad(m: { confirmed: boolean; failed: boolean; listed: boolean; hide: boolean; junk: boolean }): boolean {
  return (m.confirmed && m.listed) || (!m.hide && !m.failed && !m.junk);
}

export interface Warnings {
  /** Reasons to distrust the message, most serious first. */
  reasons: string[];
  /** The HTML with trackers removed (when that is on), or null for plain mail. */
  html: string | null;
  /** The body asks for images from the internet. */
  remoteImages: boolean;
  /** The account's server confirmed the sender: only then may "always show images" apply. */
  confirmed: boolean;
  /** The sender is on the list of senders whose images always load. */
  alwaysImages: boolean;
  /** "Privacy: 2 tracking images removed." */
  /** Tracking images removed from the body; "Show images" never brings them back. */
  pixels: number;
  /** Links whose tracking parameters were removed. */
  links: number;
}

/** HTML as mail is cleaned (trackers removed when that is on) and what its links give away: a link
 * that shows one address and leads to another, or a look-alike name. The reading pane uses it for
 * a message, the calendar for an event's description. `warn` is false when the warnings are off. */
export function useCleanHtml(html: string | null) {
  const blockTrackers = useApp((s) => s.settings.block_trackers !== "off");
  const warn = useApp((s) => s.settings.phishing_warnings !== "off");
  const cleaned = useMemo(() => (html ? cleanMail(html, blockTrackers) : null), [html, blockTrackers]);
  const linkReasons = warn
    ? [
        ...(cleaned?.mismatches ?? []).slice(0, 3).map((l) => `A link shows "${l.shown}" but leads to ${l.goes}.`),
        ...(cleaned?.lookAlikes ?? []).slice(0, 3).map((name) => `A link leads to ${name}, a name that uses look-alike letters from another alphabet.`),
      ]
    : [];
  return { cleaned, linkReasons, warn };
}

export function useWarnings(m: MessageDetail): Warnings {
  const authServer = useApp((s) => s.accounts.find((a) => a.id === m.accountId)?.authServer);
  const stored = useApp((s) => s.settings.image_senders);
  const hide = useApp((s) => s.settings.remote_images !== "on");
  const junk = useApp((s) => s.folders.find((f) => f.id === m.folderId)?.role === "junk");
  const { cleaned, linkReasons, warn } = useCleanHtml(m.html);
  const confirmed = senderConfirmed(m.auth, authServer);
  const reasons = warn
    ? [authProblem(m.auth, authServer), nameProblem(m.fromName, m.fromAddress), ...linkReasons].filter((r): r is string => !!r)
    : [];
  const html = cleaned?.html ?? m.html;
  const pixels = cleaned?.pixels ?? 0;
  const links = cleaned?.links ?? 0;
  return {
    reasons,
    html,
    remoteImages: !!html && asksForRemoteImages(html),
    confirmed,
    alwaysImages: imagesAlwaysLoad({ confirmed, failed: !!authProblem(m.auth, authServer), listed: imageSenders(stored).includes(m.fromAddress.trim().toLowerCase()), hide, junk }),
    pixels,
    links,
  };
}

/** "Privacy: 2 tracking images removed." — once the other images are shown, that the trackers stay blocked. */
export function privacyNote(pixels: number, links: number, imagesShown: boolean): string | null {
  const one = pixels === 1;
  const images = pixels > 0 && (imagesShown ? `${pixels} tracking ${one ? "image stays" : "images stay"} blocked` : `${pixels} tracking ${one ? "image" : "images"} removed`);
  const parts = [images, links > 0 && `tracking removed from ${links} ${links === 1 ? "link" : "links"}`].filter(Boolean);
  if (!parts.length) return null;
  return imagesShown ? `Images shown. ${parts.join(", ")}.` : `Privacy: ${parts.join(", ")}.`;
}
