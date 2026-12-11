/** A key hint: keys on the surface tint, small text. */
/** `on="surface"`: drawn on a surface, so the keys take the subtle tint (the shortcut list). */
export function Kbd({ keys, on = "subtle" }: { keys: string[]; on?: "subtle" | "surface" }) {
  const key = (k: string) => (
    <kbd key={k} className={`inline-flex shrink-0 items-center rounded-2 ${on === "surface" ? "bg-subtle" : "bg-surface"} px-2 py-1 font-sans text-small text-secondary`}>
      {k}
    </kbd>
  );
  if (keys.length === 1) return key(keys[0]);
  return (
    <span className="inline-flex shrink-0 items-center gap-1">
      {keys.map((k) => key(k))}
    </span>
  );
}
