import { describe, expect, it } from "vitest";
import { emptyForm, toNewAccount, withAddress, withIncoming, withSecurity, type SetupForm } from "./setup";

describe("account set-up form", () => {
  it("fills the servers from the address until the user types one", () => {
    let f = withAddress(emptyForm(), "alex@Northstar.example");
    expect(f.imap.host).toBe("imap.northstar.example");
    expect(f.smtp.host).toBe("smtp.northstar.example");
    f = { ...f, imap: { ...f.imap, host: "mail.example", edited: true } };
    f = withAddress(f, "alex@other.example");
    expect(f.imap.host).toBe("mail.example");
    expect(f.smtp.host).toBe("smtp.other.example");
  });
  it("moves a usual port with the security, keeps a typed one", () => {
    const f = emptyForm();
    expect(withSecurity(f.smtp, "starttls", "smtp").port).toBe("587");
    expect(withSecurity({ ...f.smtp, port: "2525" }, "starttls", "smtp").port).toBe("2525");
  });
  it("checks before adding", () => {
    expect(toNewAccount(emptyForm())).toBe("Enter a full email address.");
    const f = { ...withAddress(emptyForm(), "a@b.example"), password: "pw" };
    expect(toNewAccount({ ...f, imap: { ...f.imap, port: "0" } })).toBe("Enter a port between 1 and 65535.");
    const ok = toNewAccount(f);
    expect(typeof ok).toBe("object");
    expect(ok).toMatchObject({ address: "a@b.example", imap: { host: "imap.b.example", port: 993, username: "a@b.example" } });
  });
});

describe("set-up rules carried over from the old dialog", () => {
  it("sends a Proton address through Proton Mail Bridge on this computer", async () => {
    const { withAddress, emptyForm, toNewAccount } = await import("./setup");
    const f = { ...withAddress(emptyForm(), "me@proton.me"), password: "bridge" };
    expect(f.imap).toMatchObject({ host: "127.0.0.1", port: "1143", security: "none" });
    expect(toNewAccount(f)).toMatchObject({ imap: { host: "127.0.0.1", port: 1143, security: "none" } });
  });
  it("refuses a password for an Outlook address, and no encryption away from this computer", async () => {
    const { withAddress, emptyForm, toNewAccount } = await import("./setup");
    expect(toNewAccount({ ...withAddress(emptyForm(), "me@outlook.com"), password: "x" })).toMatch(/Sign in with Microsoft/);
    const f = { ...withAddress(emptyForm(), "me@example.org"), password: "x" };
    expect(toNewAccount({ ...f, imap: { ...f.imap, security: "none" } })).toMatch(/only allowed to a server on this computer/);
  });
});

describe("guessHost", () => {
  it("suggests imap.<domain> and smtp.<domain>", async () => {
    const { guessHost } = await import("./setup");
    expect(guessHost(" Katy@Work.com ", "imap")).toBe("imap.work.com");
    expect(guessHost("katy", "imap")).toBe("");
    expect(guessHost("katy@work.com", "smtp")).toBe("smtp.work.com");
  });
});

describe("POP3 set-up", () => {
  it("guesses pop.<domain> on port 995 over TLS and sends it as the incoming server", async () => {
    const { withAddress, withIncoming, emptyForm, toNewAccount } = await import("./setup");
    const f = { ...withIncoming(withAddress(emptyForm(), "a@b.example"), "pop3"), password: "pw" };
    expect(f.imap).toMatchObject({ host: "pop.b.example", port: "995", security: "tls" });
    expect(toNewAccount(f)).toMatchObject({ imap: null, pop3: { host: "pop.b.example", port: 995, security: "tls" } });
    expect(withIncoming(f, "imap").imap).toMatchObject({ host: "imap.b.example", port: "993" });
  });
  it("refuses POP3 without TLS", async () => {
    const { withAddress, withIncoming, emptyForm, toNewAccount } = await import("./setup");
    const f = { ...withIncoming(withAddress(emptyForm(), "a@b.example"), "pop3"), password: "pw" };
    expect(toNewAccount({ ...f, imap: { ...f.imap, security: "starttls" } })).toMatch(/only with TLS/);
  });
  it("an IMAP account sends no POP3 server", async () => {
    const { withAddress, emptyForm, toNewAccount } = await import("./setup");
    expect(toNewAccount({ ...withAddress(emptyForm(), "a@b.example"), password: "pw" })).toMatchObject({ pop3: null });
  });
});

describe("login username (issue 10)", () => {
  const filled = () => ({ ...withAddress(emptyForm(), "ann@b.example"), password: "pw" });

  it("signs in with the address when no username is typed", () => {
    expect(toNewAccount(filled())).toMatchObject({ imap: { username: "ann@b.example" }, smtp: { username: "ann@b.example" } });
  });

  it("signs in with a typed username, and outgoing follows the incoming one", () => {
    expect(toNewAccount({ ...filled(), username: " ann " })).toMatchObject({ imap: { username: "ann" }, smtp: { username: "ann" } });
  });

  it("can sign in to the outgoing server with its own username", () => {
    expect(toNewAccount({ ...filled(), username: "ann", smtpUsername: "ann-out" })).toMatchObject({ imap: { username: "ann" }, smtp: { username: "ann-out" } });
  });

  it("keeps the typed usernames when the address or the incoming kind changes", () => {
    let f: SetupForm = { ...filled(), username: "ann", smtpUsername: "ann-out" };
    f = withIncoming(withAddress(f, "ann@c.example"), "pop3");
    expect(toNewAccount(f)).toMatchObject({ pop3: { username: "ann" }, smtp: { username: "ann-out" } });
  });
});
