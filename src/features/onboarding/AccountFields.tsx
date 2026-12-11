import { FormRow } from "../../patterns/FormRow";
import { useApp } from "../../state";
import { withAddress, withSecurity, type ServerForm } from "../../lib/setup";
import { isOnThisComputer } from "../../lib/servers";
import { Field } from "../../ui/Field";
import { Select } from "../../ui/Select";
import type { Security } from "../../types";

/** Only for a server on this computer (Proton Mail Bridge); the engine refuses it anywhere else. */
const LOCAL: { value: Security; label: string } = { value: "none", label: "None (this computer)" };
const SECURITY: { value: Security; label: string }[] = [
  { value: "tls", label: "TLS" },
  { value: "starttls", label: "STARTTLS" },
];

/** The form's fields: name and address; for IMAP also the password and both servers. */
/** `password`: the password field's label, if one is asked for (the Gmail app password has no servers). */
export function AccountFields({ servers, password }: { servers: boolean; password?: string }) {
  const form = useApp((s) => s.setupForm);
  const set = useApp((s) => s.setSetupForm);
  const server = (p: "imap" | "smtp", label: string) => {
    const s = form[p];
    const put = (next: ServerForm) => set({ ...form, [p]: next });
    return (
      <FormRow widths={[undefined, 96, 120]}>
        <Field label={label} value={s.host} onChange={(host) => put({ ...s, host, edited: true })} />
        <Field label="Port" value={s.port} onChange={(port) => put({ ...s, port })} />
        <Select label="Security" value={s.security} options={isOnThisComputer(s.host) || s.security === "none" ? [...SECURITY, LOCAL] : SECURITY} onChange={(v) => put(withSecurity(s, v, p))} />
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
          {server("imap", "Incoming server (IMAP)")}
          {server("smtp", "Outgoing server (SMTP)")}
        </>
      )}
    </div>
  );
}
