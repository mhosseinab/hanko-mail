// Template fill-ins: <mark> in the composer's HTML, left for the writer to replace.

/** How many fill-ins the HTML still has. */
export const fillsLeft = (html: string) => (html.match(/<mark[\s>]/gi) ?? []).length;

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', "#39": "'", nbsp: " " };

/** The texts of the fill-ins the HTML still has, in order ("what comes next"). */
export const fillTexts = (html: string) =>
  [...html.matchAll(/<mark(?:\s[^>]*)?>([\s\S]*?)<\/mark>/gi)].map((m) => m[1].replace(/<[^>]*>/g, "").replace(/&(amp|lt|gt|quot|#39|nbsp);/g, (_, e: string) => ENTITIES[e]));
