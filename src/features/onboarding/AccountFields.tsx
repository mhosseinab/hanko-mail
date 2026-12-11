import { FormRow } from "../../patterns/FormRow";
import { useApp } from "../../state";
import { withAddress, withIncoming, withSecurity, type ServerForm } from "../../lib/setup";
import { isOnThisComputer } from "../../lib/servers";
import { Field } from "../../ui/Field";
import { FOCUS } from "../../ui/Button";
import type { Security } from "../../types";

/** Only for a server on this computer (Proton Mail Bridge); the engine refuses it anywhere else. */
const LOCAL: { value: Security; label: string } = { value: "none", label: "None" };
const SECURITY: { value: Security; label: string }[] = [
  { value: "tls", label: "TLS" },
  { value: "starttls", label: "STARTTLS" },
];
const INCOMING: { value: "imap" | "pop3"; label: string }[] = [
  { value: "imap", label: "IMAP" },
  { value: "pop3", label: "POP3" },
];

/** A few choices that all fit, shown at once in small type under the inputs they set: quiet, not a menu. */
function Choice<T extends string>({ name, value, options, onChange }: { name: string; value: T; options: { value: T; label: string }[]; onChange: (v: T) => void }) {
  return (
    <div role="radiogroup" aria-label={name} className="flex items-center">
      {options.map((o) => (
        <button key={o.value} type="button" role="radio" aria-checked={o.value === value} onClick={() => onChange(o.value)}
          className={`flex h-6 cursor-pointer items-center rounded-2 px-2 text-small ${o.value === value ? "bg-soft text-brand-text" : "text-secondary hover:text-primary"} ${FOCUS}`}>
          {o.label}
        </button>
      ))}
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
      <div className="flex flex-col gap-1">
        <FormRow widths={[undefined, 80]}>
          <Field label={label} value={s.host} onChange={(host) => put({ ...s, host, edited: true })} />
          <Field label="Port" value={s.port} onChange={(port) => put({ ...s, port })} />
        </FormRow>
        <div className="flex flex-wrap items-center gap-x-2 text-small text-secondary">
          {p === "imap" && <Choice name="Incoming mail" value={form.incoming} options={INCOMING} onChange={(v) => set(withIncoming(form, v))} />}
          {p === "imap" && <span aria-hidden className="h-3 w-px bg-border" />}
          {pop3 ? (
            // POP3 goes over TLS only: nothing else to choose.
            <Choice name="Incoming security" value="tls" options={[SECURITY[0]]} onChange={() => {}} />
          ) : (
            <Choice name={`${p === "imap" ? "Incoming" : "Outgoing"} security`} value={s.security} options={isOnThisComputer(s.host) || s.security === "none" ? [...SECURITY, LOCAL] : SECURITY} onChange={(v) => put(withSecurity(s, v, p))} />
          )}
        </div>
      </div>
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
          {server("imap", "Incoming server")}
          {server("smtp", "Outgoing server")}
        </>
      )}
    </div>
  );
}
