import { describe, expect, it } from "vitest";
import type { OutboxItem } from "../../types";
import { firstRecipient, statusLine, timeColumn } from "./status";

const item = (o: Partial<OutboxItem>): OutboxItem => ({ id: 1, accountId: 1, to: "Lena Meyer <lena@x.example>", subject: "Hi", sendAt: 1000, attempts: 0, lastError: null, ...o });

describe("outbox status", () => {
  it("failed first, with the reason", () => {
    const o = item({ lastError: "Work needs you to sign in again.", attempts: 1 });
    expect(timeColumn(o, 900)).toBe("Failed");
    expect(statusLine(o, 900, true)).toBe("Couldn’t send. Work needs you to sign in again.");
  });
  it("counts down while waiting", () => {
    expect(timeColumn(item({ sendAt: 1008 }), 1000)).toBe("0:08");
    expect(statusLine(item({ sendAt: 1008 }), 1000, true)).toBe("Sending in 8 seconds. You can still undo.");
  });
  it("queued once due", () => {
    expect(timeColumn(item({ sendAt: 990 }), 1000)).toBe("Queued");
    expect(statusLine(item({ sendAt: 990 }), 1000, false)).toBe("Waits until you’re back online.");
    // A network failure is waiting, not a problem to fix.
    expect(timeColumn(item({ sendAt: 990, lastError: "Could not connect to the mail server: the network is unreachable." }), 1000)).toBe("Queued");
  });
  it("names the first recipient", () => {
    expect(firstRecipient('"Lee, Marcus" <m@x.example>, b@y.example')).toBe("Lee, Marcus");
    expect(firstRecipient("b@y.example")).toBe("b@y.example");
  });
});
