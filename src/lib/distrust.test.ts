// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { MessageDetail } from "../types";
import { carriesWarning } from "./distrust";

const mail = (patch: Partial<MessageDetail>) => ({ fromName: "Lena Meyer", fromAddress: "lena@northstar.example", auth: null, html: null, ...patch }) as MessageDetail;

describe("a message a reply is written to without it on screen", () => {
  it("carries a warning for a false sender name or a link that says another address", () => {
    expect(carriesWarning(mail({ html: '<a href="https://northstar.example/a">northstar.example</a>' }), null)).toBe(false);
    expect(carriesWarning(mail({ fromName: "billing@bank.example" }), null)).toBe(true);
    expect(carriesWarning(mail({ html: '<a href="https://evil.example/a">https://bank.example</a>' }), null)).toBe(true);
  });
});
