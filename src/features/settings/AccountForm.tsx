import { useEffect, useState } from "react";
import { Card } from "../../patterns/Card";
import { FormRow } from "../../patterns/FormRow";
import { useApp } from "../../state";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Field } from "../../ui/Field";
import { Select } from "../../ui/Select";
import { Text } from "../../ui/Text";
import type { Account, AccountUpdate, Pop3Settings, Security, ServerSettings } from "../../types";

// Edit an account: name, servers, password and signature. Save sends what changed (an
// empty password keeps the saved one); the engine proves a changed sign-in before it keeps it.
// Its refusals show on the field they are about.

const SECURITY: { value: Security; label: string }[] = [
  { value: "tls", label: "TLS" },
  { value: "starttls", label: "STARTTLS" },
  { value: "none", label: "None" },
];
type Server = { host: string; port: string; security: Security; username: string };
const toForm = (s: ServerSettings | null, port: number): Server => ({ host: s?.host ?? "", port: String(s?.port ?? port), security: s?.security ?? "tls", username: s?.username ?? "" });
/** `login`: the username when none is typed or saved (the incoming one, else the address). */
const toServer = (f: Server, saved: ServerSettings | null, login: string): ServerSettings | null =>
  f.host.trim() ? { host: f.host.trim(), port: Number(f.port) || 0, security: f.security, username: f.username.trim() || saved?.username || login } : saved;

type Problem = { field: "name" | "password" | "imap" | "smtp" | "form"; text: string };
/** Which field an engine message is about. */
function placeOf(text: string): Problem {
  if (/password|sign in|log ?in|authenticat/i.test(text)) return { field: "password", text };
  if (/outgoing|smtp/i.test(text)) return { field: "smtp", text };
  if (/incoming|imap/i.test(text)) return { field: "imap", text };
  if (/name/i.test(text)) return { field: "name", text };
  return { field: "form", text };
}

export function AccountForm({ account: a }: { account: Account }) {
  const s = useApp();
  const [name, setName] = useState(a.name);
  const [imap, setImap] = useState(() => toForm(a.imap, 993));
  const [smtp, setSmtp] = useState(() => toForm(a.smtp, 465));
  const [password, setPassword] = useState("");
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState<"save" | "test" | null>(null);
  const [pop3, setPop3] = useState<Pop3Settings | null>(null);
  const isPop3 = a.kind === "pop3";
  // The POP3 server and its choice are not on Account: the form asks for them.
  useEffect(() => {
    if (!isPop3) return;
    let live = true;
    void s.pop3Settings(a.id).then((p) => {
      if (!live || !p) return;
      setPop3(p);
      setImap(toForm(p.server, 995));
    });
    return () => void (live = false);
  }, [a.id, isPop3, s.pop3Settings]);
  const deleteFromServer = async (on: boolean) => {
    if (pop3 && (await s.setDeleteFromServer(a.id, on))) setPop3({ ...pop3, deleteFromServer: on });
  };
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
    const login = imap.username.trim() || a.address;
    const update: AccountUpdate = { displayName: a.displayName, password, imap: isPop3 ? null : toServer(imap, a.imap, login), smtp: toServer(smtp, a.smtp, login) };
    const refused = await s.saveAccount(a.id, update);
    if (!refused && name.trim() !== a.name) await s.saveAccountName(a.id, "name", name);
    setBusy(null);
    if (refused) setProblem(placeOf(refused));
    else {
      setPassword("");
      s.showToast(`${name.trim()} saved`);
    }
  };
  const err = (f: Problem["field"]) => (problem?.field === f ? problem.text : undefined);
  // The incoming login is fixed, as its server is: the engine keeps the mailbox it signed in to.
  const server = (label: string, v: Server, set: (v: Server) => void, which: "imap" | "smtp") => (
    <div className="flex flex-col gap-4">
    <div className="flex gap-4">
      <div className="min-w-0 flex-[2.5]">
        <Field label={label} value={v.host} onChange={(host) => set({ ...v, host })} disabled={fixed || which === "imap"} placeholder={fixed ? `Chosen by ${a.kind === "gmail" ? "Google" : "Microsoft"}` : undefined} error={err(which)} />
      </div>
      <div className="min-w-0 flex-1">
        <Field label="Port" type="number" value={v.port} onChange={(port) => set({ ...v, port })} disabled={fixed || (isPop3 && which === "imap")} />
      </div>
      <div className="min-w-0 flex-1">
        <Select label="Security" value={v.security} options={SECURITY} onChange={(security) => set({ ...v, security })} disabled={fixed || (isPop3 && which === "imap")} />
      </div>
    </div>
    <Field label={which === "imap" ? "Incoming username" : "Outgoing username"} value={v.username} onChange={(username) => set({ ...v, username })} disabled={fixed || which === "imap"} placeholder={which === "imap" ? a.address : "Same as incoming username"} />
    </div>
  );
  return (
    <Card form>
      <FormRow>
        <Field label="Account name" value={name} onChange={setName} error={err("name")} />
        <Field label="Email address" value={a.address} onChange={() => {}} disabled />
      </FormRow>
      {server(isPop3 ? "Incoming server (POP3)" : "Incoming server (IMAP)", imap, setImap, "imap")}
      {server("Outgoing server (SMTP)", smtp, setSmtp, "smtp")}
      {isPop3 && (
        <div className="flex items-start gap-3">
          <Checkbox label="When I delete a message here, also delete it from the server" checked={pop3?.deleteFromServer ?? false} onChange={(on) => void deleteFromServer(on)} />
          <div className="flex flex-col gap-1">
            <Text variant="small">When I delete a message here, also delete it from the server</Text>
            <Text variant="small" tone="secondary">Mail you move to Trash is removed from the server at the next check, including what is in Trash already when you turn this on.</Text>
          </div>
        </div>
      )}
      <FormRow>
        <Field label="Password" type="password" value={password} onChange={setPassword} placeholder={fixed ? "Signed in with the browser" : "Saved · type to change"} disabled={fixed} error={err("password")} />
        <Select
          label="Signature"
          value={signature}
          options={[{ value: "", label: "None" }, ...s.signatures.map((x) => ({ value: String(x.id), label: x.name }))]}
          onChange={(v) => void s.setSignatureDefaults({ accountId: a.id, newId: v ? Number(v) : null, replyId: defaults?.replyId ?? (v ? Number(v) : null) })}
        />
      </FormRow>
      <div className="flex h-10 items-center gap-3">
        <Button variant="primary" onClick={() => void save()} disabled={busy !== null}>{busy === "save" ? "Saving…" : "Save changes"}</Button>
        <Button onClick={() => (setProblem(null), setBusy("test"), void s.retryAccount(a.id))} disabled={busy !== null}>{busy === "test" ? "Testing…" : "Test connection"}</Button>
        {/* Whatever went wrong, an account that signs in with the browser can always do so again. */}
        {fixed && <Button onClick={() => void s.reconnectAccount(a.id)} disabled={busy !== null}>Sign in again</Button>}
        <span className="flex-1" />
        {problem?.field === "form" ? <Text variant="small" tone="danger">{problem.text}</Text>
          : problem === null && progress?.phase === "error" && progress.message ? <Text variant="small" tone="warning" twoLines>{progress.message}</Text>
          : <Text variant="small" tone="secondary">Passwords are kept in your system keychain, not in HankoMail’s files.</Text>}
      </div>
    </Card>
  );
}
