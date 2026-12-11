/** A 1 px line in the border colour, across or down its container. Layout helper. */
export function Divider({ vertical = false }: { vertical?: boolean }) {
  return <div role="separator" aria-orientation={vertical ? "vertical" : "horizontal"} className={vertical ? "w-px self-stretch bg-border" : "h-px w-full bg-border"} />;
}
