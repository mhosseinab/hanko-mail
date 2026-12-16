import { describe, expect, it } from "vitest";
import { fillsLeft } from "./fills";

describe("fill-ins", () => {
  it("are counted until replaced", () => {
    expect(fillsLeft("<p>Hi <mark>name</mark>, about <mark>project</mark></p>")).toBe(2);
    expect(fillsLeft("<p>Hi Lena, about the launch</p>")).toBe(0);
    expect(fillsLeft("<p>markdown <marker></p>")).toBe(0);
  });
});
