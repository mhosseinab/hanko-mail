// "?other": the Other tab as frames 7c–7f draw it, with Focused Inbox on. Newsletters: Northstar
// Updates (six, two unread), Design Weekly, Rust Lang (two, one unread). Notifications: Papertrail
// (23, one unread), Atlas Travel, GitHub (unread) and Harbour Bank (two). All of it made up.
import type { MessageDetail } from "../../types";
import type { Seed } from "./data";
import { at } from "./clock";

const PERSONAL = 1;
const NORTHSTAR = "news@northstar.example";

const PAPERTRAIL = "receipts@papertrail.example";
const MONTHS = ["September", "August", "July", "June", "May", "April", "March", "February", "January", "December", "November", "October", "September", "August", "July", "June", "May", "April"];

const seed = (from: string, address: string, subject: string, preview: string, date: number, unread: boolean, list: boolean): Seed => ({ from, address, subject, preview, body: [preview], date, account: PERSONAL, unread, list });

export const OTHER_MAIL: Seed[] = [
  seed("Northstar Updates", NORTHSTAR, "Year in review: what you built", "The numbers behind 2026.", at(2, 8, 0), true, true),
  seed("Northstar Updates", NORTHSTAR, "New: shared calendars", "Plan together without the back-and-forth.", at(8, 9, 0), false, true),
  seed("Northstar Updates", NORTHSTAR, "Your November digest", "Eight things worth a look.", at(9, 9, 0), false, true),
  seed("Northstar Updates", NORTHSTAR, "Webinar: focus at work", "Thursday, 17:00 CET.", at(16, 9, 0), false, true),
  seed("Northstar Updates", NORTHSTAR, "Product notes for November", "Faster search, calmer notifications.", at(37, 9, 0), false, true),
  seed("Design Weekly", "issue@designweekly.example", "Issue 112: Calm interfaces", "Five teams on doing less, better.", at(3, 7, 30), false, true),
  seed("Rust Lang", "twir@rust-lang.example", "This Week in Rust 579", "Updates from the Rust community.", at(4, 9, 0), true, true),
  seed("Rust Lang", "twir@rust-lang.example", "This Week in Rust 578", "Updates from the Rust community.", at(11, 9, 0), false, true),
  seed("Papertrail", PAPERTRAIL, "Re: Invoice PT-1182", "We have answered your question about the charge on 1 December.", at(3, 10, 12), false, false),
  seed("Papertrail", PAPERTRAIL, "Your November receipt", "PT-1174 · paid with the card ending 4242.", at(30, 9, 18), false, false),
  seed("Papertrail", PAPERTRAIL, "Your October receipt", "PT-1163 · paid with the card ending 4242.", at(61, 9, 18), false, false),
  seed("Papertrail", PAPERTRAIL, "Your plan renews soon", "Renews on 1 November. Nothing to do.", at(46, 9, 0), false, false),
  // A year and more of older receipts, so the group runs to 23.
  ...MONTHS.map((month, i) => seed("Papertrail", PAPERTRAIL, `Your ${month} receipt`, `PT-${1150 - i * 11} · paid with the card ending 4242.`, at(92 + i * 30, 9, 18), false, false)),
  seed("GitHub", "notifications@github.example", "CI passed on main", "All checks have passed.", at(2, 6, 0), true, false),
  seed("Harbour Bank", "alerts@harbourbank.example", "Your statement is ready", "December's statement is in your account.", at(5, 8, 0), false, false),
  seed("Harbour Bank", "alerts@harbourbank.example", "Card payment received", "Thanks, your card balance is paid.", at(12, 8, 0), false, false),
];

/** The frame's notifications that the inbox already holds go to Other (today's receipt and the
 * itinerary), and December's product notes are unread. */
export function toOther(messages: MessageDetail[]) {
  for (const m of messages) if (m.subject === "Your monthly receipt" || m.subject === "Your itinerary is ready") m.focused = false;
  const receipt = messages.find((m) => m.subject === "Your monthly receipt");
  if (receipt) receipt.preview = "Thanks for your payment.";
  const notes = messages.find((m) => m.subject === "Product notes for December");
  if (notes) Object.assign(notes, { unread: true, fromAddress: NORTHSTAR });
}
