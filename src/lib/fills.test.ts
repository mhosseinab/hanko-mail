import { describe, expect, it } from "vitest";
import { fillsLeft, fillTexts } from "./fills";

describe("fill-ins", () => {
  it("are counted until replaced", () => {
    expect(fillsLeft("<p>Hi <mark>name</mark>, about <mark>project</mark></p>")).toBe(2);
    expect(fillsLeft("<p>Hi Lena, about the launch</p>")).toBe(0);
    expect(fillsLeft("<p>markdown <marker></p>")).toBe(0);
  });
});

describe("the fill-ins left", () => {
  it("are listed by their text, in order", () => {
    expect(fillTexts("<p>Next: <mark>what comes next</mark>, <mark class=\"x\">a &amp; b</mark></p>")).toEqual(["what comes next", "a & b"]);
    expect(fillTexts("<p>none</p>")).toEqual([]);
  });
});
