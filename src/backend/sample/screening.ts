// Gatekeeper in the sample backend: screening is on, and one first-time sender waits in the
// Screener (read, so the inbox counts are as drawn).
import type { Backend } from "../index";
import type { MessageDetail } from "../../types";
import { at } from "./clock";
import { WORK, make, messages } from "./data";
import { changed, settings } from "./state";

const waiting = make({ from: "Kai Nakamura", address: "kai@lumen-labs.example", subject: "Intro: Lumen Labs × Northstar", preview: "Nina Park suggested I get in touch.", body: ["Hi Alex,", "Nina Park suggested I get in touch. We build tooling for release checklists. Would you have 20 minutes next week?", "Kai"], date: at(0, 9, 5), account: WORK, unread: false });
messages.push(waiting);
const screened = new Set<number>([waiting.id]);
settings.set("screen_new_senders", "on");

/** Waits in the Screener, out of the inbox. */
export const isScreened = (m: MessageDetail) => screened.has(m.id);

export const screening: Pick<Backend, "setScreening" | "allowSender" | "screenedSenders"> = {
  setScreening: async (on) => {
    settings.set("screen_new_senders", on ? "on" : "off");
    if (!on) screened.clear();
    changed(0);
  },
  allowSender: async (address) => {
    for (const m of messages) if (m.fromAddress.toLowerCase() === address.toLowerCase()) screened.delete(m.id);
    changed(0);
  },
  screenedSenders: async () => new Set(messages.filter(isScreened).map((m) => m.fromAddress.toLowerCase())).size,
};
