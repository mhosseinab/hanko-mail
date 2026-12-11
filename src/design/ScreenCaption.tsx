/** The caption the design draws above a specimen (e.g. "macOS" over 33:4123). Design screens only. */
export function ScreenCaption({ title, text }: { title: string; text: string }) {
  return (
    <div className="flex h-6 items-center gap-3 px-6">
      <span className="text-heading text-primary">{title}</span>
      <span className="truncate text-ui text-secondary">{text}</span>
    </div>
  );
}
