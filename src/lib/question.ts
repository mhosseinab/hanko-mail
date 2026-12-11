// Is the search text a question for Ask Hanko (D05), or words to look for?

const ASKING = /^(who|whom|whose|what|when|where|why|how|which|do|does|did|is|are|was|were|can|could|should|will|would|has|have|had)\b/i;

export function isQuestion(text: string): boolean {
  const t = text.trim();
  return t.length > 3 && (t.endsWith("?") || (ASKING.test(t) && t.split(/\s+/).length >= 3));
}

/** Text split at its citations: "Due Friday. [1]" → ["Due Friday. ", 1, ""]. */
export function citations(text: string): (string | number)[] {
  return text.split(/\s*\[(\d+)\]/).map((part, i) => (i % 2 === 1 ? Number(part) : part));
}
