// What "to me" opens: the message's headers as a reader asks about them, as in Gmail's details.
import { authProblem, senderChecks, senderConfirmed } from "../../lib/privacy";
import type { MessageDetail } from "../../types";

export interface DetailRow {
  label: string;
  value: string;
}

export function detailsOf(m: MessageDetail, authServer: string | null | undefined): DetailRow[] {
  const from = m.fromName ? `${m.fromName} <${m.fromAddress}>` : m.fromAddress;
  const check = senderConfirmed(m.auth, authServer)
    ? "Confirmed by your mail server"
    : authProblem(m.auth, authServer)
      ? "Failed: the sender may be forged"
      : senderChecks(m.auth, authServer)
        ? "Not confirmed"
        : "Not checked";
  const rows: (DetailRow | false)[] = [
    { label: "from", value: from },
    { label: "to", value: m.toAddresses || m.to },
    !!m.ccAddresses && { label: "cc", value: m.ccAddresses },
    { label: "date", value: new Date(m.date * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) },
    { label: "subject", value: m.subject || "(no subject)" },
    !!m.unsubscribeTo && { label: "mailing list", value: m.unsubscribeTo },
    { label: "sender check", value: check },
  ];
  return rows.filter((r): r is DetailRow => !!r);
}
