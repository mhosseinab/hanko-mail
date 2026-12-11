import type { ReactNode } from "react";

/** Account set-up (Figma 14:1805): the welcome on the soft ground, 650 wide; the step on the surface.
 * The page scrolls as one, only when the window is too short; the columns stretch together, so the
 * soft ground always reaches the bottom. Short windows get smaller top padding. */
export function SetupFrame({ welcome, top, nodes, children }: { welcome: ReactNode; /** The step's top padding: 180 for the choice, 48 for the form. */ top: 180 | 48; nodes?: { welcome: string; step: string }; children: ReactNode }) {
  return (
    <div className="h-full min-h-0 w-full overflow-y-auto bg-surface">
      <div className="flex min-h-full">
        <section data-node={nodes?.welcome} aria-label="Welcome" className="flex w-[650px] shrink-0 flex-col gap-7 bg-soft px-[88px] pt-40 pb-12 max-[1100px]:hidden [@media(max-height:820px)]:pt-16 [@media(max-height:820px)]:pb-6">
          {welcome}
        </section>
        <main data-node={nodes?.step} className={`flex min-w-0 flex-1 flex-col gap-6 bg-surface px-[108px] pb-12 max-[1200px]:px-12 [@media(max-height:820px)]:pb-6 ${top === 180 ? "pt-[180px] [@media(max-height:820px)]:pt-16" : "pt-12"}`}>
          {children}
        </main>
      </div>
    </div>
  );
}
