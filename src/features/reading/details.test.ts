import { describe, expect, it } from "vitest";
import type { MessageDetail } from "../../types";
import { detailsOf } from "./details";

const m = {
  fromName: "Prompt Guy",
  fromAddress: "promptguy1@substack.com",
  toAddresses: "Me <me@example.com>",
  ccAddresses: "",
  subject: "How to build your first SaaS tool",
  date: Date.UTC(2026, 11, 11, 9, 32) / 1000,
  unsubscribeTo: "substack.com",
  auth: "id=mx;spf=pass;dkim=pass;dmarc=pass",
} as MessageDetail;

describe("message details", () => {
  it("lists the headers a reader asks about, leaving out what the message lacks", () => {
    const rows = detailsOf(m, "mx");
    expect(rows.map((r) => r.label)).toEqual(["from", "to", "date", "subject", "mailing list", "sender check"]);
    expect(rows[0].value).toBe("Prompt Guy <promptguy1@substack.com>");
    expect(rows[1].value).toBe("Me <me@example.com>");
    expect(rows[5].value).toBe("Confirmed by your mail server");
  });

  it("shows cc and a failed or missing sender check", () => {
    const rows = detailsOf({ ...m, ccAddresses: "Ann <ann@example.com>", unsubscribeTo: null, auth: "id=mx;dmarc=fail" }, "mx");
    expect(rows.find((r) => r.label === "cc")?.value).toBe("Ann <ann@example.com>");
    expect(rows.find((r) => r.label === "mailing list")).toBeUndefined();
    expect(rows.find((r) => r.label === "sender check")?.value).toBe("Failed: the sender may be forged");
    expect(detailsOf({ ...m, auth: null }, "mx").find((r) => r.label === "sender check")?.value).toBe("Not checked");
  });
});
