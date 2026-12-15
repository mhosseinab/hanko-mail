import { describe, expect, it } from "vitest";
import { imagesAlwaysLoad, privacyNote } from "./warnings";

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

describe("imagesAlwaysLoad", () => {
  it("loads every sender's images once hiding is off, except a failed sender check and Junk", () => {
    const off = { confirmed: false, failed: false, listed: false, hide: false, junk: false };
    expect(imagesAlwaysLoad(off)).toBe(true);
    expect(imagesAlwaysLoad({ ...off, junk: true })).toBe(false);
    expect(imagesAlwaysLoad({ ...off, failed: true })).toBe(false);
    expect(imagesAlwaysLoad({ ...off, hide: true })).toBe(false);
  });

  it("loads a listed sender's images only when the server confirmed the sender", () => {
    const on = { confirmed: true, failed: false, listed: true, hide: true, junk: false };
    expect(imagesAlwaysLoad(on)).toBe(true);
    expect(imagesAlwaysLoad({ ...on, confirmed: false })).toBe(false);
  });
});
