// Recipients as the composer's chips (D03): a list of "Name <address>" or bare addresses.

/** Split a recipient list on commas and semicolons outside quotes and angle brackets. */
export function splitRecipients(text: string): string[] {
  const out: string[] = [];
  let cur = "";
  let quoted = false;
  let angle = false;
  for (const ch of text) {
    if (ch === '"') quoted = !quoted;
    else if (ch === "<" && !quoted) angle = true;
    else if (ch === ">" && !quoted) angle = false;
    if ((ch === "," || ch === ";") && !quoted && !angle) {
      if (cur.trim()) out.push(cur.trim());
      cur = "";
    } else cur += ch;
  }
  if (cur.trim()) out.push(cur.trim());
  return out;
}

/** The address of an entry: inside <…>, or the entry itself. */
export function addressOf(entry: string): string {
  const m = /<([^<>]*)>\s*$/.exec(entry);
  return (m ? m[1] : entry).trim();
}

/** What a chip shows: the name, or the address when there is none. */
export function chipLabel(entry: string): string {
  const m = /^\s*"?([^"<]*?)"?\s*<[^<>]*>\s*$/.exec(entry);
  return m && m[1].trim() ? m[1].trim() : addressOf(entry);
}

/** A plausible address: one @, something before it, a dot in the name after it, no spaces. */
export function validAddress(entry: string): boolean {
  return /^[^\s@<>(),;:"]+@[^\s@<>(),;:"]+\.[^\s@<>(),;:".]{2,}$/.test(addressOf(entry));
}

export const joinRecipients = (entries: string[]) => entries.join(", ");
