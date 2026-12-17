// A reminder chosen with "Send later" counts from when the message leaves, not from when it was scheduled.
import { afterEach, expect, it, vi } from "vitest";
import { backend } from "../backend";
import { createAppStore } from "./index";

afterEach(() => (vi.restoreAllMocks(), vi.useRealTimers()));

const draft = { accountId: 1, to: "lena@example.test", cc: "", bcc: "", subject: "Plan", html: "<p>Hi</p>", attachments: [] };

it("a scheduled message's reminder is moved on by how long it waits to be sent", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 11, 17, 10, 0));
  const now = Math.floor(Date.now() / 1000);
  const send = vi.spyOn(backend, "sendMessage").mockResolvedValue(7);
  const store = createAppStore();
  store.setState({ draft: { ...draft, followUpAt: now + 86_400 } as never });
  await store.getState().sendChecked(now + 4 * 86_400);
  expect(send).toHaveBeenCalledWith(expect.objectContaining({ sendAt: now + 4 * 86_400 }), now + 5 * 86_400);
});

it("a message sent now keeps its reminder as chosen", async () => {
  const now = Math.floor(Date.now() / 1000);
  const send = vi.spyOn(backend, "sendMessage").mockResolvedValue(7);
  const store = createAppStore();
  store.setState({ draft: { ...draft, followUpAt: now + 86_400 } as never });
  await store.getState().sendChecked();
  expect(send).toHaveBeenCalledWith(expect.anything(), now + 86_400);
});
