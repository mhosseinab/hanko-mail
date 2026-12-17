import { describe, expect, it } from "vitest";
import { placeList, placesProblem } from "./places";

describe("send to places", () => {
  it("lists only the places the engine would post to", () => {
    const json = JSON.stringify([{ name: "Old", url: "http://old.example/in" }, { name: "Slack", url: "https://hooks.slack.example/T0" }, { name: 1, url: "https://x.example" }]);
    expect(placeList(json).map((p) => p.name)).toEqual(["Slack"]);
  });

  it("refuses a list with an unusable place, without repeating its address", () => {
    expect(placesProblem(JSON.stringify([{ name: "Slack", url: "https://hooks.slack.example/T0" }]))).toBeNull();
    const bad = placesProblem(JSON.stringify([{ name: "Old", url: "http://old.example/in/secret" }]));
    expect(bad).toBeTruthy();
    expect(bad).not.toContain("secret");
    expect(placesProblem("not json")).toBeTruthy();
    expect(placesProblem(JSON.stringify([{ name: 1, url: "https://x.example" }]))).toBeTruthy();
  });
});
