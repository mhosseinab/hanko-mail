import { describe, expect, it } from "vitest";
import { privacyNote } from "./warnings";

describe("privacyNote", () => {
  it("says what was removed while images are hidden", () => {
    expect(privacyNote(92, 0, false)).toBe("Privacy: 92 tracking images removed.");
  });

  it("says the trackers stay blocked once the other images are shown", () => {
    expect(privacyNote(92, 3, true)).toBe("Images shown. 92 tracking images stay blocked, tracking removed from 3 links.");
    expect(privacyNote(1, 0, true)).toBe("Images shown. 1 tracking image stays blocked.");
  });

  it("says nothing when nothing was removed", () => {
    expect(privacyNote(0, 0, false)).toBeNull();
    expect(privacyNote(0, 0, true)).toBeNull();
  });
});
