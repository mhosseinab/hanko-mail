// Newsletter, notification or from a person: the engine decides (db/kinds.rs); the sample backend
// and the tests use this copy of its rule.
export type Kind = "person" | "newsletter" | "notice";

const AUTOMATIC = ["noreply", "no-reply", "no_reply", "donotreply", "do-not-reply", "notification", "notify", "alert", "mailer-daemon", "billing", "receipt", "invoice", "security", "account", "order", "postmaster"];

export function kindOf(from: string, unsubscribe: boolean, focused: boolean): Kind {
  const local = from.toLowerCase().split("@")[0];
  const automatic = AUTOMATIC.some((a) => local.startsWith(a));
  return unsubscribe && !automatic ? "newsletter" : automatic || !focused ? "notice" : "person";
}

/** The Other tab sections closed to their heading, from the "closed_kinds" setting. */
export const closedKinds = (settings: Record<string, string>) => new Set((settings.closed_kinds ?? "").split(",").filter(Boolean) as Kind[]);
