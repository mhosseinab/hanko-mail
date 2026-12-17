// "Send to" in the sample backend: the preview is built as the engine builds it (the date in
// RFC 3339, as chrono writes it); nothing leaves.
import type { Backend } from "../index";
import { placeList } from "../../lib/places";
import { messages } from "./data";
import { settings } from "./state";

/** What the sample has "sent". */
const sentTo: { url: string; body: string }[] = [];

const preview = (id: number, text: boolean) => {
  const m = messages.find((x) => x.id === id);
  if (!m) throw new Error("This message no longer exists.");
  const from = m.fromName ? `${m.fromName} <${m.fromAddress}>` : m.fromAddress;
  const body: Record<string, string> = { subject: m.subject, from, date: new Date(m.date * 1000).toISOString().replace(/\.\d+Z$/, "+00:00") };
  if (text) body.text = m.plain ?? m.preview;
  return JSON.stringify(body, null, 2);
};

export const sendTo: Pick<Backend, "sendToPreview" | "sendTo"> = {
  sendToPreview: async (id, text) => preview(id, text),
  sendTo: async (id, url, text, shown) => {
    if (!placeList(settings.get("send_to_places")).some((p) => p.url === url)) throw new Error("That place is no longer in Settings.");
    if (preview(id, text) !== shown) throw new Error("The message changed after the preview. Look at it again, then send.");
    sentTo.push({ url, body: shown });
  },
};
