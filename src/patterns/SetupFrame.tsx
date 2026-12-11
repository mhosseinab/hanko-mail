import type { ReactNode } from "react";

/** Account set-up (Figma 14:1805): the welcome on the soft ground, 650 wide; the step on the surface. */
export function SetupFrame({ welcome, top, nodes, children }: { welcome: ReactNode; /** The step's top padding: 180 for the choice, 48 for the form. */ top: 180 | 48; nodes?: { welcome: string; step: string }; children: ReactNode }) {
  return (
    <div className="flex h-full min-h-0 w-full overflow-auto bg-surface">
      <section data-node={nodes?.welcome} aria-label="Welcome" className="flex w-[650px] shrink-0 flex-col gap-7 bg-soft px-[88px] pt-40 max-[900px]:hidden">
        {welcome}
      </section>
      <main data-node={nodes?.step} className={`flex min-w-0 flex-1 flex-col gap-6 bg-surface px-[108px] max-[900px]:px-6 ${top === 180 ? "pt-[180px]" : "pt-12"}`}>
        {children}
      </main>
    </div>
  );
}
