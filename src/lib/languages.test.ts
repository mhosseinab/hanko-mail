// The languages a message can be translated into, and their order in the list.
import { describe, expect, it } from "vitest";
import { LANGUAGES, deviceLanguage, direction, languagesFor } from "./languages";

describe("languagesFor", () => {
  it("puts the device language first and the chosen one after it", () => {
    const list = languagesFor("de-CH", "Japanese");
    expect(list.slice(0, 2).map((l) => l.name)).toEqual(["German", "Japanese"]);
    expect(list).toHaveLength(LANGUAGES.length);
  });

  it("keeps the list as it is for a language it does not know", () => {
    expect(languagesFor("xx-YY")).toEqual(LANGUAGES);
  });

  it("names each language in English and in its own words", () => {
    expect(LANGUAGES.find((l) => l.code === "fr")).toEqual({ code: "fr", name: "French", own: "Français" });
    expect(new Set(LANGUAGES.map((l) => l.name)).size).toBe(LANGUAGES.length);
  });
});

describe("deviceLanguage", () => {
  it("finds the language of a locale such as pt-BR", () => {
    expect(deviceLanguage("pt-BR")?.name).toBe("Portuguese");
    expect(deviceLanguage("")).toBeUndefined();
  });
});

describe("direction", () => {
  it("reads Arabic, Hebrew and Persian right to left, and the rest left to right", () => {
    expect(LANGUAGES.find((l) => l.code === "fa")).toMatchObject({ name: "Persian", own: "فارسی" });
    expect(["Arabic", "Hebrew", "Persian"].map(direction)).toEqual(["rtl", "rtl", "rtl"]);
    expect(["German", "Japanese", "Klingon"].map(direction)).toEqual(["ltr", "ltr", "ltr"]);
  });
});
