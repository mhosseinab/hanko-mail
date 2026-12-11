import { describe, expect, it } from "vitest";
import { addressOf, chipLabel, splitRecipients, validAddress } from "./recipients";

describe("recipients", () => {
  it("splits on commas and semicolons, not inside quotes or brackets", () =>
    expect(splitRecipients('Lena Meyer <lena@northstar.example>; "Grant, Theo" <theo@x.example>, a@b.example')).toEqual([
      "Lena Meyer <lena@northstar.example>",
      '"Grant, Theo" <theo@x.example>',
      "a@b.example",
    ]));
  it("finds the address and the label", () => {
    expect(addressOf("Lena Meyer <lena@northstar.example>")).toBe("lena@northstar.example");
    expect(chipLabel('"Grant, Theo" <theo@x.example>')).toBe("Grant, Theo");
    expect(chipLabel("a@b.example")).toBe("a@b.example");
  });
  it("marks what is not an address", () => {
    expect(validAddress("Lena <lena@northstar.example>")).toBe(true);
    expect(validAddress("lena@northstar")).toBe(false);
    expect(validAddress("lena northstar.example")).toBe(false);
    expect(validAddress("two@@x.example")).toBe(false);
  });
});
