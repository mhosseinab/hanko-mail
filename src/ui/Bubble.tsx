/** What the reader asked: the selected tint, radius 12, padding 12. */
export function Bubble({ children }: { children: string }) {
  return (
    <div className="flex min-h-11 w-full items-center rounded-4 bg-selected px-3 py-3 text-ui text-primary">
      {children}
    </div>
  );
}
