// A suggested reply's text (paragraphs split by blank lines) as the composer's HTML.
const escape = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

export const suggestionHtml = (text: string) =>
  text.split(/\n{2,}/).map((p) => p.trim()).filter(Boolean).map((p) => `<p>${escape(p).replace(/\n/g, "<br>")}</p>`).join("");
