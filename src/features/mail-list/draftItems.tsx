import { briefTime } from "../../lib/dates";
import { useApp, type Only } from "../../state";
import type { Draft, Folder } from "../../types";
import { MailRow, ROW_HEIGHT, type Density } from "../../ui/MailRow";
import { firstRecipient } from "../outbox/status";
import { initialsOf } from "./rows";
import type { VirtualItem } from "./VirtualRows";

const hasFiles = (d: Draft) => !!(d.attachments.length || d.forwarded?.items.length);

// The engine omits server copies of local drafts. Keep local IDs out of message
// selection, prefetch and bulk actions, even when both kinds share a list.
export function useDraftItems(folder: Folder | undefined, only: Only, density: Density, now: Date): VirtualItem[] {
  const show = folder?.role === "drafts" && (only === "all" || only === "files");
  const drafts = useApp((s) => show ? s.drafts : null);
  const openId = useApp((s) => show ? s.draft?.id : null);
  const accounts = useApp((s) => show ? s.accounts : null);
  if (!folder || !drafts || !accounts) return [];

  const { openDraft } = useApp.getState();
  return drafts
    .filter((d) => !folder.accountId || d.accountId === folder.accountId)
    .filter((d) => only !== "files" || hasFiles(d))
    .map((d) => ({
      key: `draft-${d.id}`,
      height: ROW_HEIGHT[density],
      render: () => {
        const name = firstRecipient(d.to);
        const account = accounts.find((a) => a.id === d.accountId);
        return (
          <MailRow
            sender={name ? `To: ${name}` : "No recipient"}
            initials={initialsOf(name || "Draft")}
            subject={d.subject || "(no subject)"}
            snippet={account ? `Saved on this computer · ${account.name}` : "Saved on this computer"}
            time={d.updatedAt ? briefTime(new Date(d.updatedAt * 1000), now) : ""}
            attachment={hasFiles(d)}
            density={density}
            state="read"
            selected={d.id === openId}
            onClick={() => { if (d.id !== openId) openDraft(d.id); }}
          />
        );
      },
    }));
}
