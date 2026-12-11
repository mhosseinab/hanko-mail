import { FormRow } from "../../patterns/FormRow";
import { useApp } from "../../state";
import { withAddress, withIncoming, withSecurity, type ServerForm } from "../../lib/setup";
import { isOnThisComputer } from "../../lib/servers";
import { Field } from "../../ui/Field";
import { Select } from "../../ui/Select";
import { FOCUS } from "../../ui/Button";
import type { Security } from "../../types";

/** Only for a server on this computer (Proton Mail Bridge); the engine refuses it anywhere else. */
const LOCAL: { value: Security; label: string } = { value: "none", label: "None (this computer)" };
const SECURITY: { value: Security; label: string }[] = [
  { value: "tls", label: "TLS" },
  { value: "starttls", label: "STARTTLS" },
];
const INCOMING: { value: "imap" | "pop3"; label: string; hint: string }[] = [
  { value: "imap", label: "IMAP", hint: "Mail stays on the server." },
  { value: "pop3", label: "POP3", hint: "Mail is downloaded to this computer." },
];

/** Only two ways to get mail, so both show at once: a pair of buttons, not a menu. */
function IncomingChoice({ value, onChange }: { value: "imap" | "pop3"; onChange: (v: "imap" | "pop3") => void }) {
  return (
    <div className="flex flex-col gap-1">
      <span id="incoming-mail" className="text-small text-secondary">Incoming mail</span>
      <div role="radiogroup" aria-labelledby="incoming-mail" className="flex w-fit max-w-full rounded-3 border border-border p-[3px]">
        {INCOMING.map((o) => (
          <button key={o.value} type="button" role="radio" aria-checked={o.value === value} onClick={() => onChange(o.value)}
            className={`flex h-8 cursor-pointer items-center rounded-2 px-4 ${o.value === value ? "bg-soft text-brand-text" : "text-primary hover:bg-subtle"} ${FOCUS}`}>
            <span className="text-label">{o.label}</span>
          </button>
        ))}
      </div>
      <span className="text-small text-secondary">{INCOMING.find((o) => o.value === value)?.hint}</span>
    </div>
  );
}

/** The form's fields: name and address; for IMAP also the password and both servers. */
/** `password`: the password field's label, if one is asked for (the Gmail app password has no servers). */
export function AccountFields({ servers, password }: { servers: boolean; password?: string }) {
  const form = useApp((s) => s.setupForm);
  const set = useApp((s) => s.setSetupForm);
  const server = (p: "imap" | "smtp", label: string) => {
    const s = form[p];
    const pop3 = p === "imap" && form.incoming === "pop3";
    const put = (next: ServerForm) => set({ ...form, [p]: next });
    return (
      <FormRow widths={[undefined, 80, 112]}>
        <Field label={label} value={s.host} onChange={(host) => put({ ...s, host, edited: true })} />
        <Field label="Port" value={s.port} onChange={(port) => put({ ...s, port })} />
        {pop3 ? (
          // POP3 goes over TLS only: nothing to choose, so no menu.
          <Field label="Security" value="TLS" disabled onChange={() => {}} />
        ) : (
          <Select label="Security" value={s.security} options={isOnThisComputer(s.host) || s.security === "none" ? [...SECURITY, LOCAL] : SECURITY} onChange={(v) => put(withSecurity(s, v, p))} />
        )}
      </FormRow>
    );
  };
  return (
    <div className="flex flex-col gap-4">
      <FormRow>
        <Field label="Your name" value={form.name} autoFocus onChange={(name) => set({ ...form, name })} />
        <Field label="Email address" type="email" value={form.address} onChange={(a) => set(withAddress(form, a))} />
      </FormRow>
      {password && (
        <FormRow>
          <Field label={password} type="password" value={form.password} onChange={(p) => set({ ...form, password: p })} />
        </FormRow>
      )}
      {servers && (
        <>
          <IncomingChoice value={form.incoming} onChange={(v) => set(withIncoming(form, v))} />
          {server("imap", "Incoming server")}
          {server("smtp", "Outgoing server")}
        </>
      )}
    </div>
  );
}
