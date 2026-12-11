import { useApp } from "../../state";
import { Icon } from "../../ui/Icon";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";

/** The sync line at the foot of the navigation (Figma 7:323): progress, up to date, or an error that opens the account. */
export function SyncStatus() {
  const progress = useApp((s) => s.progress);
  const accounts = useApp((s) => s.accounts);
  const setDialog = useApp((s) => s.setDialog);
  const states = Object.values(progress);
  const failed = states.find((p) => p.phase === "error");
  const busy = states.find((p) => p.phase !== "idle" && p.phase !== "error");
  const name = (id: number) => accounts.find((a) => a.id === id)?.displayName ?? "An account";
  return (
    <div data-node="7:323" role="status" className="flex h-7 shrink-0 items-center gap-2 px-3">
      {failed ? (
        <>
          <Icon name="info-circle" size={14} tone="danger" />
          <TextButton label={`${name(failed.accountId)} needs attention`} onClick={() => setDialog("settings", "accounts")} />
        </>
      ) : busy ? (
        <>
          <Icon name="clock" size={14} />
          <Text variant="small" tone="secondary">{`Syncing ${name(busy.accountId)}…`}</Text>
        </>
      ) : (
        <>
          <Icon name="check" size={14} node="7:324" />
          <Text variant="small" tone="secondary" node="7:327">All accounts up to date</Text>
        </>
      )}
    </div>
  );
}
