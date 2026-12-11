import type { Platform } from "../ui/WindowControls";

/** The desktop the app runs on, from the web view's user agent. `?platform=` overrides it in the preview. */
export function detectPlatform(search = typeof location === "undefined" ? "" : location.search): Platform {
  const asked = new URLSearchParams(search).get("platform");
  if (asked === "macos" || asked === "windows" || asked === "linux") return asked;
  const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;
  return /Mac/.test(ua) ? "macos" : /Windows/.test(ua) ? "windows" : "linux";
}
