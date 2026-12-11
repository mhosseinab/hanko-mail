import { describe, expect, it } from "vitest";
import { blankRule, sentence, whenOf } from "./rule";

describe("rule sentence", () => {
  it("reads as the list shows it", () => {
    expect(sentence({ ...blankRule, fromContains: "papertrail.example", target: "Receipts" })).toBe("From contains “papertrail.example”  →  Move to Receipts");
    expect(sentence({ ...blankRule, subjectContains: "Updates", action: "category", target: "Work" })).toBe("Subject contains “Updates”  →  Add label Work");
    expect(sentence({ ...blankRule, fromContains: "a", subjectContains: "b", action: "flag" })).toBe("From contains “a” and Subject contains “b”  →  Flag");
  });
  it("knows which conditions are set", () => expect(whenOf({ ...blankRule, fromContains: "a", subjectContains: "b" })).toBe("both"));
});
