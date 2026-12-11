import { Icon, type IconName } from "./Icon";

/** A large icon on a soft tile (Figma 11:1555 "Selection badge"): 56, radius 16, accent/soft. */
export function IconTile({ icon, node }: { icon: IconName; node?: string }) {
  return (
    <span data-node={node} className="inline-flex size-14 shrink-0 items-center justify-center rounded-5 bg-soft" aria-hidden>
      <Icon name={icon} size={24} tone="brand" />
    </span>
  );
}
