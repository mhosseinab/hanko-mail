import { describe, expect, it } from "vitest";
import type { AiAnswer } from "../../types";
import { isEmpty, isUncited, leftOutLine, sourcesOf } from "./found";

const answer = (text: string, leftOut = 0) => ({ text, leftOut, sources: [{ id: 1 }, { id: 2 }] }) as AiAnswer;

describe("what an answer rests on", () => {
  it("counts the messages it cites, once each, and none that were not read", () => {
    expect(sourcesOf(answer("Friday. [2] Again. [2] Never seen. [7]"))).toEqual([2]);
  });
  it("tells an answer without a source from no answer", () => {
    expect([isUncited(answer("Friday.")), isEmpty(answer("Friday."))]).toEqual([true, false]);
    expect([isUncited(answer(" ")), isEmpty(answer(" "))]).toEqual([false, true]);
  });
  it("says how many messages were kept back", () => {
    expect(leftOutLine(answer("Friday. [1]", 1))).toBe("1 message on your never-send list was left out.");
    expect(leftOutLine(answer("Friday. [1]", 1204))).toBe("1,204 messages on your never-send list were left out.");
    expect(leftOutLine(answer("Friday. [1]"))).toBeNull();
  });
});
