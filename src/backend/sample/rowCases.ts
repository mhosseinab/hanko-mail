// "?rows": rows that test the mail row's top line and snippet in Archive: a long sender name with a
// flag and last year's date, this year's older dates, and a snippet led by the invisible padding that
// mailings put before their text. Made up.
import type { Seed } from "./data";
import { at } from "./clock";

const seed = (from: string, address: string, subject: string, preview: string, date: number, flagged = false): Seed => ({ from, address, subject, preview, body: [preview], date, account: 1, role: "archive", flagged });

export const ROW_CASES: Seed[] = [
  seed("Sairam from The Quiet Garden Foundation Europe", "sairam@quietgarden.example", "An evening of breathing together", "Join us online for a calm hour.", at(372, 9, 0), true),
  seed("", "service@greenpower.example", "100% FAIR: Umstellung auf viertelstündliche Abrechnung", `${"\u034f\u200c\u00ad ".repeat(80)}Ihr Stromtarif ändert sich im Januar.`, at(31, 9, 0)),
  seed("Alexa aus der Beratungsstelle der Kammer Wien", "alexa@kammer.example", "Ihre Anfrage", "Wir melden uns in den nächsten Tagen bei Ihnen.", at(141, 9, 0), true),
];
