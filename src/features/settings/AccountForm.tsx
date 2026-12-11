import { useEffect, useState } from "react";
import { Card } from "../../patterns/Card";
import { FormRow } from "../../patterns/FormRow";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Field } from "../../ui/Field";
import { Select } from "../../ui/Select";
import { Text } from "../../ui/Text";
import type { Account, AccountUpdate, Security, ServerSettings } from "../../types";

// Edit an account (26:2173): name, servers, password and signature. Save sends what changed (an
// empty password keeps the saved one); the engine proves a changed sign-in before it keeps it.
// Its refusals show on the field they are about.

const SECURITY: { value: Security; label: string }[] = [
  { value: "tls", label: "TLS" },
  { value: "starttls", label: "STARTTLS" },
  { value: "none", label: "None" },
];
type Server = { host: string; port: string; security: Security };
const toForm = (s: ServerSettings | null, port: number): Server => ({ host: s?.host ?? "", port: String(s?.port ?? port), security: s?.security ?? "tls" });
const toServer = (f: Server, saved: ServerSettings | null): ServerSettings | null =>
  f.host.trim() ? { host: f.host.trim(), port: Number(f.port) || 0, security: f.security, username: saved?.username ?? "" } : saved;

type Problem = { field: "name" | "password" | "imap" | "smtp" | "form"; text: string };
/** Which field an engine message is about. */
function placeOf(text: string): Problem {
  if (/password|sign in|log ?in|authenticat/i.test(text)) return { field: "password", text };
  if (/outgoing|smtp/i.test(text)) return { field: "smtp", text };
  if (/incoming|imap/i.test(text)) return { field: "imap", text };
  if (/name/i.test(text)) return { field: "name", text };
  return { field: "form", text };
}

export function AccountForm({ account: a, nodes }: { account: Account; nodes?: boolean }) {
  const s = useApp();
  const [name, setName] = useState(a.displayName);
  const [imap, setImap] = useState(() => toForm(a.imap, 993));
  const [smtp, setSmtp] = useState(() => toForm(a.smtp, 465));
  const [password, setPassword] = useState("");
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState<"save" | "test" | null>(null);
  const progress = s.progress[a.id];
  // A test is answered by the account's next sync report.
  useEffect(() => {
    if (busy !== "test" || !progress || progress.phase === "folders") return;
    setBusy(null);
    if (progress.phase === "error") setProblem(placeOf(progress.message));
  }, [busy, progress]);

  const fixed = a.oauth; // Google and Microsoft choose the servers and sign in in the browser.
  const defaults = s.signatureDefaults.find((d) => d.accountId === a.id);
  const signature = String(defaults?.newId ?? "");
  const save = async () => {
    setBusy("save");
    setProblem(null);
    const update: AccountUpdate = { displayName: name.trim(), password, imap: toServer(imap, a.imap), smtp: toServer(smtp, a.smtp) };
    const refused = await s.saveAccount(a.id, update);
    setBusy(null);
    if (refused) setProblem(placeOf(refused));
    else {
      setPassword("");
      s.showToast(`${name.trim()} saved`);
    }
  };
  const err = (f: Problem["field"]) => (problem?.field === f ? problem.text : undefined);
  const server = (label: string, v: Server, set: (v: Server) => void, which: "imap" | "smtp") => (
    <div className="flex gap-4">
      <div className="min-w-0 flex-[2.5]">
        <Field label={label} value={v.host} onChange={(host) => set({ ...v, host })} disabled={fixed || which === "imap"} placeholder={fixed ? `Chosen by ${a.kind === "gmail" ? "Google" : "Microsoft"}` : undefined} error={err(which)} />
      </div>
      <div className="min-w-0 flex-1">
        <Field label="Port" type="number" value={v.port} onChange={(port) => set({ ...v, port })} disabled={fixed} />
      </div>
      <div className="min-w-0 flex-1">
        <Select label="Security" value={v.security} options={SECURITY} onChange={(security) => set({ ...v, security })} disabled={fixed} />
      </div>
    </div>
  );
  return (
    <Card form node={nodes ? "26:2173" : undefined}>
      <FormRow node={nodes ? "26:2174" : undefined}>
        <Field label="Name shown to recipients" value={name} onChange={setName} error={err("name")} />
        <Field label="Email address" value={a.address} onChange={() => {}} disabled />
      </FormRow>
      {server("Incoming server (IMAP)", imap, setImap, "imap")}
      {server("Outgoing server (SMTP)", smtp, setSmtp, "smtp")}
      <FormRow>
        <Field label="Password" type="password" value={password} onChange={setPassword} placeholder={fixed ? "Signed in with the browser" : "Saved · type to change"} disabled={fixed} error={err("password")} />
        <Select
          label="Signature"
          value={signature}
          options={[{ value: "", label: "None" }, ...s.signatures.map((x) => ({ value: String(x.id), label: x.name }))]}
          onChange={(v) => void s.setSignatureDefaults({ accountId: a.id, newId: v ? Number(v) : null, replyId: defaults?.replyId ?? (v ? Number(v) : null) })}
        />
      </FormRow>
      <div data-node={nodes ? "26:2250" : undefined} className="flex h-10 items-center gap-3">
        <Button variant="primary" onClick={() => void save()} disabled={busy !== null}>{busy === "save" ? "Saving…" : "Save changes"}</Button>
        <Button onClick={() => (setProblem(null), setBusy("test"), void s.retryAccount(a.id))} disabled={busy !== null}>{busy === "test" ? "Testing…" : "Test connection"}</Button>
        <span className="flex-1" />
        {problem?.field === "form" ? <Text variant="small" tone="danger">{problem.text}</Text> : <Text variant="small" tone="secondary">Passwords are kept in your system keychain, not in HankoMail’s files.</Text>}
      </div>
    </Card>
  );
}
