import { describe, expect, it } from "vitest";
import type { MeaningModel, MeaningStatus } from "../../../types";
import { buildAgain, chooseQuestion, filesForServer, hereHost, megabytes, modelName, readFiles, removeAll, tokens } from "./meaningWords";

const status: MeaningStatus = { state: "ready", model: "server", modelHere: false, downloadBytes: 0, downloaded: 0, indexed: 52_300, total: 52_300, diskBytes: 198_000_000, error: null, next: null, server: "vectors.example", slowProcessor: false, vectorsHere: true, filesAgreed: false };
const models = [["basic", 30_900_000], ["standard", 135_429_554], ["advanced", 578_900_000]].map(([id, bytes]) => ({ id, bytes, languages: id === "basic" ? "english" : "many", licence: "MIT", here: false, recommended: id === "standard" })) as MeaningModel[];
const estimate = { messages: 52_100, tokens: 18_200_000 };
const at = (address: string) => ({ kind: "server" as const, address, model: "small-embedding", key: null });
const said = (a: { title: string; intro?: string; facts: { text: string }[]; confirm: string }) => [a.title, a.intro, ...a.facts.map((f) => f.text), a.confirm].join("\n");
/** Every dialog that names a server, for one host. */
const serverQuestions = (address: string, host: string, files: boolean) => [
  chooseQuestion({ choice: at(address), estimate }, { ...status, state: "off" }, models, files),
  buildAgain({ ...status, server: host }, estimate),
  buildAgain({ ...status, server: host }, null),
  filesForServer(host),
  readFiles("ai.example", host),
].map(said);

describe("what the dialogs of search by meaning say", () => {
  it.each(["localhost:11434", "localhost", "127.0.0.1:8080", "[::1]:11434"])("says nothing of tokens or a charge for a server on this computer: %s", (host) => {
    for (const files of [true, false]) for (const text of serverQuestions(`http://${host}/v1`, host, files)) expect(text).not.toMatch(/token|charge|price/i);
  });

  it("says that another server may charge, in every one of them", () => {
    for (const text of serverQuestions("https://vectors.example/v1", "vectors.example", true)) {
      expect(text).toContain("vectors.example");
      expect(text).toMatch(/charge/);
    }
  });

  it("tells a host from this computer's own", () => {
    expect(["localhost", "localhost:11434", "127.0.0.1", "[::1]:1", "::1"].map(hereHost)).toEqual([true, true, true, true, true]);
    expect(["localhost.example", "vectors.example:8443", "10.0.0.2", ""].map(hereHost)).toEqual([false, false, false, false]);
  });

  it("downloads nothing for a model that is already here", () => {
    const here = models.map((m) => ({ ...m, here: true }));
    expect(said(chooseQuestion({ choice: { kind: "local", id: "advanced" }, estimate: null }, { ...status, model: "standard", modelHere: true, server: null }, here, false))).toContain("Nothing is downloaded");
  });

  it("says what becomes of the one that is replaced", () => {
    const change = (state: Partial<MeaningStatus>) => said(chooseQuestion({ choice: { kind: "local", id: "standard" }, estimate: null }, { ...status, ...state }, models, false));
    expect(change({})).toContain("When Standard is ready, nothing is sent to vectors.example any more.");
    expect(change({ model: "advanced", modelHere: true, server: null })).toContain("When Standard is ready, Most advanced is deleted.");
    expect(change({ state: "failed" })).toContain("Download Standard?");
  });

  it("names sizes and counts as people do", () => {
    expect([30_900_000, 135_429_554, 578_900_000, 1_240_000_000, 400_000].map(megabytes)).toEqual(["31 MB", "135 MB", "579 MB", "1.2 GB", "1 MB"]);
    expect([18_200_000, 1_240_000, 12_800, 640].map(tokens)).toEqual(["18 million", "1.2 million", "13,000", "640"]);
    expect([modelName("basic"), modelName("advanced")]).toEqual(["Basic", "Most advanced"]);
    expect(said(removeAll({ ...status, model: "standard" }))).toContain("198 MB");
  });
});
