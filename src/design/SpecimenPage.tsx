import type { ReactNode } from "react";

/** A design page that shows specimens under captions (e.g. "Short notices", frame 31:3253). Design screens only. */
export function SpecimenPage({ title, text, sections }: { title: string; text: string; sections: [string, ReactNode][] }) {
  return (
    <div className="flex min-h-screen flex-col bg-canvas p-8">
      <h1 className="m-0 flex h-8 items-center text-title text-primary">{title}</h1>
      <p className="m-0 mt-[22px] text-body text-secondary">{text}</p>
      {sections.map(([caption, specimen], i) => (
        <section key={caption} className={`flex flex-col gap-2 ${i === 0 ? "mt-5" : "mt-[22px]"}`}>
          <span className="flex h-[18px] items-center text-caption uppercase text-muted">{caption}</span>
          {specimen}
        </section>
      ))}
    </div>
  );
}
