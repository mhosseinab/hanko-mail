import { describe, expect, it } from "vitest";
import { needsSignIn } from "./signIn";

describe("needsSignIn", () => {
  it("knows the engine's refused sign-ins", () => {
    expect(needsSignIn("The server did not accept the sign-in: NO [AUTHENTICATIONFAILED]")).toBe(true);
    expect(needsSignIn("The server did not accept the browser sign-in: expired")).toBe(true);
    expect(needsSignIn("Mail access was not granted. Sign in again and allow reading and sending mail.")).toBe(true);
  });
  it("leaves other failures alone", () => {
    expect(needsSignIn("Connecting to imap.example timed out.")).toBe(false);
    expect(needsSignIn(null)).toBe(false);
  });
});
