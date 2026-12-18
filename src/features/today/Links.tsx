import { useState } from "react";
import { dayKey, sourceKey, type Pack, type Task } from "../../lib/dayPlan";
import { Button } from "../../ui/Button";
import { Checkbox } from "../../ui/Checkbox";
import { Field } from "../../ui/Field";
import { Select } from "../../ui/Select";
import { Text } from "../../ui/Text";
import { TextArea } from "../../ui/TextArea";
import { TextButton } from "../../ui/TextButton";
import { shownHere } from "../reading/FileViewer";
import type { Planner } from "./usePlan";

type Links = Pick<Pack, "mail" | "files">;
const toggle = (keys: string[], key: string) => keys.includes(key) ? keys.filter(k => k !== key) : [...keys, key];

function MailLinks({ p, links, update, primary }: {
  p: Planner; links: Links; update: (l: Links) => void; primary?: string;
}) {
  const [query, search] = useState("");
  const [files, list] = useState<Pack["files"]>([]);
  const [expanded, expand] = useState(false);
  const matches = p.library.filter(m => sourceKey(m) !== primary &&
    [m.subject, m.fromAddress, m.fromName].join(" ").toLowerCase().includes(query.trim().toLowerCase()));
  return <>
    {links.mail.map(key => {
      const m = p.library.find(x => sourceKey(x) === key);
      return <div key={key} className="flex items-center gap-2">
        {m ? <TextButton truncate label={"Linked mail · " + m.subject} onClick={() => void p.s.openFromToday(m.id)} /> : <Text>Mail unavailable</Text>}
        <Button size={28} onClick={() => update({ ...links, mail: toggle(links.mail, key) })}>Unlink</Button>
      </div>;
    })}
    {links.files.map(f => {
      const m = p.library.find(x => sourceKey(x) === f.source);
      return <div key={f.source + f.index} className="flex items-center gap-2">
        {m ? <TextButton truncate label={f.name} onClick={() => shownHere(f.name)
          ? p.s.viewFile({ messageId: m.id, index: f.index, name: f.name }) : void p.s.openFromToday(m.id)} /> : <Text>Document unavailable</Text>}
        <Button size={28} onClick={() => update({ ...links, files: links.files.filter(x => x !== f) })}>Unlink file</Button>
      </div>;
    })}
    <div><Button onClick={() => expand(!expanded)}>{expanded ? "Close picker" : "Link context"}</Button></div>
    {expanded && <>
      <Field label="Find recent mail by subject or sender" value={query} onChange={search} />
      {files.map(f => <Button key={f.index} disabled={links.files.some(x => x.source === f.source && x.index === f.index)}
        onClick={() => update({ ...links, files: [...links.files, f] })}>Link file · {f.name}</Button>)}
      {!matches.length && <Text>No matching messages.</Text>}
      {matches.slice(0, 10).map(m => {
        const key = sourceKey(m);
        return <div key={key} className="flex items-center gap-2">
          <Checkbox checked={links.mail.includes(key)} label={m.subject || m.fromAddress}
            onChange={() => update({ ...links, mail: toggle(links.mail, key) })} />
          <Text truncate>{m.subject} · {m.fromAddress}</Text>
          {m.hasAttachment && primary === undefined && <Button size={28} onClick={async () => list(await p.s.packFiles(m))}>Documents</Button>}
        </div>;
      })}
    </>}
  </>;
}

export function TaskDetails({ p, task, update }: { p: Planner; task: Task; update: (task: Task) => void }) {
  const b = task.blocked;
  const keys = [task.source, ...task.links ?? []].filter((k): k is string => !!k);
  return <>
    <Field label="Project" value={task.project ?? ""} onChange={project => update({ ...task, project })} />
    <TextArea label="Private task notes" value={task.note ?? ""} onChange={note => update({ ...task, note })} />
    <Field label="Blocked by" value={b?.reason ?? ""} onChange={reason => update({ ...task,
      blocked: reason ? { since: p.seconds, review: dayKey(p.now, 1), source: keys[0], ...b, reason } : undefined })} />
    {b && <div className="grid gap-3 md:grid-cols-2">
      <Field type="date" label="Check again" value={b.review} onChange={review => update({ ...task, blocked: { ...b, review } })} />
      <Select label="Blocking conversation" value={b.source ?? ""}
        options={[{ label: "None", value: "" }, ...keys.map(value => ({ value, label: p.library.find(m => sourceKey(m) === value)?.subject || "Unavailable" }))]}
        onChange={source => update({ ...task, blocked: { ...b, source, since: p.seconds } })} />
    </div>}
    <MailLinks p={p} primary={task.source ?? ""} links={{ mail: task.links ?? [], files: [] }}
      update={({ mail }) => update({ ...task, links: mail, blocked: b?.source && ![task.source, ...mail].includes(b.source) ? { ...b, source: undefined } : b })} />
  </>;
}

export function MeetingLinks({ p, pack, update }: { p: Planner; pack: Pack; update: (pack: Pack) => void }) {
  const [editing, edit] = useState(false);
  return <>
    <MailLinks p={p} links={pack} update={patch => update({ ...pack, ...patch })} />
    {pack.tasks.map(id => {
      const task = p.pool.find(a => a.id === id);
      return task && <TextButton key={id} label={"Linked task · " + task.title} onClick={() => p.show("task", id)} />;
    })}
    <div><Button onClick={() => edit(!editing)}>{editing ? "Close tasks" : "Link tasks"}</Button></div>
    {editing && p.pool.map(a => <div key={a.id} className="flex gap-2">
      <Checkbox label={a.title} checked={pack.tasks.includes(a.id)} onChange={() => update({ ...pack, tasks: toggle(pack.tasks, a.id) })} />
      <Text>{a.title}</Text>
    </div>)}
    <Field label="Meeting project" value={pack.project ?? ""} onChange={project => update({ ...pack, project })} />
  </>;
}
