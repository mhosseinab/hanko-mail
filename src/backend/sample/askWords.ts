// The words a question is searched by in the sample backend, in place of a model.

const STOP_WORDS = new Set(
  ("a about all allowed am an and any anything are at attached attachment attachments be been came can come could count did do does find flagged for from get give go had has have how i in into is it its last latest list mail mails many me mention mentions message messages month most my need newest of on or our received recent say send sent show so starred tell that the their them there these they this those to today unread us was we week were what when where which who whose why will with would write wrote year yesterday you your email emails").split(" "),
);

/** The words of a text worth searching for, as they would stand in mail: "deliveries" is "delivery". */
export function keywords(text: string): string[] {
  const words = text.toLowerCase().match(/[\p{L}\p{N}]+(?:-[\p{L}\p{N}]+)*/gu) ?? [];
  const kept = words.filter((w) => w.length > 1 && !STOP_WORDS.has(w)).map((w) => (w.length < 5 ? w : w.replace(/ies$/, "y").replace(/([^s])s$/, "$1")));
  return [...new Set(kept)];
}

/** How many of the words stand in a text. */
export const holds = (text: string, words: string[]) => words.filter((w) => text.toLowerCase().includes(w.toLowerCase())).length;

/** Words the mail uses where the question has others. */
export const synonyms = (question: string): string[] =>
  /\bneed to do\b|\bsign-?off\b/i.test(question) ? ["sign-off", "approved"]
  : /\bwaiting for\b/i.test(question) ? ["share", "opens"]
  : /\binvoices?\b/i.test(question) ? ["receipt"]
  : [];
