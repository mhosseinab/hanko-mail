// "Send to": a message's details go to a place you added, after you saw exactly what goes.
import { backend, errorText } from "../backend";
import { placeList, type Place } from "../lib/places";
import type { Slice } from "./types";

export interface SendToSlice {
  /** The message and place whose preview is open. */
  sendingTo: { messageId: number; place: number } | null;
  sendToPreview: string;
  openSendTo: (messageId: number, place: number) => Promise<void>;
  previewSendTo: (includeText: boolean) => Promise<void>;
  closeSendTo: () => void;
  sendTo: (includeText: boolean) => Promise<void>;
  setPlaces: (places: Place[]) => Promise<void>;
}

export const createSendTo: Slice<SendToSlice> = (set, get) => ({
  sendingTo: null,
  sendToPreview: "",
  openSendTo: async (messageId, place) => {
    set({ sendingTo: { messageId, place }, sendToPreview: "" });
    await get().previewSendTo(false);
  },
  previewSendTo: async (includeText) => {
    const at = get().sendingTo;
    if (at) set({ sendToPreview: await backend.sendToPreview(at.messageId, includeText) });
  },
  closeSendTo: () => set({ sendingTo: null, sendToPreview: "" }),
  sendTo: async (includeText) => {
    const at = get().sendingTo;
    if (!at) return;
    const name = placeList(get().settings.send_to_places)[at.place]?.name ?? "the place";
    try {
      await backend.sendTo(at.messageId, at.place, includeText);
      get().closeSendTo();
      get().showToast(`Sent to ${name}.`);
    } catch (e) {
      get().showToast(errorText(e));
    }
  },
  setPlaces: async (places) => void (await get().setSetting("send_to_places", JSON.stringify(places))),
});
