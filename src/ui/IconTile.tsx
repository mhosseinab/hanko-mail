import { Icon, type IconName } from "./Icon";

/** A large icon on a soft tile: 56, radius 16, accent/soft. `small`: 36, radius 8, a 20 px icon,
 * beside a dialog's title (frame 12b). `warning`: the warning colour on its soft fill (frame 4b). */
export function IconTile({ icon, size = "large", tone = "brand" }: { icon: IconName; size?: "large" | "small"; tone?: "brand" | "warning" }) {
  const box = size === "small" ? "size-9 rounded-3" : "size-14 rounded-5";
  return (
    <span className={`inline-flex ${box} shrink-0 items-center justify-center ${tone === "warning" ? "bg-warning-bg" : "bg-soft"}`} aria-hidden>
      <Icon name={icon} size={size === "small" ? 20 : 24} tone={tone} />
    </span>
  );
}
