import { describe, expect, it } from "vitest";
import { needsSignIn } from "./signIn";

describe("needsSignIn", () => {
  it("recognizes a revoked grant but leaves temporary renewal failures to sync", () => {
    expect(needsSignIn("The server did not accept the sign-in.")).toBe(true);
    for (const provider of ["Google", "Microsoft"]) {
      expect(needsSignIn(`${provider} no longer accepts the saved sign-in for this account. Remove the account and add it again.`)).toBe(true);
    }
    expect(needsSignIn("The refresh token request timed out.")).toBe(false);
  });
  it("does not mistake an interrupted login or a rejected access token for a lost grant", () => {
    expect(needsSignIn("The server did not accept the sign-in: connection lost")).toBe(false);
    expect(needsSignIn("The server did not accept the browser sign-in: io: timed out")).toBe(false);
    expect(needsSignIn("The server did not accept the browser sign-in: NO AUTHENTICATE failed.")).toBe(false);
  });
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
