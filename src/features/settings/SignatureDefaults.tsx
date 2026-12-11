import { Card } from "../../patterns/Card";
import { useApp } from "../../state";
import { Select } from "../../ui/Select";
import { Text } from "../../ui/Text";

// "Use by default" (28:2283): per account, the signature for new mail and for replies.
export function SignatureDefaults() {
  const s = useApp();
  const options = (prefix: string) => [{ value: "", label: `${prefix}: None` }, ...s.signatures.map((x) => ({ value: String(x.id), label: `${prefix}: ${x.name}` }))];
  return (
    <Card caption="Use by default">
      {s.accounts.map((a) => {
        const d = s.signatureDefaults.find((x) => x.accountId === a.id) ?? { accountId: a.id, newId: null, replyId: null };
        const set = (patch: Partial<typeof d>) => void s.setSignatureDefaults({ ...d, ...patch });
        return (
          <div key={a.id} className="flex h-[76px] items-center gap-4">
            <span className="flex min-w-0 flex-1 flex-col gap-1">
              <Text variant="strong">{a.displayName}</Text>
              <Text tone="secondary" truncate>{a.address}</Text>
            </span>
            <div className="w-[260px]">
              <Select label={`New mail from ${a.displayName}`} hideLabel value={String(d.newId ?? "")} options={options("New mail")} onChange={(v) => set({ newId: v ? Number(v) : null })} />
            </div>
            <div className="w-[180px]">
              <Select label={`Replies from ${a.displayName}`} hideLabel value={String(d.replyId ?? "")} options={options("Replies")} onChange={(v) => set({ replyId: v ? Number(v) : null })} />
            </div>
          </div>
        );
      })}
    </Card>
  );
}
