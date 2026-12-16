import { describe, expect, it } from "vitest";
import { kindOf } from "./kinds";

describe("kind of a message (the engine's rule in db/kinds.rs)", () => {
  it("a mailing with unsubscribe from a person-like sender is a newsletter", () => expect(kindOf("news@shop.example", true, false)).toBe("newsletter"));
  it("an automatic sender is a notification, even with unsubscribe", () => expect(kindOf("No-Reply@bank.example", true, true)).toBe("notice"));
  it("other mail out of Focused is a notification", () => expect(kindOf("lena@work.example", false, false)).toBe("notice"));
  it("Focused mail from a person is from a person", () => expect(kindOf("lena@work.example", false, true)).toBe("person"));
});
