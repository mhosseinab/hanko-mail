// A suggested reply's text (paragraphs split by blank lines) as the composer's HTML.
const escape = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

export const suggestionHtml = (text: string) =>
  text.split(/\n{2,}/).map((p) => p.trim()).filter(Boolean).map((p) => `<p>${escape(p).replace(/\n/g, "<br>")}</p>`).join("");

const unescape = (s: string) => s.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");

/** The engine's suggestion HTML (paragraphs as above) back as plain paragraphs to show. */
export const suggestionParagraphs = (html: string) =>
  [...html.matchAll(/<p>([\s\S]*?)<\/p>/g)].map((m) => unescape(m[1].replace(/<br>/g, "\n")));
