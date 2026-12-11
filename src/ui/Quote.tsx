/** Quoted text: a line at the left, secondary text (the quoted original, 49:4336). */
export function Quote({ paragraphs }: { paragraphs: string[] }) {
  return (
    <blockquote className="m-0 ml-2 flex max-w-[720px] flex-col gap-2 border-l-2 border-border pl-4">
      {paragraphs.map((p, i) => (
        <p key={i} className="m-0 whitespace-pre-line text-ui text-secondary">{p}</p>
      ))}
    </blockquote>
  );
}
