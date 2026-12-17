import { useEffect, useState } from "react";
import { useApp } from "../../../state";
import { GroupHeading, GroupRow, ListBar, ListFrame } from "../../../ui/GroupedList";
import { Icon, type IconName } from "../../../ui/Icon";
import { IconField } from "../../../ui/IconField";
import { Segmented } from "../../../ui/Segmented";
import { Select } from "../../../ui/Select";
import { Tag } from "../../../ui/Tag";
import { Text } from "../../../ui/Text";
import { AiRequestDetails } from "./AiRequestDetails";
import type { AiRequest } from "../../../types";

// AI & privacy · History (frame 08c): every request of the last 30 days, newest first, in one
// list by day. The filter bar and the day stay in view as it scrolls (SettingsView pads 32 on top). Requests older than 30 days are deleted, so the list stays at hundreds: no pages.

type Show = "all" | "sent" | "held";
type Kind = "any" | AiRequest["kind"];
const KINDS: [AiRequest["kind"], string, IconName][] = [["summary", "Summary", "sparkles"], ["reply", "Reply", "send"], ["draft", "Draft", "pencil"], ["rewrite", "Rewrite", "wand"], ["ask", "Ask", "info-circle"], ["search", "Search", "search"], ["auto_reply", "Reply suggestion", "writing"], ["translate", "Translation", "world"]];
const kindOf = (k: string) => KINDS.find((x) => x[0] === k) ?? [k, k, "sparkles" as IconName];

function dayName(at: number) {
  const d = new Date(at * 1000), today = new Date();
  const days = Math.round((new Date(today.toDateString()).getTime() - new Date(d.toDateString()).getTime()) / 86400000);
  if (days === 0) return "Today";
  if (days === 1) return "Yesterday";
  return d.toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });
}
const time = (at: number) => new Date(at * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });

export function AiHistory() {
  const s = useApp();
  const [show, setShow] = useState<Show>("all");
  const [kind, setKind] = useState<Kind>("any");
  const [query, setQuery] = useState("");
  useEffect(() => (void s.loadAiHistory(), s.closeSent), []);
  const h = s.aiHistory;
  const q = query.trim().toLowerCase();
  const shown = (h?.list ?? []).filter((r) => (show === "all" || r.result === show) && (kind === "any" || r.kind === kind) && (!q || r.subject.toLowerCase().includes(q)));
  const days: [string, AiRequest[]][] = [];
  for (const r of shown) {
    const d = dayName(r.at);
    if (days.at(-1)?.[0] === d) days.at(-1)![1].push(r);
    else days.push([d, [r]]);
  }
  const counts: { value: Show; label: string }[] = [{ value: "all", label: `All ${h ? h.sent + h.held : 0}` }, { value: "sent", label: `Sent ${h?.sent ?? 0}` }, { value: "held", label: `Held back ${h?.held ?? 0}` }];
  if (s.sentShown) {
    const [, label, icon] = kindOf(s.sentShown.request.kind);
    return <AiRequestDetails sent={s.sentShown} label={label} icon={icon} />;
  }
  return (
    <ListFrame>
      <ListBar>
        <Segmented name="Show" value={show} options={counts} onChange={setShow} />
        <span className="flex-1" />
        <div className="w-[160px]">
          <Select label="Kind" hideLabel value={kind} onChange={setKind} options={[{ value: "any", label: "Every kind" }, ...KINDS.map(([value, label]) => ({ value, label }))]} />
        </div>
        <span className="flex w-[240px]">
          <IconField icon="search" type="search" label="Search subjects" value={query} onChange={setQuery} />
        </span>
      </ListBar>
      <ul aria-label="Requests" className="flex flex-col">
        {days.flatMap(([day, rows]) => [
          <GroupHeading key={day} text={`${day} · ${rows.length}`} />,
          ...rows.map((r) => <Row key={r.id} r={r} open={() => void s.showSent(r.id)} />),
        ])}
      </ul>
      <div className="flex h-11 items-center px-5">
        <Text variant="small" tone="secondary">
          {h && shown.length === 0 ? "No requests match." : h && h.list.length < h.sent + h.held ? `The latest ${h.list.length} are listed. Requests older than 30 days are deleted.` : "Requests older than 30 days are deleted."}
        </Text>
      </div>
    </ListFrame>
  );
}

function Row({ r, open }: { r: AiRequest; open: () => void }) {
  const { narrow } = useApp();
  const [, label, icon] = kindOf(r.kind);
  const kind = <Text variant="small" tone="secondary">{label}</Text>;
  const body = (
    <>
      <Icon name={icon} size={16} />
      <span className={`min-w-0 flex-1 ${narrow ? "flex flex-col" : ""}`}><Text truncate>{r.subject || label}</Text>{narrow && kind}</span>
      {r.result === "held" && <Tag tone="warning">{`Held back · ${r.reason}`}</Tag>}
      {!narrow && <span className="w-[116px] shrink-0">{kind}</span>}
      <span className="flex w-[72px] shrink-0 justify-end whitespace-nowrap"><Text variant="small" tone="secondary">{time(r.at)}</Text></span>
      <span className={`flex w-4 shrink-0 ${r.result === "held" ? "invisible" : ""}`}><Icon name="chevron-right" size={16} /></span>
    </>
  );
  return <GroupRow onClick={r.result === "sent" ? open : undefined}>{body}</GroupRow>;
}
