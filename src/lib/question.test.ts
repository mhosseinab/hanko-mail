import { describe, expect, it } from "vitest";
import { citations, isQuestion } from "./question";

describe("questions", () => {
  it("knows a question", () => {
    expect(isQuestion("When does Lena need my sign-off?")).toBe(true);
    expect(isQuestion("what is due this week")).toBe(true);
    expect(isQuestion("launch checklist")).toBe(false);
    expect(isQuestion("who")).toBe(false);
  });
  it("splits citations out", () => {
    expect(citations("Due Friday at 15:00.  [1] Theo agreed. [2]")).toEqual(["Due Friday at 15:00.", 1, " Theo agreed.", 2, ""]);
  });
});
