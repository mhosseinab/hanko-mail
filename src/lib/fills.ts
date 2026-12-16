// Template fill-ins: <mark> in the composer's HTML, left for the writer to replace.

/** How many fill-ins the HTML still has. */
export const fillsLeft = (html: string) => (html.match(/<mark[\s>]/gi) ?? []).length;
