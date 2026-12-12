import { useEffect, type ReactNode } from "react";
import { SetupFrame } from "../../patterns/SetupFrame";
import { useApp } from "../../state";
import { Banner } from "../../ui/Banner";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Icon } from "../../ui/Icon";
import { Well } from "../../ui/Well";
import { ChoiceRow } from "../../ui/ChoiceRow";
import { NoteLine } from "../../ui/NoteLine";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { CodeText } from "../../ui/CodeText";
import { AccountFields } from "./AccountFields";
import { Field } from "../../ui/Field";
import { Welcome } from "./Welcome";

const PROVIDER_NAME = { google: "Google", microsoft: "Microsoft" } as const;

function Heading({ title, text }: { title: string; text: string }) {
  return (
    <>
      <Text variant="title" as="h1">{title}</Text>
      <Text variant="body" tone="secondary" as="p">{text}</Text>
    </>
  );
}

/** Whether a row can be chosen: the browser sign-ins once this copy says which it offers. Google
 * without sign-in still can, with an app password. */
const offered = (step: "google" | "microsoft" | "imap", providers: string[] | null) => step === "imap" || (providers !== null && (step === "google" || providers.includes(step)));
const offeredText = (step: "google" | "microsoft" | "imap", text: string, providers: string[] | null) =>
  step === "imap" ? text : providers === null ? "Checking sign-in options…" : step === "google" && !providers.includes("google") ? "Gmail with an app password" : step === "microsoft" && !providers.includes("microsoft") ? "Not set up in this copy" : text;

/** The provider choice. */
function Choice() {
  const s = useApp();
  const rows: [string, string, string, "google" | "microsoft" | "imap"][] = [
    ["G", "Add Google account", "Gmail or Google Workspace", "google"],
    ["M", "Sign in with Microsoft", "Outlook or Microsoft 365", "microsoft"],
    ["@", "Other email account", "IMAP or POP3, and SMTP", "imap"],
  ];
  return (
    <>
      <Heading title="Add your email account" text="Choose a provider to get started." />
      <div className="flex flex-col gap-3 py-3" role="group" aria-label="Email providers">
        {rows.map(([sign, title, text, step]) => (
          <ChoiceRow key={step} sign={sign} title={title} text={offeredText(step, text, s.setupProviders)} disabled={!offered(step, s.setupProviders)} onClick={() => s.setSetupStep(step)} />
        ))}
      </div>
      {s.setupProviders?.includes("google") && <div className="px-1"><TextButton link label="Use a Gmail app password" onClick={() => s.setSetupStep("gmail")} /></div>}
      {s.setupProvidersError && <Banner tone="danger" title="Sign-in options unavailable" text={s.setupProvidersError} action={{ label: "Try again", onClick: () => void s.loadSetupProviders() }} />}
      {s.setupProviders && !s.setupProviders.includes("microsoft") && (
        <Banner tone="info" title="Microsoft sign-in is not set up in this copy" text="Outlook and Microsoft 365 accept only Microsoft's own sign-in." action={{ label: "Set up in Settings", onClick: () => s.setDialog("settings", "accounts") }} />
      )}
      <NoteLine>AI is optional. You can set it up later.</NoteLine>
      {s.accounts.length > 0 && (
        <div className="flex">
          <Button variant="subtle" iconStart="arrow-left" onClick={() => (s.setDialog(null), useApp.setState({ welcome: false }))}>
            Back to HankoMail
          </Button>
        </div>
      )}
    </>
  );
}

/** The sign-in form: all servers for IMAP; for a browser sign-in no fields, as the
 * provider's page gives the address and name. */
function SignIn() {
  const s = useApp();
  const step = s.setupStep;
  const browser = step === "google" || step === "microsoft" ? PROVIDER_NAME[step] : null;
  const gmail = step === "gmail";
  const title = browser ? `Sign in with ${browser}` : gmail ? "Add your Gmail account" : s.accounts.length > 0 ? "Add another email account" : "Add your email account";
  const text = browser ? `Your browser opens ${browser}'s sign-in page. Your address and name come from there.` : gmail ? "Turn on 2-Step Verification, create an app password at myaccount.google.com/apppasswords and paste it here." : "For any provider that offers IMAP and SMTP.";
  const waiting = s.setupWaiting;
  let below: ReactNode = null;
  if (waiting)
    below = (
      <Banner tone="info" icon="clock" roomy title="Waiting for your browser…" text={`Finish signing in with ${PROVIDER_NAME[waiting.provider]} in the browser window that opened, then come back here.`} action={{ label: waiting.cancelling ? "Cancelling…" : "Cancel", onClick: () => void s.cancelSignIn() }} actionVariant="subtle" />
    );
  return (
    <>
      <Heading title={title} text={text} />
      <form className="flex flex-col gap-6" onSubmit={(e) => (e.preventDefault(), void s.connectAccount())}>
        {step === "microsoft" && s.setupNeedsAddress && <Field label="Outlook address" type="email" value={s.setupForm.address} autoFocus onChange={(address) => s.setSetupForm({ ...s.setupForm, address })} />}
        {!browser && <AccountFields servers={!gmail} password={gmail ? "App password" : "Password"} />}
        <div className="flex items-center gap-3">
          <Button type="submit" variant="primary" size={40} disabled={s.setupBusy}>{browser ? "Continue in browser" : gmail ? "Add account" : "Connect account"}</Button>
          <Button variant="subtle" iconStart="arrow-left" disabled={!!waiting} onClick={() => s.setSetupStep("choice")}>Back</Button>
        </div>
      </form>
      {s.setupCertificates && <CertificateWarning />}
      {s.setupError && <Banner tone="danger" title="Couldn’t sign in" text={s.setupError} action={{ label: "Try again", onClick: () => void s.connectAccount() }} />}
      {below}
    </>
  );
}

/** A server's certificate that no public authority vouches for, such as one's own server's:
 * the user trusts exactly this certificate for this account, or the account is not added. */
function CertificateWarning() {
  const s = useApp();
  const shown = s.setupCertificates;
  if (!shown) return null;
  const { incoming, outgoing } = shown;
  const imap = s.setupForm.imap.host.trim();
  const smtp = s.setupForm.smtp.host.trim();
  const hosts = [...new Set([incoming && imap, outgoing && smtp].filter((x) => !!x))];
  // One certificate for both servers, as a mail bridge has, is shown once.
  const certificates =
    incoming && incoming.fingerprint === outgoing?.fingerprint
      ? [{ use: "Incoming and outgoing mail", host: hosts.join(", "), cert: incoming }]
      : [
          incoming && { use: "Incoming mail", host: imap, cert: incoming },
          outgoing && { use: "Outgoing mail", host: smtp, cert: outgoing },
        ].filter((x) => !!x);
  const label = "Trust this server’s certificate?";
  return (
    <Dialog open onClose={s.dismissCertificates} label={label} width={480}>
      <div className="flex flex-col gap-4 p-6">
        <div className="flex items-center gap-3">
          <Icon name="alert-triangle" size={20} tone="warning" />
          <Text variant="subject" as="h2">{label}</Text>
        </div>
        <Text variant="body" tone="secondary" as="p">
          No public authority vouches for {hosts.join(" or ")}. Trust it only if it is your own server, or your provider gave you this fingerprint. Anyone else could be listening in.
        </Text>
        {certificates.map(({ use, host, cert }) => (
          <Well key={use} tone="subtle">
            <Text variant="small" tone="secondary">{`${use} · ${host} · SHA-256`}</Text>
            <CodeText>{cert.fingerprint}</CodeText>
          </Well>
        ))}
        <div className="flex justify-end gap-2">
          <Button variant="subtle" onClick={s.dismissCertificates}>Don’t trust</Button>
          <Button variant="primary" onClick={() => void s.trustCertificates()}>Trust and continue</Button>
        </div>
      </div>
    </Dialog>
  );
}

/** Adding an account: the first one on a first start, another from the account menu. */
export function Onboarding() {
  const step = useApp((s) => s.setupStep);
  useEffect(() => {
    void useApp.getState().loadSetupProviders();
    // Leaving the set-up abandons a browser sign-in still waiting.
    return () => void useApp.getState().cancelSignIn();
  }, []);
  return (
    <SetupFrame welcome={<Welcome />} top={step === "choice" ? 180 : 48}>
      {step === "choice" ? <Choice /> : <SignIn />}
    </SetupFrame>
  );
}
