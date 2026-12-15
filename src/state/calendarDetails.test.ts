// S9: the selected event's details, its related mail and the answer to an invitation, on the sample backend.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { SAMPLE_NOW } from "../backend/sample/clock";
import { createAppStore } from "./index";

beforeEach(() => vi.useFakeTimers({ toFake: ["Date"], now: SAMPLE_NOW }));
afterEach(() => (vi.useRealTimers(), vi.restoreAllMocks()));

/** The id of the sample event called `title`. */
async function idOf(title: string): Promise<number> {
  return (await backend.listEvents(0, 2 ** 31)).find((e) => e.title === title)!.id;
}

/** A store with the event called `title` selected, once its details have arrived. */
async function selected(title: string) {
  const store = createAppStore();
  store.getState().selectEvent(await idOf(title));
  await vi.waitFor(() => expect(store.getState().eventDetails).not.toBeNull());
  return store;
}

describe("calendar slice: event details", () => {
  it("selecting an event loads it with its guests, and the organizer's mail about it", async () => {
    const store = await selected("Design review");
    const details = store.getState().eventDetails!;
    expect(details.attendees.map((a) => a.name)).toEqual(["Nina Park", "Theo Grant", "Alex Morgan", "Sam Okafor"]);
    await vi.waitFor(() => expect(store.getState().relatedMail.map((m) => m.subject)).toEqual(["Design review moved to 14:00"]));
    store.getState().selectEvent(null);
    expect(store.getState().eventDetails).toBeNull();
    expect(store.getState().relatedMail).toEqual([]);
  });

  it("finds no related mail when nothing from the organizer names the event", async () => {
    const store = await selected("Lunch with Priya");
    await new Promise((done) => setTimeout(done, 0));
    expect(store.getState().relatedMail).toEqual([]);
  });

  it("an answer goes to the backend and the details and count follow it", async () => {
    const respond = vi.spyOn(backend, "respondToEvent");
    const store = await selected("Design review");
    const id = store.getState().selectedEvent!;
    await store.getState().respondToEvent("declined");
    expect(respond).toHaveBeenCalledWith(id, "declined");
    const details = store.getState().eventDetails!;
    expect(details.myResponse).toBe("declined");
    expect(details.attendees.find((a) => a.name === "Alex Morgan")!.response).toBe("declined");
    await store.getState().respondToEvent("accepted");
    expect(store.getState().eventDetails!.myResponse).toBe("accepted");
  });

  it("a refused answer shows why and leaves the details as they were", async () => {
    vi.spyOn(backend, "respondToEvent").mockRejectedValueOnce("This calendar is read-only.");
    const store = await selected("Design review");
    await store.getState().respondToEvent("tentative");
    expect(store.getState().toast?.text).toBe("This calendar is read-only.");
    expect(store.getState().eventDetails!.myResponse).toBe("accepted");
  });

  it("related mail treats search operators in a title as text, and leaves out Junk and Trash", async () => {
    const real = backend.getEvent.bind(backend);
    const id = await idOf("Design review");
    vi.spyOn(backend, "getEvent").mockImplementation(async (eventId) => ({ ...(await real(eventId)), title: 'in:trash from:theo "Design review"' }));
    const folders = await backend.listFolders();
    const trash = folders.find((f) => f.role === "trash" && f.accountId === 2)!;
    const junk = folders.find((f) => f.role === "junk" && f.accountId === 2)!;
    const found = (await backend.search("Design review", { accountId: null, hasAttachment: false, date: "any", after: null, before: null }))[0];
    const title = 'in:trash from:theo "Design review"';
    const search = vi.spyOn(backend, "search").mockResolvedValue([
      { ...found, id: 9001, subject: `Re: ${title}`, folderId: trash.id, folderName: trash.name },
      { ...found, id: 9002, subject: `Fwd: ${title}`, folderId: junk.id, folderName: junk.name },
    ]);
    const store = createAppStore();
    store.getState().selectEvent(id);
    await vi.waitFor(() => expect(search).toHaveBeenCalled());
    const query = search.mock.calls[0][0];
    expect(query).not.toMatch(/[:"]/);
    expect(query).toContain("trash");
    await new Promise((done) => setTimeout(done, 0));
    expect(store.getState().relatedMail).toEqual([]);
  });

  it("related mail leaves out mail whose sender the account's mail server could not confirm", async () => {
    const id = await idOf("Design review");
    const found = (await backend.search("Design review", { accountId: null, hasAttachment: false, date: "any", after: null, before: null }))[0];
    const server = (await backend.listAccounts()).find((a) => a.id === found.accountId)!.authServer;
    vi.spyOn(backend, "search").mockResolvedValue([
      { ...found, id: 9001, auth: `id=${server};spf=fail;dkim=fail;dmarc=fail` },
      { ...found, id: 9002, auth: `id=${server};spf=pass;dkim=pass;dmarc=pass` },
      { ...found, id: 9003, auth: null },
    ]);
    const store = createAppStore();
    store.setState({ accounts: await backend.listAccounts() });
    store.getState().selectEvent(id);
    await vi.waitFor(() => expect(store.getState().relatedMail.length).toBeGreaterThan(0));
    expect(store.getState().relatedMail.map((m) => m.id)).toEqual([9002, 9003]);
  });

  it("the events of a range come without descriptions; the details have them", async () => {
    const listed = (await backend.listEvents(0, 2 ** 31)).find((e) => e.title === "Design review")!;
    expect(listed.description).toBe("");
    expect((await backend.getEvent(listed.id)).description).toContain("Agenda:");
  });
});
