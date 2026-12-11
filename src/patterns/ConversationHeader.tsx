import { Tag, type TagTone } from "../ui/Tag";

/** The subject with its tags and count (Figma 7:470). */
export function ConversationHeader({ subject, tags, count, node, parts = {}, narrow }: { subject: string; tags: { label: string; tone: TagTone }[]; count?: string; node?: string; parts?: { firstTag?: string; count?: string }; /** The narrow window's spacing (R02): 12 between, the tag row 26. */ narrow?: boolean }) {
  return (
    <header data-node={node} className={`flex w-full flex-col ${narrow ? "gap-3" : "gap-2"}`}>
      <h1 className="m-0 text-subject text-primary">{subject}</h1>
      <div className={`flex ${narrow ? "h-[26px]" : "h-6"} items-center gap-2`}>
        {tags.map((t, i) => (
          <Tag key={t.label} tone={t.tone} node={i === 0 ? parts.firstTag : undefined}>
            {t.label}
          </Tag>
        ))}
        {count && <span data-node={parts.count} className="text-small text-secondary">{count}</span>}
      </div>
    </header>
  );
}
