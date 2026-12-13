import type { ReactNode } from "react";
import { ScrollStack } from "./ScrollStack";

interface PageStackProps {
  /** The pages so far, as PNG in Base64. An empty one cannot be shown. */
  pictures: string[];
  /** How many pages there are in all. */
  total: number;
  /** The reader came near the last of `pictures`. Called once for each number of pictures. */
  onNearEnd: () => void;
  /** Shown after the pages: that more is coming, or why not. */
  children?: ReactNode;
}

/** The pages of a document one under the other. */
export function PageStack({ pictures, total, onNearEnd, children }: PageStackProps) {
  return (
    <ScrollStack label="Pages" count={pictures.length} onNearEnd={onNearEnd} end={children}>
      {pictures.map((picture, i) =>
        picture ? (
          <img key={i} src={`data:image/png;base64,${picture}`} alt={`Page ${i + 1} of ${total}`} className="block w-full border border-border" />
        ) : (
          <p key={i} className="m-0 border border-border bg-surface p-4 text-ui text-muted">{`Page ${i + 1} cannot be shown.`}</p>
        ),
      )}
    </ScrollStack>
  );
}
