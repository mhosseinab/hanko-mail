/** A key hint (Figma 7:167 "/", 49:4375): keys on the surface tint, small text. */
/** `on="surface"`: drawn on a surface, so the keys take the subtle tint (the shortcut list, 49:4362). */
export function Kbd({ keys, on = "subtle", node }: { keys: string[]; on?: "subtle" | "surface"; node?: string }) {
  const key = (k: string, n?: string) => (
    <kbd key={k} data-node={n} className={`inline-flex shrink-0 items-center rounded-2 ${on === "surface" ? "bg-subtle" : "bg-surface"} px-2 py-1 font-sans text-small text-secondary`}>
      {k}
    </kbd>
  );
  if (keys.length === 1) return key(keys[0], node);
  return (
    <span data-node={node} className="inline-flex shrink-0 items-center gap-1">
      {keys.map((k) => key(k))}
    </span>
  );
}
