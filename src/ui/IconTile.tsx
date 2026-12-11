import { Icon, type IconName } from "./Icon";

/** A large icon on a soft tile: 56, radius 16, accent/soft. */
export function IconTile({ icon }: { icon: IconName }) {
  return (
    <span className="inline-flex size-14 shrink-0 items-center justify-center rounded-5 bg-soft" aria-hidden>
      <Icon name={icon} size={24} tone="brand" />
    </span>
  );
}
