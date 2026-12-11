// Adding an account: the rules carried over from the old dialog's tests (src/features/AddAccount.test.ts,
// removed with it in), now on the store's set-up slice. No browser or provider is contacted.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { backend } from "../backend";
import type { Account, Provider } from "../types";
import { createAppStore } from "./index";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((yes, no) => ((resolve = yes), (reject = no)));
  return { promise, resolve, reject };
}
const account = { id: 1, address: "person@gmail.com", displayName: "Person", kind: "gmail" } as Account;
const settle = () => new Promise((r) => setTimeout(r, 0));

let store: ReturnType<typeof createAppStore>;
let providers: ReturnType<typeof vi.spyOn>;
beforeEach(async () => {
  providers = vi.spyOn(backend, "signInProviders").mockResolvedValue(["google", "microsoft"]);
  vi.spyOn(backend, "oauthCancelSignIn").mockResolvedValue(undefined);
  vi.spyOn(backend, "syncNow").mockResolvedValue(undefined);
  store = createAppStore();
  store.setState({ dialog: "add-account" });
  await store.getState().loadSetupProviders();
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
const s = () => store.getState();
const fill = (patch: Partial<ReturnType<typeof s>["setupForm"]>) => s().setSetupForm({ ...s().setupForm, ...patch });

describe("browser account sign-in", () => {
  it("starts Google sign-in in the browser, once, with a 48-character request id", async () => {
    const signIn = deferred<Account>();
    const oauth = vi.spyOn(backend, "oauthSignIn").mockReturnValue(signIn.promise);
    const add = vi.spyOn(backend, "addAccount");
    s().setSetupStep("google");
    void s().connectAccount();
    void s().connectAccount();
    expect(oauth).toHaveBeenCalledTimes(1);
    // The address and name come from Google's sign-in page, not from a form.
    expect(oauth).toHaveBeenCalledWith("google", null, null, expect.any(String));
    expect(oauth.mock.calls[0][3]).toMatch(/^[a-f0-9]{48}$/);
    expect(add).not.toHaveBeenCalled();
    expect(s().setupWaiting?.provider).toBe("google");
    signIn.resolve(account);
    await vi.waitFor(() => expect(s().dialog).toBeNull());
    expect(backend.syncNow).toHaveBeenCalled();
  });

  it("works on WebKit versions without crypto.randomUUID", async () => {
    vi.stubGlobal("crypto", { getRandomValues: crypto.getRandomValues.bind(crypto) });
    const oauth = vi.spyOn(backend, "oauthSignIn").mockResolvedValue(account);
    s().setSetupStep("google");
    await s().connectAccount();
    expect(oauth.mock.calls[0][3]).toMatch(/^[a-f0-9]{48}$/);
    await vi.waitFor(() => expect(s().dialog).toBeNull());
  });

  it("uses Microsoft's sign-in for Outlook, with no password", async () => {
    const oauth = vi.spyOn(backend, "oauthSignIn").mockResolvedValue({ ...account, address: "person@outlook.com", kind: "outlook" });
    const add = vi.spyOn(backend, "addAccount");
    s().setSetupStep("microsoft");
    await s().connectAccount();
    expect(oauth).toHaveBeenCalledWith("microsoft", null, null, expect.any(String));
    expect(add).not.toHaveBeenCalled();
  });

  it("asks for the Outlook address only when Microsoft signs in under an address from elsewhere", async () => {
    // The engine's sentence, pinned by a test in src-tauri/src/signin.rs.
    const needed = "This Microsoft account signs in with an address that is not its Outlook mailbox. Enter its Outlook address and continue.";
    const oauth = vi.spyOn(backend, "oauthSignIn").mockRejectedValueOnce(needed).mockResolvedValue({ ...account, address: "person@outlook.com", kind: "outlook" });
    s().setSetupStep("microsoft");
    expect(s().setupNeedsAddress).toBe(false);
    await s().connectAccount();
    expect(s().setupNeedsAddress).toBe(true);
    expect(s().setupError).toBe(needed);
    fill({ address: " Person@Outlook.com " });
    await s().connectAccount();
    expect(oauth).toHaveBeenLastCalledWith("microsoft", "person@outlook.com", null, expect.any(String));
    await vi.waitFor(() => expect(s().dialog).toBeNull());
    expect(s().setupNeedsAddress).toBe(false);
  });

  it("does not offer a provider this copy cannot sign in with", async () => {
    providers.mockResolvedValue([]);
    await s().loadSetupProviders();
    s().setSetupStep("microsoft");
    expect(s().setupStep).toBe("choice");
  });

  it("falls back to a Gmail app password when this copy has no Google sign-in", async () => {
    providers.mockResolvedValue([]);
    await s().loadSetupProviders();
    const oauth = vi.spyOn(backend, "oauthSignIn");
    const add = vi.spyOn(backend, "addAccount").mockResolvedValue(account);
    s().setSetupStep("google");
    expect(s().setupStep).toBe("gmail");
    fill({ address: "person@gmail.com", password: "abcd efgh ijkl mnop" });
    await s().connectAccount();
    expect(oauth).not.toHaveBeenCalled();
    expect(add).toHaveBeenCalledWith(expect.objectContaining({ address: "person@gmail.com", password: "abcdefghijklmnop", imap: { host: "imap.gmail.com", port: 993, security: "tls", username: "person@gmail.com" } }));
  });

  it("offers a Gmail app password even when this copy has Google sign-in", async () => {
    providers.mockResolvedValue(["google", "microsoft"]);
    await s().loadSetupProviders();
    const add = vi.spyOn(backend, "addAccount").mockResolvedValue(account);
    s().setSetupStep("gmail");
    expect(s().setupStep).toBe("gmail");
    fill({ address: "person@gmail.com", password: "abcd efgh ijkl mnop" });
    await s().connectAccount();
    expect(add).toHaveBeenCalledWith(expect.objectContaining({ address: "person@gmail.com", imap: expect.objectContaining({ host: "imap.gmail.com" }) }));
  });

  it("waits for the provider list before a browser sign-in can start", async () => {
    const list = deferred<Provider[]>();
    providers.mockReturnValue(list.promise);
    const loading = s().loadSetupProviders();
    s().setSetupStep("google");
    expect(s().setupStep).toBe("choice");
    list.resolve(["microsoft"]);
    await loading;
    s().setSetupStep("microsoft");
    expect(s().setupStep).toBe("microsoft");
  });

  it("says when the sign-in options cannot be checked, and tries again", async () => {
    providers.mockRejectedValueOnce(new Error("Settings unavailable"));
    await s().loadSetupProviders();
    expect(s().setupProvidersError).toBe("Could not check sign-in options: Settings unavailable");
    await s().loadSetupProviders();
    expect(providers).toHaveBeenCalledTimes(3);
    expect(s().setupProviders).toEqual(["google", "microsoft"]);
  });

  it("cancels the exact pending request and ignores its late failure", async () => {
    const signIn = deferred<Account>();
    const cancel = deferred<void>();
    vi.spyOn(backend, "oauthSignIn").mockReturnValue(signIn.promise);
    const stop = vi.spyOn(backend, "oauthCancelSignIn").mockReturnValue(cancel.promise);
    s().setSetupStep("google");
    fill({ address: "person@gmail.com" });
    void s().connectAccount();
    const requestId = s().setupWaiting!.requestId;
    void s().cancelSignIn();
    expect(stop).toHaveBeenCalledWith(requestId);
    expect(s().setupWaiting?.cancelling).toBe(true);
    cancel.resolve();
    await settle();
    expect(s().setupStep).toBe("choice");
    signIn.reject(new Error("Sign-in cancelled."));
    await settle();
    expect(s().setupError).toBeNull();
    expect(s().dialog).toBe("add-account");
  });

  it("keeps waiting when the sign-in is already being saved and cannot be cancelled", async () => {
    const signIn = deferred<Account>();
    vi.spyOn(backend, "oauthSignIn").mockReturnValue(signIn.promise);
    vi.spyOn(backend, "oauthCancelSignIn").mockRejectedValue(new Error("Sign-in is finishing. Please wait."));
    s().setSetupStep("google");
    fill({ address: "person@gmail.com" });
    void s().connectAccount();
    await s().cancelSignIn();
    expect(s().setupError).toBe("Sign-in is finishing. Please wait.");
    expect(s().setupWaiting).not.toBeNull();
    signIn.resolve(account);
    await vi.waitFor(() => expect(s().dialog).toBeNull());
  });
});

describe("a server certificate that is not publicly trusted", () => {
  const cert = { der: "ZGVy", fingerprint: "AB:CD" };
  const own = () => {
    s().setSetupStep("imap");
    fill({ address: "me@own.test", password: "pw", imap: { host: "mail.own.test", port: "993", security: "tls", edited: true }, smtp: { host: "mail.own.test", port: "465", security: "tls", edited: true } });
  };
  const refused = () => {
    vi.spyOn(backend, "serverCertificate").mockImplementation(async (_server, outgoing) => (outgoing ? null : cert));
    return vi.spyOn(backend, "addAccount").mockRejectedValueOnce(new Error("invalid peer certificate: UnknownIssuer"));
  };

  it("is shown for the user to decide, in place of the error", async () => {
    own();
    refused();
    await s().connectAccount();
    expect(s().setupCertificates).toEqual({ incoming: cert, outgoing: null });
    expect(s().setupError).toBeNull();
    expect(backend.serverCertificate).toHaveBeenCalledWith(expect.objectContaining({ host: "mail.own.test", port: 993 }), false);
  });

  it("once accepted, is trusted for that server and the account is added", async () => {
    own();
    const add = refused().mockResolvedValueOnce(account);
    await s().connectAccount();
    await s().trustCertificates();
    expect(add).toHaveBeenCalledTimes(2);
    expect(add.mock.calls[1][0].imap).toEqual(expect.objectContaining({ trustedCertificate: "ZGVy" }));
    expect(add.mock.calls[1][0].smtp?.trustedCertificate).toBeUndefined();
    await vi.waitFor(() => expect(s().dialog).toBeNull());
  });

  it("once refused, is dropped and nothing is added", async () => {
    own();
    const add = refused();
    await s().connectAccount();
    s().dismissCertificates();
    expect(s().setupCertificates).toBeNull();
    expect(add).toHaveBeenCalledTimes(1);
    // A changed server forgets what was trusted.
    fill({ imap: { host: "other.own.test", port: "993", security: "tls", edited: true } });
    expect(s().setupTrusted).toEqual({});
  });
});
