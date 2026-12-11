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

/** The form's fields (33:3138): name and address; for IMAP also the password and both servers. */
/** `password`: the password field's label, if one is asked for (the Gmail app password has no servers). */
export function AccountFields({ servers, password, nodes }: { servers: boolean; password?: string; nodes?: boolean }) {
  const form = useApp((s) => s.setupForm);
  const set = useApp((s) => s.setSetupForm);
  const n = (id: string) => (nodes ? id : undefined);
  const server = (p: "imap" | "smtp", label: string, ids: [string, string, string, string]) => {
    const s = form[p];
    const put = (next: ServerForm) => set({ ...form, [p]: next });
    return (
      <FormRow node={n(ids[0])} widths={[undefined, 96, 120]}>
        <Field label={label} value={s.host} node={n(ids[1])} onChange={(host) => put({ ...s, host, edited: true })} />
        <Field label="Port" value={s.port} node={n(ids[2])} onChange={(port) => put({ ...s, port })} />
        <Select label="Security" value={s.security} options={isOnThisComputer(s.host) || s.security === "none" ? [...SECURITY, LOCAL] : SECURITY} node={n(ids[3])} onChange={(v) => put(withSecurity(s, v, p))} />
      </FormRow>
    );
  };
  return (
    <div data-node={n("33:3138")} className="flex flex-col gap-4">
      <FormRow node={n("33:3139")}>
        <Field label="Your name" value={form.name} node={n("33:3140")} autoFocus onChange={(name) => set({ ...form, name })} />
        <Field label="Email address" type="email" value={form.address} node={n("33:3147")} onChange={(a) => set(withAddress(form, a))} />
      </FormRow>
      {password && (
        <FormRow node={n("33:3154")}>
          <Field label={password} type="password" value={form.password} node={n("33:3155")} onChange={(p) => set({ ...form, password: p })} />
        </FormRow>
      )}
      {servers && (
        <>
          {server("imap", "Incoming server (IMAP)", ["33:3162", "33:3163", "33:3170", "33:3177"])}
          {server("smtp", "Outgoing server (SMTP)", ["33:3184", "33:3185", "33:3192", "33:3199"])}
        </>
      )}
    </div>
  );
}
