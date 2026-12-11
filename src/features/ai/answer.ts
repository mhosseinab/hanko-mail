// An answer's text as the views show it: an optional heading, then paragraphs with citations.
import { citations } from "../../lib/question";

interface Shaped {
  heading: string | null;
  paragraphs: (string | number)[][];
}

/** "Your next steps\n\nReview … [1]\n\nTheo … [2]": a first short line without citations is the heading. */
export function shape(text: string, lines = false): Shaped {
  const blocks = text.split(lines ? /\n+/ : /\n{2,}/).map((b) => b.trim()).filter(Boolean);
  const first = blocks[0] ?? "";
  const heading = blocks.length > 1 && !/\[\d+\]/.test(first) && first.length < 60 ? first : null;
  return { heading, paragraphs: (heading ? blocks.slice(1) : blocks).map(citations) };
}

/** The numbers an answer cites, in order, once each. */
export function cited(text: string): number[] {
  return [...new Set([...text.matchAll(/\[(\d+)\]/g)].map((m) => Number(m[1])))];
}
