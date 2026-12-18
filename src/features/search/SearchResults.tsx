import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { useApp } from "../../state";
import { EmptyState } from "../../patterns/EmptyState";
import { card, STATES } from "../states/states";
import { Button } from "../../ui/Button";
import { Divider } from "../../ui/Divider";
import { Icon } from "../../ui/Icon";
import { MailRow } from "../../ui/MailRow";
import { Menu, MenuItem } from "../../ui/Menu";
import { Surface } from "../../ui/Surface";
import { Text } from "../../ui/Text";
import { TextButton } from "../../ui/TextButton";
import { inFile, initialsOf, timeOf } from "../mail-list/rows";
import { WorkCorner } from "../folders/WorkSign";
import { AnswerCard } from "../ai/AnswerCard";
import { DATES, narrow, senders, type Order } from "./filters";

// Search results: in place of the list and the main pane while there is a
// search. The local index answers at once; "Search server" asks the server for older mail.


/** The design's widths of the filter buttons with their default labels; Inter's
 * metrics in the browser differ from Figma's by up to 3 px on these words. Other labels size to fit. */
const WIDTHS: Record<string, number> = { "All accounts": 111, "Any time": 87, "From anyone": 115, "Has attachment": 135 };

type MenuName = "accounts" | "time" | "from" | "attachment";

export function SearchResults({ reading }: { reading: ReactNode }) {
  const s = useApp();
  const [from, setFrom] = useState<string | null>(null);
  const [order, setOrder] = useState<Order>("newest");
  const [active, setActive] = useState(0);
  const [menu, setMenu] = useState<MenuName | "order" | null>(null);
  const [asking, setAsking] = useState(false);
  const anchors = { accounts: useRef<HTMLSpanElement>(null), time: useRef<HTMLSpanElement>(null), from: useRef<HTMLSpanElement>(null), attachment: useRef<HTMLSpanElement>(null), order: useRef<HTMLSpanElement>(null) };
  const now = new Date();
  const rows = narrow(s.items, from, order);
  useEffect(() => setActive(0), [s.query, from, order, s.filters]);

  const close = () => setMenu(null);
  const pick = (f: () => void) => () => (f(), close());
  const askServer = async () => {
    setAsking(true);
    try {
      await s.searchServer();
    } finally {
      setAsking(false);
    }
  };
  const open = (id: number) => void s.selectMessage(id);

  if (s.messageId !== null && rows.some((m) => m.id === s.messageId)) {
    return (
      <div className="flex size-full min-h-0 flex-col" onKeyDown={(e) => e.key === "Escape" && s.closeMessage()}>
        <div className="flex h-12 shrink-0 items-center px-6">
          <Button variant="subtle" size={32} iconStart="arrow-left" onClick={s.closeMessage}>Back to results</Button>
        </div>
        <div className="min-h-0 flex-1">{reading}</div>
      </div>
    );
  }

  const account = s.accounts.find((a) => a.id === s.filters.accountId);
  const onKey = (e: React.KeyboardEvent) => {
    if (e.target instanceof HTMLInputElement) return;
    if (e.key === "ArrowDown") setActive((i) => Math.min(i + 1, rows.length - 1));
    else if (e.key === "ArrowUp") setActive((i) => Math.max(i - 1, 0));
    else if (e.key === "Enter" && rows[active]) open(rows[active].id);
    else if (e.key === "Escape") s.setQuery("");
    else return;
    e.preventDefault();
  };

  return (
    <WorkCorner>
    <Surface tone="surface" scroll>
    <div className={`flex flex-col pb-6 pl-9 pt-7 ${s.narrow ? "pr-10" : "pr-9"}`} onKeyDown={onKey}>
      <div className="flex flex-col gap-6">
        <div className="flex h-9 items-center justify-between">
          <Text variant="title" as="h1">Search results</Text>
          <Text variant="small" tone="secondary">{rows.length === 1 ? "1 matching message" : `${rows.length} matching messages`}</Text>
        </div>
        <div role="toolbar" aria-label="Search filters" className="flex h-9 items-center gap-2">
          <Filter anchor={anchors.accounts} onClick={() => setMenu("accounts")}>{account ? account.name : "All accounts"}</Filter>
          <Filter anchor={anchors.time} onClick={() => setMenu("time")}>{DATES.find(([d]) => d === s.filters.date)?.[1] ?? "Any time"}</Filter>
          <Filter anchor={anchors.from} onClick={() => setMenu("from")}>{from ?? "From anyone"}</Filter>
          <Filter anchor={anchors.attachment} onClick={() => setMenu("attachment")}>Has attachment</Filter>
          <span className="flex-1" />
          <Text variant="small" tone="secondary">Search locally</Text>
        </div>
      </div>
      <Menu anchor={anchors.accounts} open={menu === "accounts"} onClose={close} label="Account" width={240}>
        <MenuItem label="All accounts" selected={s.filters.accountId === null} onSelect={pick(() => s.setFilters({ accountId: null }))} />
        {s.accounts.map((a) => (
          <MenuItem key={a.id} label={a.name} selected={s.filters.accountId === a.id} onSelect={pick(() => s.setFilters({ accountId: a.id }))} />
        ))}
      </Menu>
      <Menu anchor={anchors.time} open={menu === "time"} onClose={close} label="Time" width={240}>
        {DATES.map(([d, label]) => (
          <MenuItem key={d} label={label} selected={s.filters.date === d} onSelect={pick(() => s.setFilters({ date: d, after: null, before: null }))} />
        ))}
      </Menu>
      <Menu anchor={anchors.from} open={menu === "from"} onClose={close} label="Sender" width={280}>
        <MenuItem label="From anyone" selected={from === null} onSelect={pick(() => setFrom(null))} />
        {senders(s.items).map((name) => (
          <MenuItem key={name} label={name} selected={from === name} onSelect={pick(() => setFrom(name))} />
        ))}
      </Menu>
      <Menu anchor={anchors.attachment} open={menu === "attachment"} onClose={close} label="Attachments" width={240}>
        <MenuItem label="With or without files" selected={!s.filters.hasAttachment} onSelect={pick(() => s.setFilters({ hasAttachment: false }))} />
        <MenuItem label="Has attachment" selected={s.filters.hasAttachment} onSelect={pick(() => s.setFilters({ hasAttachment: true }))} />
      </Menu>

      <AnswerCard />

      {rows.length === 0 && s.listStatus === "pageFailed" ? null : rows.length === 0 ? (
        <div className="flex justify-center pt-12">
          <div className="h-[340px] w-[389px]">
            <EmptyState {...card(STATES.noResults(s.query.trim()), () => void askServer(), asking ? "Searching the server…" : undefined)} />
          </div>
        </div>
      ) : (
        <section aria-label="Matching messages" className="mt-6 flex flex-col">
          <div className="flex h-9 items-center justify-between">
            <Text variant="strong" as="h2">Messages</Text>
            <span ref={anchors.order}>
              <TextButton label={order === "newest" ? "Newest first" : "Oldest first"} iconEnd="chevron-down" onClick={() => setMenu("order")} />
            </span>
          </div>
          <div role="list" aria-label="Results" className="flex flex-col">
            {rows.map((m, i) => (
              <div key={m.id} role="listitem">
                {i > 0 && <Divider />}
                <MailRow
                  sender={m.fromName || m.fromAddress}
                  initials={initialsOf(m.fromName || m.fromAddress)}
                  time={timeOf(m, now)}
                  subject={m.subject || "(no subject)"}
                  snippet={m.preview}
                  file={inFile(m.matchedFile)}
                  attachment={m.hasAttachment}
                  flagged={m.flagged}
                  state={m.unread ? "unread" : "read"}
                  selected={i === active}
                  onClick={() => (setActive(i), open(m.id))}
                />
              </div>
            ))}
          </div>
        </section>
      )}
      <Menu anchor={anchors.order} open={menu === "order"} onClose={close} label="Order" width={200}>
        <MenuItem label="Newest first" selected={order === "newest"} onSelect={pick(() => setOrder("newest"))} />
        <MenuItem label="Oldest first" selected={order === "oldest"} onSelect={pick(() => setOrder("oldest"))} />
      </Menu>

      {s.hasMore && <Button variant="subtle" size={32} onClick={() => void s.loadMore()}>{s.listStatus === "pageFailed" ? "Couldn’t load more matches. Try again" : "Load more matches"}</Button>}
      {rows.length > 0 && <div className="mt-6 flex h-9 shrink-0 items-center gap-2">
        <span className="flex items-center gap-1">
          <Icon name="search" size={20} />
          <Text variant="small" tone="secondary">Need older mail? Search the server for more results.</Text>
        </span>
        <Button variant="subtle" size={32} disabled={asking} onClick={() => void askServer()}>{asking ? "Searching the server…" : "Search server"}</Button>
      </div>}
    </div>
    </Surface>
    </WorkCorner>
  );
}

function Filter({ anchor, onClick, children }: { anchor: RefObject<HTMLSpanElement | null>; onClick: () => void; children: string }) {
  return (
    <span ref={anchor}>
      <Button size={36} onClick={onClick} width={WIDTHS[children]}>{children}</Button>
    </span>
  );
}
