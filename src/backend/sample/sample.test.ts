// the sample backend shows exactly what the design shows.
import { describe, expect, it } from "vitest";
import { listTime } from "../../lib/dates";
import { searchMessages } from "../../lib/search";
import { sampleBackend as b } from "./index";
import { OUTBOX_FRAME } from "./data";
import { SAMPLE_NOW } from "./clock";
import { messages } from "./data";

const time = (s: { date: number }) => listTime(new Date(s.date * 1000), SAMPLE_NOW);

describe("sample backend", () => {
  it("lists the eight messages of frame 01 in order, with the times drawn", async () => {
    // Frame 01 draws the first eight of the inbox's 24 messages ("1 of 24"); the rest is below the fold.
    expect(await b.listMessages(-1, null, 50, 0, null)).toHaveLength(24);
    const inbox = await b.listMessages(-1, null, 8, 0, null);
    expect(inbox.map((m) => [m.fromName, m.subject, time(m)])).toEqual([
      ["Lena Meyer", "Launch checklist — final review", "10:24"],
      ["Nina Park", "Design review moved to 14:00", "09:52"],
      ["Papertrail", "Your monthly receipt", "09:18"],
      ["Theo Grant", "Release notes are approved", "08:46"],
      ["Studio North", "Website feedback", "Yesterday"],
      ["Marcus Lee", "Coffee next week?", "Yesterday"],
      ["Northstar Updates", "Product notes for December", "Yesterday"],
      ["Atlas Travel", "Your itinerary is ready", "Yesterday"],
    ]);
    expect(inbox[0].preview).toBe("Could you review the open items?");
  });

  it("has Lena's three-message thread with its attachment", async () => {
    const lena = (await b.listMessages(-1, null, 1, 0, null))[0];
    const thread = await b.threadMessages(lena.id);
    expect(thread.map((m) => m.fromName)).toEqual(["Theo Grant", "Alex Morgan", "Lena Meyer"]);
    const detail = await b.getMessage(lena.id);
    expect(detail.attachments).toEqual([{ name: "launch-checklist-v3.pdf", size: 248 * 1024, mimeType: "application/pdf" }]);
    expect(detail.categories).toEqual(["Work"]);
  });

  it("serves the unified views and both sort orders", async () => {
    const sent = await b.listMessages(-4, null, 50, 0, null);
    expect(sent.map((m) => m.fromName)).toEqual(["Alex Morgan"]);
    const newest = await b.listMessages(-1, null, 50, 0, null, "newest");
    const oldest = await b.listMessages(-1, null, 50, 0, null, "oldest");
    expect(oldest.map((m) => m.id)).toEqual(newest.map((m) => m.id).reverse());
    expect(await b.listMessageIds(-1, null, "unread")).toEqual(newest.filter((m) => m.unread).map((m) => m.id));
  });

  it("has the two accounts of the design", async () => {
    expect((await b.listAccounts()).map((a) => [a.name, a.kind])).toEqual([["Personal", "gmail"], ["Work", "outlook"]]);
  });

  it("has the three outbox items of frame 26, and an empty outbox otherwise", async () => {
    expect(await b.listOutbox()).toEqual([]);
    const items = OUTBOX_FRAME;
    expect(items.map((o) => [o.to.split(" <")[0], o.subject, o.lastError])).toEqual([
      ["Lena Meyer", "Re: Launch checklist — final review", "Work needs you to sign in again."],
      ["Nina Park", "Re: Design review moved to 14:00", null],
      ["Marcus Lee", "Re: Coffee next week?", "Could not connect to the mail server: the network is unreachable."],
    ]);
  });

  it("has the newsletter of frame 27 as real HTML", async () => {
    const n = messages.find((m) => m.fromName === "Northstar Updates")!;
    const detail = await b.getMessage(n.id);
    expect(detail.html).toContain('width="600"');
    expect(detail.html).toContain("A quieter workspace, a clearer inbox");
    expect(detail.html?.match(/<img /g)).toHaveLength(2);
    expect(detail.html).toContain("Unsubscribe");
    expect(detail.unsubscribe).toBe("one-click");
  });

  it("lists a priority sender's Other mail under Focused while they are on the list", async () => {
    const other = (await b.listMessages(-1, false, 50, 0, null))[0];
    const tab = async (focused: boolean) => (await b.listMessageIds(-1, focused, null)).includes(other.id);
    await b.setSetting("priority_senders", JSON.stringify([other.fromAddress]));
    expect([await tab(true), await tab(false)]).toEqual([true, false]);
    await b.setSetting("priority_senders", "[]");
    expect([await tab(true), await tab(false)]).toEqual([false, true]);
  });

  it("finds Lena's message when searching for sign-off", () => {
    const found = searchMessages(messages, "sign-off", { accountId: null, hasAttachment: false, date: "any", after: null, before: null }, SAMPLE_NOW);
    expect(found[0]?.subject).toBe("Launch checklist — final review");
  });

  it("answers a question with the design's text and two sources", async () => {
    await b.setSetting("ai_preview", "off");
    const answer = await b.aiAsk("What do I need to do?", null, [], "t", { step: () => undefined, review: () => undefined });
    expect(answer.text).toContain("send Lena your sign-off by Friday at 15:00. [1]");
    expect(answer.sources.map((s) => s.fromName)).toEqual(["Lena Meyer", "Theo Grant"]);
  });
});
