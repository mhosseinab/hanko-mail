// The account set-up form: servers guessed from the address, checked, made into a new account.
import type { NewAccount, Security, ServerSettings } from "../types";
import { isMicrosoftAddress, isOnThisComputer, isProtonAddress, protonBridge } from "./servers";

export interface ServerForm {
  host: string;
  port: string;
  security: Security;
  /** True once the user typed the host, so the address no longer replaces it. */
  edited: boolean;
}

export interface SetupForm {
  name: string;
  address: string;
  password: string;
  /** How mail comes in; `imap` holds the incoming server either way. */
  incoming: "imap" | "pop3";
  imap: ServerForm;
  smtp: ServerForm;
  /** The incoming login when it is not the address; empty means the address. */
  username?: string;
  /** The outgoing login when it differs; empty means the incoming one. */
  smtpUsername?: string;
}

export const PORTS: Record<"imap" | "smtp", Record<Security, number>> = {
  imap: { tls: 993, starttls: 143, none: 143 },
  smtp: { tls: 465, starttls: 587, none: 25 },
};

/** The usual server for an address, such as imap.<domain>. */
export function guessHost(address: string, prefix: "imap" | "pop" | "smtp"): string {
  const domain = address.trim().split("@")[1] ?? "";
  return domain ? `${prefix}.${domain.toLowerCase()}` : "";
}

export const emptyForm = (): SetupForm => ({
  name: "",
  address: "",
  password: "",
  incoming: "imap",
  imap: { host: "", port: String(PORTS.imap.tls), security: "tls", edited: false },
  smtp: { host: "", port: String(PORTS.smtp.tls), security: "tls", edited: false },
});

/** A new address: servers the user has not typed follow it. A Proton address goes through
 * Proton Mail Bridge on this computer. */
export function withAddress(form: SetupForm, address: string): SetupForm {
  const bridge = (p: "imap" | "smtp"): ServerForm => ({ ...protonBridge[p], port: String(protonBridge[p].port), edited: false });
  const follow = (s: ServerForm, p: "imap" | "smtp") => (s.edited ? s : isProtonAddress(address) ? bridge(p) : { host: guessHost(address, p), port: String(PORTS[p].tls), security: "tls" as Security, edited: false });
  if (form.incoming === "pop3") return { ...form, address, imap: form.imap.edited ? form.imap : popServer(address), smtp: follow(form.smtp, "smtp") };
  return { ...form, address, imap: follow(form.imap, "imap"), smtp: follow(form.smtp, "smtp") };
}

/** POP3 is spoken only over TLS, on its usual port. */
const popServer = (address: string): ServerForm => ({ host: guessHost(address, "pop"), port: "995", security: "tls", edited: false });

/** A switch between IMAP and POP3: the incoming server follows it until the user typed one. */
export function withIncoming(form: SetupForm, incoming: "imap" | "pop3"): SetupForm {
  const imap = { ...form.imap, edited: false };
  return withAddress({ ...form, incoming, imap }, form.address);
}

/** A new security choice: the port follows it while it is still one of the usual ones. */
export function withSecurity(s: ServerForm, security: Security, p: "imap" | "smtp"): ServerForm {
  const usual = Object.values(PORTS[p]).map(String);
  return { ...s, security, port: usual.includes(s.port) ? String(PORTS[p][security]) : s.port };
}

const validPort = (port: string) => /^\d+$/.test(port) && +port >= 1 && +port <= 65535;

/** The account to add, or the reason it cannot be added yet. */
export function toNewAccount(form: SetupForm): NewAccount | string {
  const address = form.address.trim();
  if (!address.includes("@")) return "Enter a full email address.";
  if (isMicrosoftAddress(address)) return "Microsoft accepts no password for mail. Go back and choose Sign in with Microsoft.";
  if (!form.password) return "Enter the password for this account.";
  if (!form.imap.host.trim()) return "Enter the incoming mail server.";
  if (!validPort(form.imap.port) || (form.smtp.host.trim() && !validPort(form.smtp.port))) return "Enter a port between 1 and 65535.";
  if (form.incoming === "pop3" && form.imap.security !== "tls") return "HankoMail connects to POP3 servers only with TLS (usually port 995).";
  // The engine refuses an unencrypted connection anywhere but this computer; say so first.
  if ([form.imap, form.smtp].some((s) => s.host.trim() && s.security === "none" && !isOnThisComputer(s.host))) return "An unencrypted connection is only allowed to a server on this computer.";
  const login = form.username?.trim() || address;
  const server = (s: ServerForm, username: string): ServerSettings => ({ host: s.host.trim(), port: +s.port, security: s.security, username });
  return { address, displayName: form.name.trim(), password: form.password, imap: form.incoming === "imap" ? server(form.imap, login) : null, pop3: form.incoming === "pop3" ? server(form.imap, login) : null, smtp: form.smtp.host.trim() ? server(form.smtp, form.smtpUsername?.trim() || login) : null };
}

/** A Gmail account with an app password (a copy without Google sign-in). Google shows app
 * passwords in groups of four with spaces; the servers want them without. */
export function gmailAccount(form: SetupForm): NewAccount | string {
  const address = form.address.trim();
  if (!address.includes("@")) return "Enter a full email address.";
  const password = form.password.replace(/\s+/g, "");
  if (!password) return "Paste the app password you created in your Google account.";
  const gmail = (host: string, port: number): ServerSettings => ({ host, port, security: "tls", username: address });
  return { address, displayName: form.name.trim(), password, imap: gmail("imap.gmail.com", 993), pop3: null, smtp: gmail("smtp.gmail.com", 465) };
}
