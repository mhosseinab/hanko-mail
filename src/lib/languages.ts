// The languages a message can be translated into. The model is told the English name; the list shows both.

interface Language {
  /** The ISO 639-1 code, as in the device's locale. */
  code: string;
  /** The English name, which the model is given. */
  name: string;
  /** The name in the language itself. */
  own: string;
}

export const LANGUAGES: Language[] = [
  { code: "ar", name: "Arabic", own: "العربية" },
  { code: "bg", name: "Bulgarian", own: "Български" },
  { code: "zh", name: "Chinese", own: "中文" },
  { code: "hr", name: "Croatian", own: "Hrvatski" },
  { code: "cs", name: "Czech", own: "Čeština" },
  { code: "da", name: "Danish", own: "Dansk" },
  { code: "nl", name: "Dutch", own: "Nederlands" },
  { code: "en", name: "English", own: "English" },
  { code: "fi", name: "Finnish", own: "Suomi" },
  { code: "fr", name: "French", own: "Français" },
  { code: "de", name: "German", own: "Deutsch" },
  { code: "el", name: "Greek", own: "Ελληνικά" },
  { code: "he", name: "Hebrew", own: "עברית" },
  { code: "hi", name: "Hindi", own: "हिन्दी" },
  { code: "hu", name: "Hungarian", own: "Magyar" },
  { code: "id", name: "Indonesian", own: "Bahasa Indonesia" },
  { code: "it", name: "Italian", own: "Italiano" },
  { code: "ja", name: "Japanese", own: "日本語" },
  { code: "ko", name: "Korean", own: "한국어" },
  { code: "no", name: "Norwegian", own: "Norsk" },
  { code: "fa", name: "Persian", own: "فارسی" },
  { code: "pl", name: "Polish", own: "Polski" },
  { code: "pt", name: "Portuguese", own: "Português" },
  { code: "ro", name: "Romanian", own: "Română" },
  { code: "ru", name: "Russian", own: "Русский" },
  { code: "sk", name: "Slovak", own: "Slovenčina" },
  { code: "es", name: "Spanish", own: "Español" },
  { code: "sv", name: "Swedish", own: "Svenska" },
  { code: "th", name: "Thai", own: "ไทย" },
  { code: "tr", name: "Turkish", own: "Türkçe" },
  { code: "uk", name: "Ukrainian", own: "Українська" },
  { code: "vi", name: "Vietnamese", own: "Tiếng Việt" },
];

/** The languages written right to left, by English name. */
const RIGHT_TO_LEFT = new Set(["Arabic", "Hebrew", "Persian"]);

/** Which way text in a language (by English name) reads. */
export const direction = (name: string): "rtl" | "ltr" => (RIGHT_TO_LEFT.has(name) ? "rtl" : "ltr");

/** The language of a locale such as "pt-BR", when it is in the list. */
export const deviceLanguage = (locale: string): Language | undefined => LANGUAGES.find((l) => l.code === locale.split("-")[0].toLowerCase());

/** The list with the device's language first and the one last chosen (by English name) after it. */
export function languagesFor(locale: string, chosen?: string): Language[] {
  const first = [deviceLanguage(locale)?.name, chosen].filter((n, i, all): n is string => !!n && all.indexOf(n) === i);
  const ahead = first.map((n) => LANGUAGES.find((l) => l.name === n)).filter((l): l is Language => !!l);
  return [...ahead, ...LANGUAGES.filter((l) => !ahead.includes(l))];
}
