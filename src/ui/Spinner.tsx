/** Something is under way: a turning ring, which stands still when the computer asks for less motion. */
export function Spinner() {
  return <span aria-hidden="true" className="size-3.5 shrink-0 animate-spin rounded-pill border-2 border-border border-t-brand motion-reduce:animate-none" />;
}
