/**
 * The fonts the app can be shown in. Inter ships with the app, so it looks the
 * same on every computer; "system" is whatever the desktop is set to use.
 * (An older "nunito" setting reads as Inter: that font is no longer shipped.)
 */
type FontChoice = "inter" | "system";

/** The CSS font family list for a choice. `desktop` is the desktop's own font name, when known. */
export function fontStack(choice: FontChoice, desktop: string): string {
  if (choice === "inter") return '"Inter Variable", system-ui, sans-serif';
  return `${desktop ? `"${desktop}", ` : ""}system-ui, sans-serif`;
}
