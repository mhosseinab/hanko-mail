import { Tag, type TagTone } from "../ui/Tag";

/** The subject with its tags and count. */
export function ConversationHeader({ subject, tags, count, narrow }: { subject: string; tags: { label: string; tone: TagTone }[]; count?: string; /** The narrow window's spacing: 12 between, the tag row 26. */ narrow?: boolean }) {
  return (
    <header className={`flex w-full flex-col ${narrow ? "gap-3" : "gap-2"}`}>
      <h1 className="m-0 text-subject text-primary">{subject}</h1>
      <div className={`flex ${narrow ? "h-[26px]" : "h-6"} items-center gap-2`}>
        {tags.map((t) => (
          <Tag key={t.label} tone={t.tone}>
            {t.label}
          </Tag>
        ))}
        {count && <span className="text-small text-secondary">{count}</span>}
      </div>
    </header>
  );
}
