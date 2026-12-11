/** A 28-high row naming a group of a list: "Today", "Pinned", "Needs attention". */
export function GroupLabel({ label }: { label: string }) {
  return (
    <div role="presentation" className="flex h-7 w-full items-center bg-subtle px-4">
      <span className="text-small text-secondary">{label}</span>
    </div>
  );
}
