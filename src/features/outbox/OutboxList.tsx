import { useRef, useState } from "react";
import { GroupLabel } from "../../patterns/GroupLabel";
import { ListHeader } from "../../patterns/ListHeader";
import { useApp } from "../../state";
import { MailRow } from "../../ui/MailRow";
import { Menu, MenuItem } from "../../ui/Menu";
import { Text } from "../../ui/Text";
import { Button } from "../../ui/Button";
import { initialsOf } from "../mail-list/rows";
import { firstRecipient, stateOf, statusLine, timeColumn } from "./status";
import { useNow } from "./useNow";

// The Outbox folder (plan D26, Figma 41:3471): what needs attention first, then what waits.

const N = { header: "41:3511", attention: "41:3527", waiting: "41:3533", rows: ["41:3529", "41:3530", "41:3531"], note: "41:3754" };
type Filter = "all" | "failed";

export function OutboxList({ nodes = false, narrowNodes = false }: { nodes?: boolean; narrowNodes?: boolean }) {
  const s = useApp();
  const narrow = s.narrow;
  const now = useNow();
  const n = nodes ? N : undefined;
  const [filter, setFilter] = useState<Filter>("all");
  const [menu, setMenu] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const [order, setOrder] = useState<"oldest" | "newest">("oldest");
  const online = typeof navigator === "undefined" || navigator.onLine;
  const sorted = [...s.outbox].sort((a, b) => (order === "oldest" ? a.sendAt - b.sendAt : b.sendAt - a.sendAt));
  const failed = sorted.filter((o) => stateOf(o, now) === "failed");
  const waiting = filter === "all" ? sorted.filter((o) => stateOf(o, now) !== "failed") : [];
  let row = 0;
  const rows = (list: typeof sorted) =>
    list.map((o) => {
      const name = firstRecipient(o.to);
      return (
        <div key={o.id} role="listitem">
          <MailRow
            sender={`To: ${name}`}
            initials={initialsOf(name)}
            time={timeColumn(o, now)}
            subject={o.subject || "(no subject)"}
            snippet={statusLine(o, now, online)}
            state={stateOf(o, now) === "failed" ? "unread" : "read"}
            selected={s.outboxOpen === o.id}
            onClick={() => s.openOutbox(o.id)}
            node={n?.rows[row++]}
          />
          {/* A narrow window has no pane beside the list: a failed message's actions sit under it (R07). */}
          {narrow && stateOf(o, now) === "failed" && (
            <div data-node={narrowNodes ? "43:4520" : undefined} className="flex h-14 items-start gap-2 pb-3 pl-[60px]">
              {/sign in/i.test(o.lastError ?? "") ? <Button onClick={() => s.setDialog("settings", "accounts")}>Reconnect</Button> : <Button onClick={() => void s.sendNow(o.id)}>Try again</Button>}
              <Button onClick={() => void s.editOutgoing(o.id)}>Edit</Button>
            </div>
          )}
        </div>
      );
    });
  return (
    <div className="flex size-full flex-col">
      <div ref={anchor}>
      <ListHeader
        title="Outbox"
        count={s.outbox.length}
        filters={[{ value: "all", label: "All" }, { value: "failed", label: "Not sent" }]}
        filter={filter}
        onFilter={setFilter}
        sort={{ label: order === "oldest" ? "Oldest" : "Newest", onClick: () => setOrder(order === "oldest" ? "newest" : "oldest") }}
        onMenu={() => setMenu(true)}
        narrow={narrow ? { note: `${s.outbox.length - failed.length} waiting` } : undefined}
        node={n?.header}
      />
      </div>
      <Menu anchor={anchor} open={menu} onClose={() => setMenu(false)} label="Outbox actions" width={260}>
        <MenuItem icon="send" label="Send everything now" onSelect={() => (setMenu(false), s.outbox.forEach((o) => void s.sendNow(o.id)))} />
      </Menu>
      <div role="list" aria-label="Outbox" className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {failed.length > 0 && !narrow && <GroupLabel label="Needs attention" node={n?.attention} />}
        {rows(failed)}
        {waiting.length > 0 && !narrow && <GroupLabel label="Waiting to send" node={n?.waiting} />}
        {rows(waiting)}
        <div data-node={n?.note} className="flex h-[42px] shrink-0 items-center px-4">
          <Text variant="small" tone="secondary">{s.outbox.length ? "Messages leave the Outbox as soon as they are sent." : "Nothing is waiting to be sent."}</Text>
        </div>
      </div>
    </div>
  );
}
