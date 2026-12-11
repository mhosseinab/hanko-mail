/** A 28-high row naming a group of a list: "Today", "Pinned", "Needs attention" (Figma 7:351). */
export function GroupLabel({ label, node }: { label: string; node?: string }) {
  return (
    <div data-node={node} role="presentation" className="flex h-7 w-full items-center bg-subtle px-4">
      <span className="text-small text-secondary">{label}</span>
    </div>
  );
}
