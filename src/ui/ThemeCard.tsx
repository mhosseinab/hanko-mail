import { FOCUS } from "./Button";

/** A theme to choose (Figma 28:2784): a swatch of it, name and description; the chosen one AI-tinted with the brand border. */
export function ThemeCard({ name, description, swatch, selected, onClick, node }: { name: string; description: string; swatch: "light" | "dark"; selected: boolean; onClick: () => void; node?: string }) {
  return (
    <button
      data-node={node}
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onClick}
      className={`flex w-full cursor-pointer flex-col gap-2 rounded-4 border p-5 text-left ${selected ? "border-brand bg-ai" : "border-border bg-surface hover:bg-subtle"} ${FOCUS}`}
    >
      <span className={`h-14 w-full rounded-3 ${swatch === "dark" ? "bg-sheet-ink" : "border border-border bg-canvas"}`} aria-hidden />
      <span className="text-strong text-primary">{name}</span>
      <span className="text-ui text-secondary">{description}</span>
    </button>
  );
}
