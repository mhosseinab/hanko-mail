import { describe, expect, it } from "vitest";
import { entryName, initialsOf, matchesSender, senderEntry, senderList, toggleSender } from "./senders";

describe("sender lists", () => {
  it("match an address in any case, or a domain with its subdomains", () => {
    const list = ["lena@work.example", "@studio.example"];
    expect(matchesSender(list, "Lena@Work.example")).toBe(true);
    expect(matchesSender(list, "kai@eu.studio.example")).toBe(true);
    expect(matchesSender(list, "ann@work.example")).toBe(false);
    expect(matchesSender(list, "x@notstudio.example")).toBe(false);
  });
  it("read a stored list and ignore anything else", () => {
    expect(senderList('["a@b.example", 3]')).toEqual(["a@b.example"]);
    expect(senderList("nonsense")).toEqual([]);
    expect(senderList(undefined)).toEqual([]);
  });
  it("toggle an address in and out, lowercased", () => {
    expect(toggleSender([], "Lena@Work.example")).toEqual(["lena@work.example"]);
    expect(toggleSender(["lena@work.example"], "LENA@work.example")).toEqual([]);
  });

  it("taking out a sender covered by a domain takes out what covers it", () => {
    expect(toggleSender(["@studio.example", "ann@x.example"], "kai@studio.example")).toEqual(["ann@x.example"]);
  });
});

describe("entryName", () => {
  it("uses a known name, else one made from the address or the domain", () => {
    expect(entryName("lena.meyer@northstar.example", { "lena.meyer@northstar.example": "Lena M." })).toBe("Lena M.");
    expect(entryName("theo.grant@northstar.example", {})).toBe("Theo Grant");
    expect(entryName("@studio-north.example", {})).toBe("Studio North");
  });
  it("gives two initials, or @ for a domain", () => {
    expect(initialsOf("Lena Meyer", "lena@x.example")).toBe("LM");
    expect(initialsOf("Studio North", "@studio-north.example")).toBe("@");
  });
});

describe("senderEntry", () => {
  it("keeps an address, and stores a domain, typed with or without @, as @domain", () => {
    expect(senderEntry(" Lena@Work.example ")).toBe("lena@work.example");
    expect(senderEntry("@Studio.example")).toBe("@studio.example");
    expect(senderEntry("studio.example")).toBe("@studio.example");
  });
  it("turns down anything that is neither an address nor a domain", () => {
    expect(senderEntry("")).toBeNull();
    expect(senderEntry("lena")).toBeNull();
    expect(senderEntry("lena@")).toBeNull();
    expect(senderEntry("@")).toBeNull();
    expect(senderEntry("a@b@c.example")).toBeNull();
    expect(senderEntry("lena meyer@work.example")).toBeNull();
  });
  it("takes addresses only for a list that has no domains", () => {
    expect(senderEntry("lena@work.example", false)).toBe("lena@work.example");
    expect(senderEntry("studio.example", false)).toBeNull();
    expect(senderEntry("@studio.example", false)).toBeNull();
  });
});

describe("toggleSender with no address", () => {
  it("leaves the list as it is for a message without a sender address", () => {
    expect(toggleSender([], "")).toEqual([]);
    expect(toggleSender(["ann@x.example"], "  ")).toEqual(["ann@x.example"]);
    expect(toggleSender([], "undisclosed")).toEqual([]);
  });
});
