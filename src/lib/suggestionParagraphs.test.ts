import { describe, expect, it } from "vitest";
import { suggestionHtml, suggestionParagraphs } from "./suggestion";

describe("a stored suggestion", () => {
  it("reads back as the paragraphs it was written from", () =>
    expect(suggestionParagraphs(suggestionHtml("Hi Lena,\n\nFriday works <3\nThanks"))).toEqual(["Hi Lena,", "Friday works <3\nThanks"]));
});
