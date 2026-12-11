// The nine settings pages, in the navigation's order.
import type { IconName } from "../../ui/Icon";
import type { SettingsPage } from "../../state";

export type Page = Extract<SettingsPage, "accounts" | "signatures" | "mail" | "appearance" | "ai" | "rules" | "notifications" | "sync" | "about">;

export const PAGES: { page: Page; label: string; icon: IconName }[] = [
  { page: "accounts", label: "Accounts", icon: "mail" },
  { page: "signatures", label: "Signatures", icon: "pencil" },
  { page: "mail", label: "Mail", icon: "inbox" },
  { page: "appearance", label: "Appearance", icon: "palette" },
  { page: "ai", label: "AI & privacy", icon: "sparkles" },
  { page: "rules", label: "Rules", icon: "filter" },
  { page: "notifications", label: "Notifications", icon: "bell" },
  { page: "sync", label: "Storage & sync", icon: "database" },
  { page: "about", label: "About HankoMail", icon: "info-circle" },
];

/** Pages of the old settings that now live inside one of the nine. */
export function pageOf(p: SettingsPage): Page {
  if (p === "privacy") return "mail";
  if (p === "startup") return "notifications";
  if (p === "sponsor") return "about";
  return p;
}
