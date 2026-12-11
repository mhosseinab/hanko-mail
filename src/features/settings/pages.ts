// The nine settings pages (plan D07 to D19), in the navigation's order.
import type { IconName } from "../../ui/Icon";
import type { SettingsPage } from "../../state";

export type Page = Extract<SettingsPage, "accounts" | "signatures" | "mail" | "appearance" | "ai" | "rules" | "notifications" | "sync" | "about">;

export const PAGES: { page: Page; label: string; icon: IconName; node: string }[] = [
  { page: "accounts", label: "Accounts", icon: "mail", node: "13:1363" },
  { page: "signatures", label: "Signatures", icon: "pencil", node: "" },
  { page: "mail", label: "Mail", icon: "inbox", node: "" },
  { page: "appearance", label: "Appearance", icon: "palette", node: "" },
  { page: "ai", label: "AI & privacy", icon: "sparkles", node: "" },
  { page: "rules", label: "Rules", icon: "filter", node: "" },
  { page: "notifications", label: "Notifications", icon: "bell", node: "" },
  { page: "sync", label: "Storage & sync", icon: "database", node: "" },
  { page: "about", label: "About HankoMail", icon: "info-circle", node: "13:1441" },
];

/** Pages of the old settings that now live inside one of the nine. */
export function pageOf(p: SettingsPage): Page {
  if (p === "privacy") return "mail";
  if (p === "startup") return "notifications";
  if (p === "sponsor") return "about";
  return p;
}
