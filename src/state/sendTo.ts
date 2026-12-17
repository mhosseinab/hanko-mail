// "Send to": a message's details go to a place you added, after you saw exactly what goes.
import { backend, errorText } from "../backend";
import type { Place } from "../lib/places";
import type { Slice } from "./types";

export interface SendToSlice {
  /** The message and place whose preview is open. */
  sendingTo: { messageId: number; place: Place } | null;
  /** Exactly what goes, for `sendToText`; empty while it is being made. */
  sendToPreview: string;
  /** Whether the preview holds the message text. */
  sendToText: boolean;
  /** A send is on its way. */
  sendToBusy: boolean;
  openSendTo: (messageId: number, place: Place) => Promise<void>;
  previewSendTo: (includeText: boolean) => Promise<void>;
  closeSendTo: () => void;
  /** Post what the preview shows; nothing while it is empty or a send is on its way. */
  sendTo: () => Promise<void>;
  setPlaces: (places: Place[]) => Promise<void>;
}

export const createSendTo: Slice<SendToSlice> = (set, get) => ({
  sendingTo: null,
  sendToPreview: "",
  sendToText: false,
  sendToBusy: false,
  openSendTo: async (messageId, place) => {
    set({ sendingTo: { messageId, place }, sendToPreview: "" });
    await get().previewSendTo(false);
  },
  previewSendTo: async (includeText) => {
    const at = get().sendingTo;
    if (!at) return;
    set({ sendToPreview: "", sendToText: includeText });
    try {
      const preview = await backend.sendToPreview(at.messageId, includeText);
      if (get().sendingTo === at && get().sendToText === includeText) set({ sendToPreview: preview });
    } catch (e) {
      get().closeSendTo();
      get().showToast(errorText(e));
    }
  },
  closeSendTo: () => set({ sendingTo: null, sendToPreview: "", sendToText: false }),
  sendTo: async () => {
    const { sendingTo: at, sendToPreview: shown, sendToText: text, sendToBusy } = get();
    if (!at || !shown || sendToBusy) return;
    set({ sendToBusy: true });
    try {
      await backend.sendTo(at.messageId, at.place.url, text, shown);
      get().closeSendTo();
      get().showToast(`Sent to ${at.place.name}.`);
    } catch (e) {
      get().showToast(errorText(e));
    } finally {
      set({ sendToBusy: false });
    }
  },
  setPlaces: async (places) => void (await get().setSetting("send_to_places", JSON.stringify(places))),
});
