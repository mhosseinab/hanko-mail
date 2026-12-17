// Template fill-ins: <mark> in the composer's HTML, left for the writer to replace.

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', "#39": "'", nbsp: " " };

/** Only the tags of inline formatting: bold on part of a fill-in splits its <mark>, and the parts are one fill-in, as Tab takes them. */
const JOINS = /^(?:<\/?(?:strong|b|em|i|u|s|a|span|code)(?:\s[^>]*)?>)*$/i;

/** The texts of the fill-ins the HTML still has, in order ("what comes next"). */
export const fillTexts = (html: string) => {
  const texts: string[] = [];
  let end = -1;
  for (const m of html.matchAll(/<mark(?:\s[^>]*)?>([\s\S]*?)<\/mark>/gi)) {
    const text = m[1].replace(/<[^>]*>/g, "").replace(/&(amp|lt|gt|quot|#39|nbsp);/g, (_, e: string) => ENTITIES[e]);
    if (end >= 0 && JOINS.test(html.slice(end, m.index))) texts[texts.length - 1] += text;
    else texts.push(text);
    end = m.index + m[0].length;
  }
  return texts;
};

/** How many fill-ins the HTML still has. */
export const fillsLeft = (html: string) => fillTexts(html).length;
