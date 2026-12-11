import { Tag } from "./Tag";

/** A number beside a title (Figma "Tag/12" in 7:330): the brand tag with a count. */
export function Count({ value, node }: { value: number; node?: string }) {
  return (
    <Tag tone="brand" node={node}>
      {value.toLocaleString()}
    </Tag>
  );
}
