import { Icon } from "./Icon";

// Template fill-ins outside the editor (frames 4a, 4b): one fill-in's text drawn as in the
// editor, accent on the soft fill inside a dashed accent line; and the composer's
// "3 fill-ins left · Tab to the next" pill.

export function FillChip({ text }: { text: string }) {
  return <span className="rounded-[2px] border border-dashed border-brand-text bg-soft px-1.5 text-ui text-brand-text">{text}</span>;
}

export function FillsLeft({ count }: { count: number }) {
  return (
    <span role="status" className="flex h-7 shrink-0 items-center gap-1.5 rounded-pill bg-soft px-2.5 text-small text-brand-text">
      <Icon name="forms" size={14} tone="brand" />
      <span className="whitespace-nowrap">{`${count} fill-in${count === 1 ? "" : "s"} left · Tab to the next`}</span>
    </span>
  );
}
