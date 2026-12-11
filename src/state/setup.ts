// Adding an account: the provider choice, the browser sign-in and the IMAP form.
// Carries over the old dialog's rules: providers this copy can sign in with, a Gmail app password
// when Google sign-in is not set up, Proton Mail Bridge's servers, one sign-in at a time, and a
// browser sign-in cancelled (by its own request id) when it is abandoned.
import { backend, errorText } from "../backend";
import { emptyForm, gmailAccount, toNewAccount, type SetupForm } from "../lib/setup";
import type { NewAccount, Provider, ServerCertificate } from "../types";
import type { Slice } from "./types";

/** "gmail": a Gmail account with an app password, for a copy without Google sign-in. */
type SetupStep = "choice" | "imap" | "google" | "microsoft" | "gmail";

export interface SetupSlice {
  setupStep: SetupStep;
  setupForm: SetupForm;
  /** The engine's words when the last attempt failed. */
  setupError: string | null;
  setupBusy: boolean;
  /** Microsoft signed in under an address from elsewhere: ask for the Outlook address and sign in again. */
  setupNeedsAddress: boolean;
  /** The browser sign-in under way, which Cancel abandons. */
  setupWaiting: { provider: Provider; requestId: string; cancelling?: boolean } | null;
  /** The browser sign-ins this copy offers; null while asked. */
  setupProviders: Provider[] | null;
  setupProvidersError: string | null;
  /** Certificates the servers presented that no public authority vouches for, waiting for the
   * user to trust or refuse them; null when there is nothing to decide. */
  setupCertificates: ServerCertificates | null;
  /** The certificates the user trusted for these servers (base64 DER), sent with the account. */
  setupTrusted: { incoming?: string; outgoing?: string };
  loadSetupProviders: () => Promise<void>;
  setSetupStep: (step: SetupStep) => void;
  setSetupForm: (form: SetupForm) => void;
  /** Sign in (Google, Microsoft: in the browser) or connect (IMAP, Gmail app password), then sync and open the inbox. */
  connectAccount: () => Promise<void>;
  /** Abandon the browser sign-in. While the engine is already saving it, it cannot be: the wait goes on. */
  cancelSignIn: () => Promise<void>;
  /** Trust the certificates shown and connect again. */
  trustCertificates: () => Promise<void>;
  /** Refuse them: nothing is added. */
  dismissCertificates: () => void;
}

export interface ServerCertificates {
  incoming: ServerCertificate | null;
  outgoing: ServerCertificate | null;
}

/** The account with the certificates the user trusted for its servers. */
function withTrusted(account: NewAccount, trusted: SetupSlice["setupTrusted"]): NewAccount {
  const put = <T extends object>(server: T | null, der?: string) => (server && der ? { ...server, trustedCertificate: der } : server);
  return { ...account, imap: put(account.imap, trusted.incoming), pop3: put(account.pop3, trusted.incoming), smtp: put(account.smtp, trusted.outgoing) };
}

/** Asks the servers for certificates no public authority vouches for; null if there are none. */
async function untrustedCertificates(account: NewAccount): Promise<ServerCertificates | null> {
  const ask = async (server: NewAccount["smtp"], outgoing: boolean) => (server ? backend.serverCertificate(server, outgoing).catch(() => null) : null);
  const [incoming, outgoing] = await Promise.all([ask(account.imap ?? account.pop3, false), ask(account.smtp, true)]);
  return incoming || outgoing ? { incoming, outgoing } : null;
}

/** Part of the engine's sentence for a Microsoft account signed in under an address from elsewhere (src-tauri/src/signin.rs). */
const OUTLOOK_ADDRESS_NEEDED = "Enter its Outlook address";

// Older WebKit has getRandomValues but not randomUUID.
const newRequestId = () => Array.from(crypto.getRandomValues(new Uint8Array(24)), (b) => b.toString(16).padStart(2, "0")).join("");

export const createSetup: Slice<SetupSlice> = (set, get) => ({
  setupStep: "choice",
  setupForm: emptyForm(),
  setupError: null,
  setupBusy: false,
  setupNeedsAddress: false,
  setupWaiting: null,
  setupProviders: null,
  setupProvidersError: null,
  setupCertificates: null,
  setupTrusted: {},
  loadSetupProviders: async () => {
    set({ setupProviders: null, setupProvidersError: null });
    try {
      set({ setupProviders: await backend.signInProviders() });
    } catch (e) {
      set({ setupProvidersError: `Could not check sign-in options: ${errorText(e)}` });
    }
  },
  setSetupStep: (step) => {
    if (get().setupWaiting) return;
    const offered = get().setupProviders;
    // Google without sign-in in this copy: an app password is the way in. Microsoft has no other.
    if (step === "google" && offered && !offered.includes("google")) step = "gmail";
    if (step === "microsoft" && !offered?.includes("microsoft")) return;
    if (step === "google" && !offered) return;
    set({ setupStep: step, setupError: null, setupNeedsAddress: false });
  },
  // A changed form may name other servers: what was trusted no longer applies.
  setSetupForm: (setupForm) => set({ setupForm, setupTrusted: {}, setupCertificates: null }),
  connectAccount: async () => {
    const { setupStep: step, setupForm: form } = get();
    if (get().setupBusy || get().setupWaiting || step === "choice") return;
    let attempt: Promise<{ id: number }>;
    let requestId: string | null = null;
    let typed: NewAccount | null = null;
    if (step === "imap" || step === "gmail") {
      const account = step === "gmail" ? gmailAccount(form) : toNewAccount(form);
      if (typeof account === "string") return set({ setupError: account });
      typed = withTrusted(account, get().setupTrusted);
      attempt = backend.addAccount(typed);
    } else {
      requestId = newRequestId();
      set({ setupWaiting: { provider: step, requestId } });
      const typed = step === "microsoft" && get().setupNeedsAddress ? form.address.trim().toLowerCase() : null;
      attempt = backend.oauthSignIn(step, typed, null, requestId);
    }
    set({ setupBusy: true, setupError: null });
    try {
      const account = await attempt;
      // Cancelled while it finished: the account exists; still show it.
      set({ setupForm: emptyForm(), setupStep: "choice", setupWaiting: null, setupBusy: false, setupNeedsAddress: false });
      await get().refresh();
      get().syncNow();
      // The new account's inbox opens; before its first folders arrive, all inboxes.
      const inbox = get().folders.find((f) => f.accountId === account.id && f.role === "inbox");
      get().selectFolder(inbox?.id ?? -1);
      set({ dialog: null, welcome: false });
    } catch (e) {
      // A sign-in abandoned with Cancel fails on its own; that is not an error to show.
      const now = get().setupWaiting;
      const abandoned = requestId !== null && (now?.requestId !== requestId || !!now?.cancelling);
      const error = errorText(e);
      // A certificate no public authority vouches for, such as one's own server's: show it.
      const certificates = typed && /certificate/i.test(error) ? await untrustedCertificates(typed) : null;
      if (certificates) return set({ setupBusy: false, setupCertificates: certificates });
      set({ setupBusy: false, ...(abandoned ? {} : { setupWaiting: null, setupError: error }) });
      if (!abandoned && error.includes(OUTLOOK_ADDRESS_NEEDED)) set({ setupNeedsAddress: true });
      // Cancelled after all: the cancel itself finishes the return to the choice.
    }
  },
  trustCertificates: async () => {
    const shown = get().setupCertificates;
    if (!shown) return;
    const trusted = { ...get().setupTrusted };
    if (shown.incoming) trusted.incoming = shown.incoming.der;
    if (shown.outgoing) trusted.outgoing = shown.outgoing.der;
    set({ setupTrusted: trusted, setupCertificates: null });
    await get().connectAccount();
  },
  dismissCertificates: () => set({ setupCertificates: null, setupTrusted: {} }),
  cancelSignIn: async () => {
    const waiting = get().setupWaiting;
    if (!waiting || waiting.cancelling) return;
    set({ setupWaiting: { ...waiting, cancelling: true } });
    try {
      await backend.oauthCancelSignIn(waiting.requestId);
      set({ setupWaiting: null, setupBusy: false, setupStep: "choice", setupError: null });
    } catch (e) {
      // The engine is already saving the account: keep waiting for it.
      if (get().setupWaiting?.requestId === waiting.requestId) set({ setupWaiting: { ...waiting, cancelling: false }, setupError: errorText(e) });
    }
  },
});
