import { needsSignIn } from "../../lib/signIn";
import { EmptyState } from "../../patterns/EmptyState";
import { useApp } from "../../state";
import { card, STATES } from "../states/states";

/** The reading pane with no message open: offline first, then an account to reconnect, else Nothing selected. */
export function EmptyReading() {
  const s = useApp();
  const refused = Object.values(s.progress).find((p) => p.phase === "error" && needsSignIn(p.message));
  const account = refused && s.accounts.find((a) => a.id === refused.accountId);
  const newest = s.visibleMessages()[0];
  const props = !s.online
    ? card(STATES.offline(), () => s.syncNow())
    : account
      ? card(STATES.attention(account.name), () => (account.kind === "imap" || account.kind === "pop3" ? s.setDialog("settings", "accounts") : void s.reconnectAccount(account.id)))
      : card(STATES.nothingSelected(), newest ? () => void s.selectMessage(newest.id) : undefined);
  return (
    <div className="flex size-full items-center justify-center p-8">
      <div className="h-[340px] w-[389px]">
        <EmptyState {...props} />
      </div>
    </div>
  );
}
