// Accounts, settings, rules, updates and events in the sample backend.
import type { Backend } from "../index";
import type { Rule } from "../../types";
import { accounts } from "./data";
import { filesSettingChanged } from "./files";
import { placesProblem } from "../../lib/places";
import { desktopOnly, onChanged, outboxListeners, sendFailedListeners, settings } from "./state";

type SystemApi = Pick<
  Backend,
  | "real" | "appInfo" | "windowAction" | "listAccounts" | "addAccount" | "serverCertificate" | "updateAccount" | "retryAccount" | "pop3Settings" | "setDeleteFromServer" | "oauthSignIn" | "oauthCancelSignIn" | "signInProviders" | "removeAccount"
  | "reorderAccounts" | "renameAccount" | "setSenderName" | "syncNow" | "listRules" | "saveRule" | "deleteRule" | "updateStatus" | "checkUpdate" | "downloadUpdate" | "installUpdate" | "onUpdate" | "markReady"
  | "getSetting" | "setSetting" | "openLink" | "onSaving" | "onChanged" | "onProgress" | "onSendFailed" | "onOutboxChanged" | "onSentCopyFailed" | "onNoticeOpened"
>;

let nextRule = 10;
let rules: Rule[] = [
  { id: 1, name: "Receipts go to Receipts", enabled: true, fromContains: "receipts@", subjectContains: "", action: "category", target: "Receipts" },
  { id: 2, name: "Newsletters are marked Work", enabled: true, fromContains: "updates@northstar.example", subjectContains: "", action: "category", target: "Work" },
  { id: 3, name: "Travel is starred", enabled: false, fromContains: "atlastravel.example", subjectContains: "", action: "flag", target: "" },
];
const query = () => (typeof location === "undefined" ? "" : location.search);

const sampleUpdate: SystemApi["updateStatus"] = async () => {
  const params = new URLSearchParams(query());
  if (!params.has("update") && params.get("screen") !== "settings-about") return null;
  const kind = params.get("update") || "appimage";
  return { version: "0.12.0", notes: "Faster search and a new look for conversations.",
    how: kind === "deb" ? "system" : kind === "rpm" ? "download" : "install", package: kind };
};

export const system: SystemApi = {
  real: false,
  appInfo: async () => null,
  // The preview runs in a browser tab: there is no window to change.
  windowAction: async () => {},
  listAccounts: async () => [...accounts],
  addAccount: async () => {
    throw desktopOnly("Adding accounts");
  },
  // Accounts are not added here, so no server is asked.
  serverCertificate: async () => null,
  updateAccount: async () => {
    throw desktopOnly("Editing accounts");
  },
  // The preview has no sync, so there is nothing to retry.
  retryAccount: async () => {},
  // The sample accounts sign in with the browser; none uses POP3.
  pop3Settings: async () => null,
  setDeleteFromServer: async () => {
    throw desktopOnly("Editing accounts");
  },
  oauthSignIn: async () => {
    throw desktopOnly("Browser sign-in");
  },
  oauthCancelSignIn: async () => {},
  // The preview offers both, as the design draws them; signing in still needs the desktop app.
  signInProviders: async () => ["google", "microsoft"],
  // Add ?removing to see an account being removed, which then does not end.
  removeAccount: async () => {
    if (query().includes("removing")) return new Promise(() => {});
    throw desktopOnly("Removing accounts");
  },
  reorderAccounts: async (ids) => {
    accounts.sort((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id));
  },
  renameAccount: async (id, name) => {
    const a = accounts.find((x) => x.id === id);
    if (a) a.name = name.trim() || (a.kind === "gmail" ? "Gmail" : a.kind === "outlook" ? "Outlook" : a.address);
  },
  setSenderName: async (id, name) => {
    const a = accounts.find((x) => x.id === id);
    if (a) a.displayName = name.trim();
  },
  syncNow: async () => {},

  listRules: async () => rules,
  saveRule: async (rule) => {
    if (rule.id === 0) {
      nextRule += 1;
      rules = [...rules, { ...rule, id: nextRule }];
      return nextRule;
    }
    rules = rules.map((r) => (r.id === rule.id ? rule : r));
    return rule.id;
  },
  deleteRule: async (id) => {
    rules = rules.filter((r) => r.id !== id);
  },

  // Add ?update to the address to see the notice in the preview.
  updateStatus: sampleUpdate,
  checkUpdate: sampleUpdate,
  downloadUpdate: async (_, progress) => {
    for (const n of [25, 50, 75, 100]) {
      await new Promise((resolve) => setTimeout(resolve, 200));
      progress(n);
    }
  },
  installUpdate: async () => {},
  onUpdate: () => () => {},
  markReady: async () => {},
  getSetting: async (key) => settings.get(key) ?? null,
  setSetting: async (key, value) => {
    const problem = key === "send_to_places" ? placesProblem(value) : null;
    if (problem) throw new Error(problem);
    settings.set(key, value);
    if (key === "files_older") filesSettingChanged();
  },
  openLink: async (url) => {
    window.open(url, "_blank", "noopener");
  },
  // Add ?saving to see a change that takes long to be stored.
  onSaving: (listener) => {
    if (query().includes("saving")) listener(true);
    return () => {};
  },
  onChanged,
  // The preview has no sync. Add ?syncing to see one under way, ?syncerror to see one account fail.
  onProgress: (listener) => {
    if (query().includes("syncing")) listener({ accountId: 1, phase: "bodies", done: 1240, total: 5000, message: "" });
    if (query().includes("syncerror")) {
      listener({ accountId: 1, phase: "idle", done: 0, total: 0, message: "" });
      listener({ accountId: 2, phase: "error", done: 0, total: 0, message: "Work needs you to sign in again." });
    }
    return () => {};
  },
  onSendFailed: (listener) => {
    sendFailedListeners.add(listener);
    return () => void sendFailedListeners.delete(listener);
  },
  onOutboxChanged: (listener) => {
    outboxListeners.add(listener);
    return () => void outboxListeners.delete(listener);
  },
  onSentCopyFailed: () => () => {},
  // The preview shows no notifications.
  onNoticeOpened: () => () => {},
};
