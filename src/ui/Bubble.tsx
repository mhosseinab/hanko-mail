/** What the reader asked (Figma 7:968 "Your question"): the selected tint, radius 12, padding 12. */
export function Bubble({ children, node }: { children: string; node?: string }) {
  return (
    <div data-node={node} className="flex min-h-11 w-full items-center rounded-4 bg-selected px-3 py-3 text-ui text-primary">
      {children}
    </div>
  );
}
