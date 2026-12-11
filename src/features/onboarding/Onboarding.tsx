import { useEffect, type ReactNode } from "react";
import { SetupFrame } from "../../patterns/SetupFrame";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { ChoiceRow } from "../../ui/ChoiceRow";
import { NoteLine } from "../../ui/NoteLine";
import { Text } from "../../ui/Text";
import { AccountFields } from "./AccountFields";
import { Field } from "../../ui/Field";
import { Welcome } from "./Welcome";

const PROVIDER_NAME = { google: "Google", microsoft: "Microsoft" } as const;

function Heading({ title, text, nodes }: { title: string; text: string; nodes?: [string, string] }) {
  return (
    <>
      <Text variant="title" as="h1" node={nodes?.[0]}>{title}</Text>
      <Text variant="body" tone="secondary" as="p" node={nodes?.[1]}>{text}</Text>
    </>
  );
}

/** Whether a row can be chosen: the browser sign-ins once this copy says which it offers. Google
 * without sign-in still can, with an app password. */
const offered = (step: "google" | "microsoft" | "imap", providers: string[] | null) => step === "imap" || (providers !== null && (step === "google" || providers.includes(step)));
const offeredText = (step: "google" | "microsoft" | "imap", text: string, providers: string[] | null) =>
  step === "imap" ? text : providers === null ? "Checking sign-in options…" : step === "google" && !providers.includes("google") ? "Gmail with an app password" : step === "microsoft" && !providers.includes("microsoft") ? "Not set up in this copy" : text;

/** The provider choice (D10, 14:1844). */
function Choice({ nodes }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  const rows: [string, string, string, "google" | "microsoft" | "imap", string][] = [
    ["G", "Add Google account", "Gmail or Google Workspace", "google", "14:1848"],
    ["M", "Sign in with Microsoft", "Outlook or Microsoft 365", "microsoft", "14:1857"],
    ["@", "Other email account", "IMAP and SMTP", "imap", "14:1866"],
  ];
  return (
    <>
      <Heading title="Add your email account" text="Choose a provider to get started." nodes={nodes ? ["14:1845", "14:1846"] : undefined} />
      <div data-node={n("14:1847")} className="flex flex-col gap-3 py-3" role="group" aria-label="Email providers">
        {rows.map(([sign, title, text, step, id]) => (
          <ChoiceRow key={step} sign={sign} title={title} text={offeredText(step, text, s.setupProviders)} disabled={!offered(step, s.setupProviders)} node={n(id)} onClick={() => s.setSetupStep(step)} />
        ))}
      </div>
      {s.setupProvidersError && <Banner tone="danger" title="Sign-in options unavailable" text={s.setupProvidersError} action={{ label: "Try again", onClick: () => void s.loadSetupProviders() }} />}
      {s.setupProviders && !s.setupProviders.includes("microsoft") && (
        <Banner tone="info" title="Microsoft sign-in is not set up in this copy" text="Outlook and Microsoft 365 accept only Microsoft's own sign-in." action={{ label: "Set up in Settings", onClick: () => s.setDialog("settings", "accounts") }} />
      )}
      <NoteLine node={n("14:1875")}>AI is optional. You can set it up later.</NoteLine>
      {s.accounts.length > 0 && (
        <div className="flex">
          <Button variant="subtle" iconStart="arrow-left" node={n("14:1881")} onClick={() => (s.setDialog(null), useApp.setState({ welcome: false }))}>
            Back to HankoMail
          </Button>
        </div>
      )}
    </>
  );
}

/** The sign-in form (D21, 33:3088): all servers for IMAP; for a browser sign-in no fields, as the
 * provider's page gives the address and name. */
function SignIn({ nodes }: { nodes?: boolean }) {
  const s = useApp();
  const n = (id: string) => (nodes ? id : undefined);
  const step = s.setupStep;
  const browser = step === "google" || step === "microsoft" ? PROVIDER_NAME[step] : null;
  const gmail = step === "gmail";
  const title = browser ? `Sign in with ${browser}` : gmail ? "Add your Gmail account" : s.accounts.length > 0 ? "Add another email account" : "Add your email account";
  const text = browser ? `Your browser opens ${browser}'s sign-in page. Your address and name come from there.` : gmail ? "This copy has no Google sign-in. Create an app password in your Google account and paste it here." : "For any provider that offers IMAP and SMTP.";
  const waiting = s.setupWaiting;
  let below: ReactNode = null;
  if (waiting)
    below = (
      <Banner tone="info" icon="clock" roomy node={n("33:3248")} title="Waiting for your browser…" text={`Finish signing in with ${PROVIDER_NAME[waiting.provider]} in the browser window that opened, then come back here.`} action={{ label: waiting.cancelling ? "Cancelling…" : "Cancel", onClick: () => void s.cancelSignIn() }} actionVariant="subtle" actionNode={n("33:3256")} />
    );
  return (
    <>
      <Heading title={title} text={text} nodes={nodes ? ["33:3089", "33:3090"] : undefined} />
      <form className="flex flex-col gap-6" onSubmit={(e) => (e.preventDefault(), void s.connectAccount())}>
        {step === "microsoft" && s.setupNeedsAddress && <Field label="Outlook address" type="email" value={s.setupForm.address} autoFocus onChange={(address) => s.setSetupForm({ ...s.setupForm, address })} />}
        {!browser && <AccountFields servers={!gmail} password={gmail ? "App password" : "Password"} nodes={nodes} />}
        <div className="flex items-center gap-3">
          <Button type="submit" variant="primary" size={40} disabled={s.setupBusy} node={n("33:3207")}>{browser ? "Continue in browser" : gmail ? "Add account" : "Connect account"}</Button>
          <Button variant="subtle" iconStart="arrow-left" disabled={!!waiting} node={n("33:3113")} onClick={() => s.setSetupStep("choice")}>Back</Button>
          <span className="min-w-0 flex-1" />
          {!browser && !gmail && <Text variant="small" tone="secondary" node={n("33:3218")}>Servers are filled in when we recognise the address.</Text>}
        </div>
      </form>
      {s.setupError && <Banner tone="danger" node={n("33:3219")} title="Couldn’t sign in" text={s.setupError} action={{ label: "Try again", onClick: () => void s.connectAccount() }} />}
      {below}
    </>
  );
}

/** Adding an account (plan D10, D21): the first one on a first start, another from the account menu. */
export function Onboarding({ nodes }: { nodes?: "setup" | "setup-imap" }) {
  const step = useApp((s) => s.setupStep);
  useEffect(() => {
    const st = useApp.getState();
    // The design frames set their own state, a waiting sign-in included.
    if (!nodes) void st.loadSetupProviders();
    else useApp.setState({ setupProviders: ["google", "microsoft"] });
    // Leaving the set-up abandons a browser sign-in still waiting.
    return () => void (!nodes && useApp.getState().cancelSignIn());
  }, [nodes]);
  const welcome = nodes === "setup" ? { welcome: "14:1806", step: "14:1844" } : nodes ? { welcome: "33:3067", step: "33:3088" } : undefined;
  return (
    <SetupFrame welcome={<Welcome nodes={nodes === "setup"} />} top={step === "choice" ? 180 : 48} nodes={welcome}>
      {step === "choice" ? <Choice nodes={!!nodes} /> : <SignIn nodes={!!nodes} />}
    </SetupFrame>
  );
}
