// Follow-up reminders in the sample backend: one sent message is already past its reminder, so
// the Follow up view has something to show.
import type { Backend } from "../index";
import type { FollowUp, MessageDetail } from "../../types";
import { folders, messages } from "./data";
import { changed, find } from "./state";
import { SAMPLE_NOW } from "./clock";

type FollowUpsApi = Pick<Backend, "setFollowUp" | "followUpOf" | "followUpsWaiting">;

const now = () => Math.floor(SAMPLE_NOW.getTime() / 1000);
const reminders = new Map<number, FollowUp>();
const firstSent = messages.find((m) => folders.find((f) => f.id === m.folderId)?.role === "sent");
if (firstSent) reminders.set(firstSent.id, { dueAt: now() - 3600, fired: true });

/** Remind about a message just sent, as the composer asked. */
export const remindAbout = (id: number, at: number) => reminders.set(id, { dueAt: at, fired: at <= now() });

/** A sent message past its reminder, for the Follow up view. */
export const tracked = (m: MessageDetail) => reminders.has(m.id);
export const waitingForReply = (m: MessageDetail) => reminders.get(m.id)?.fired === true;

export const followUps: FollowUpsApi = {
  setFollowUp: async (id, at) => {
    if (!find(id)) throw new Error("This message no longer exists.");
    if (at === null) reminders.delete(id);
    else reminders.set(id, { dueAt: at, fired: at <= now() });
    changed(0);
  },
  followUpOf: async (id) => reminders.get(id) ?? null,
  followUpsWaiting: async () => [...reminders.values()].filter((r) => r.fired).length,
};
