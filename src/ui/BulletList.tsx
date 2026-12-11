/** A list with bullets, items 24 apart in line height (What's new, 41:4205); `tight`: lines of 20,
 * 12 between items, as in the narrow sheet (R11, 43:4751). */
export function BulletList({ items, node, tight }: { items: string[]; node?: string; tight?: boolean }) {
  return (
    <ul data-node={node} className={`m-0 flex list-disc flex-col px-6 pl-[42px] marker:text-muted ${tight ? "gap-3 py-5" : "gap-2 pb-[18px] pt-[18px]"}`}>
      {items.map((c) => (
        <li key={c} className={`text-ui text-primary ${tight ? "leading-5" : "leading-6"}`}>{c}</li>
      ))}
    </ul>
  );
}
