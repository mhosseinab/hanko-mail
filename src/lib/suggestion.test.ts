import { describe, expect, it } from "vitest";
import { suggestionHtml } from "./suggestion";

describe("a suggested reply", () => {
  it("becomes paragraphs, its text escaped", () =>
    expect(suggestionHtml("Hi Lena,\n\nFriday works <3\nThanks\n\n")).toBe("<p>Hi Lena,</p><p>Friday works &lt;3<br>Thanks</p>"));
});
