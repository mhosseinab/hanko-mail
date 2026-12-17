// Send to: it goes to the place chosen, once, and only what the preview showed.
import { afterEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";

const places = [{ name: "Old", url: "http://old.example/in" }, { name: "Slack", url: "https://hooks.slack.example/T0" }];

afterEach(() => vi.restoreAllMocks());

async function opened() {
  const store = createAppStore();
  store.setState({ settings: { ...store.getState().settings, send_to_places: JSON.stringify(places) } });
  vi.spyOn(backend, "sendToPreview").mockImplementation(async (_id, text) => (text ? '{"text":"Hi"}' : '{"subject":"Launch"}'));
  const sent = vi.spyOn(backend, "sendTo").mockImplementation(() => new Promise((done) => setTimeout(done, 20)));
  await store.getState().openSendTo(7, places[1]);
  return { store, sent };
}

describe("send to", () => {
  it("posts to the address of the place chosen, with the text the preview showed", async () => {
    const { store, sent } = await opened();
    await store.getState().previewSendTo(true);
    await store.getState().sendTo();
    expect(sent).toHaveBeenCalledWith(7, "https://hooks.slack.example/T0", true, '{"text":"Hi"}');
  });

  it("sends once when Send is pressed twice", async () => {
    const { store, sent } = await opened();
    await Promise.all([store.getState().sendTo(), store.getState().sendTo()]);
    expect(sent).toHaveBeenCalledTimes(1);
  });

  it("sends nothing before the preview is shown", async () => {
    const { store, sent } = await opened();
    store.setState({ sendToPreview: "" });
    await store.getState().sendTo();
    expect(sent).not.toHaveBeenCalled();
  });

  it("closes with a message when the preview cannot be made", async () => {
    const store = createAppStore();
    vi.spyOn(backend, "sendToPreview").mockRejectedValue(new Error("This message no longer exists."));
    await store.getState().openSendTo(7, places[1]);
    expect(store.getState().sendingTo).toBeNull();
    expect(store.getState().toast?.text).toContain("no longer exists");
  });
});

it("keeps the places saved after a restart, and adding one more keeps the others", async () => {
  const slack = { name: "Slack", url: "https://hooks.slack.example/T0" };
  const n8n = { name: "n8n", url: "https://n8n.example/webhook/1" };
  await createAppStore().getState().setPlaces([slack]);
  const restarted = createAppStore();
  await restarted.getState().loadPreferences();
  expect(JSON.parse(restarted.getState().settings.send_to_places ?? "[]")).toEqual([slack]);
  await restarted.getState().setPlaces([...JSON.parse(restarted.getState().settings.send_to_places ?? "[]"), n8n]);
  const again = createAppStore();
  await again.getState().loadPreferences();
  expect(JSON.parse(again.getState().settings.send_to_places ?? "[]")).toEqual([slack, n8n]);
});
