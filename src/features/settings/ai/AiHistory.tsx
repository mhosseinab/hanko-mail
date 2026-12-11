import { useEffect, useState } from "react";
import { useApp } from "../../../state";
import { FOCUS } from "../../../ui/Button";
import { Icon, type IconName } from "../../../ui/Icon";
import { Select } from "../../../ui/Select";
import { Tag } from "../../../ui/Tag";
import { Text } from "../../../ui/Text";
import { AiRequestDetails } from "./AiRequestDetails";
import type { AiRequest } from "../../../backend/generated";

// AI & privacy · History (frame 08c): every request of the last 30 days, newest first, in one
// list by day. The filter bar and the day stay in view as it scrolls (SettingsView pads 32 on top). Requests older than 30 days are deleted, so the list stays at hundreds: no pages.

type Show = "all" | "sent" | "held";
type Kind = "any" | AiRequest["kind"];
const KINDS: [AiRequest["kind"], string, IconName][] = [["summary", "Summary", "sparkles"], ["reply", "Reply", "send"], ["draft", "Draft", "pencil"], ["rewrite", "Rewrite", "wand"], ["ask", "Ask", "info-circle"], ["search", "Search", "search"]];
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
  const counts: [Show, string][] = [["all", `All ${h ? h.sent + h.held : 0}`], ["sent", `Sent ${h?.sent ?? 0}`], ["held", `Held back ${h?.held ?? 0}`]];
  if (s.sentShown) {
    const [, label, icon] = kindOf(s.sentShown.request.kind);
    return <AiRequestDetails sent={s.sentShown} label={label} icon={icon} />;
  }
  return (
    <div className="rounded-4 border border-border bg-surface">
      <div className="sticky -top-8 z-10 flex items-center gap-3 rounded-t-4 border-b border-border bg-surface p-3">
        <div role="radiogroup" aria-label="Show" className="flex items-center">
          {counts.map(([v, label]) => (
            <button key={v} type="button" role="radio" aria-checked={show === v} onClick={() => setShow(v)}
              className={`flex h-8 cursor-pointer items-center rounded-3 px-2.5 text-ui ${show === v ? "bg-soft text-brand-text" : "text-secondary hover:text-primary"} ${FOCUS}`}>{label}</button>
          ))}
        </div>
        <span className="flex-1" />
        <div className="w-[160px]">
          <Select label="Kind" hideLabel value={kind} onChange={setKind} options={[{ value: "any", label: "Every kind" }, ...KINDS.map(([value, label]) => ({ value, label }))]} />
        </div>
        <label className="flex h-10 w-[240px] items-center gap-2 rounded-3 border border-border px-3 focus-within:outline-2 focus-within:outline-focus">
          <Icon name="search" size={16} />
          <input type="search" aria-label="Search subjects" placeholder="Search subjects" value={query} onChange={(e) => setQuery(e.target.value)}
            className="min-w-0 flex-1 bg-transparent text-ui text-primary outline-none placeholder:text-secondary" />
        </label>
      </div>
      <ul aria-label="Requests" className="flex flex-col">
        {days.flatMap(([day, rows]) => [
          <li key={day} role="presentation" className="sticky top-[33px]">
            <h3 className="flex h-8 items-center bg-subtle px-5 text-small font-medium text-secondary">{`${day} · ${rows.length}`}</h3>
          </li>,
          ...rows.map((r) => <Row key={r.id} r={r} open={() => void s.showSent(r.id)} />),
        ])}
      </ul>
      <div className="flex h-11 items-center px-5">
        <Text variant="small" tone="secondary">
          {h && shown.length === 0 ? "No requests match." : h && h.list.length < h.sent + h.held ? `The latest ${h.list.length} are listed. Requests older than 30 days are deleted.` : "Requests older than 30 days are deleted."}
        </Text>
      </div>
    </div>
  );
}

function Row({ r, open }: { r: AiRequest; open: () => void }) {
  const [, label, icon] = kindOf(r.kind);
  const body = (
    <>
      <Icon name={icon} size={16} />
      <span className="min-w-0 flex-1"><Text truncate>{r.subject || label}</Text></span>
      {r.result === "held" && <Tag tone="warning">{`Held back · ${r.reason}`}</Tag>}
      <span className="w-16 shrink-0"><Text variant="small" tone="secondary">{label}</Text></span>
      <span className="w-[72px] shrink-0 whitespace-nowrap text-right"><Text variant="small" tone="secondary">{time(r.at)}</Text></span>
      <span className={`flex w-4 shrink-0 ${r.result === "held" ? "invisible" : ""}`}><Icon name="chevron-right" size={16} /></span>
    </>
  );
  const row = "flex h-12 w-full items-center gap-3 border-b border-border pl-5 pr-4 text-left";
  return (
    <li>
      {r.result === "sent"
        ? <button type="button" onClick={open} className={`${row} cursor-pointer hover:bg-subtle ${FOCUS}`}>{body}</button>
        : <div className={row}>{body}</div>}
    </li>
  );
}
