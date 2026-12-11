import { Foundations } from "../../design/Foundations";
import { Controls } from "./Controls";
import { Mail } from "./Mail";
import { Patterns } from "./Patterns";
import { Overlays } from "./Overlays";
import { Primitives } from "./Primitives";

/** The gallery screen: every part of the design system, laid out as the Components page (3:3), at its page coordinates. */
export function Gallery() {
  return (
    <main className="relative w-[3200px] h-[4900px]">
      <Primitives />
      <Controls />
      <Overlays />
      <Mail />
      <Patterns />
      <div className="absolute left-[1900px] top-[200px]">
        <Foundations />
      </div>
    </main>
  );
}
