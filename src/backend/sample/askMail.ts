// Mail for Ask Hanko that the design does not draw: enough invoices and delivery notices that six
// messages are not all of them. All of it is in Archive, read, and older than what the design shows.
import type { Seed } from "./data";
import { at } from "./clock";

const WORK = 2;
const isoDay = (days: number) => {
  const d = new Date(at(days, 12, 0) * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Newest first: what it was for, the total as the invoice writes it, and whether it gives a due date. */
const INVOICES: [string, string, boolean][] = [
  ["Business cards", "EUR 184.50", true],
  ["Launch posters", "EUR 1,240.00", true],
  ["Letterheads", "EUR 96.75", true],
  ["Window stickers", "EUR 310.20", true],
  ["Trade fair banners", "EUR 2,085.40", true],
  ["Product leaflets", "EUR 428.00", true],
  ["US mailing cards", "USD 640.00", true],
  ["Envelopes", "EUR 72.15", true],
  ["Sample prints", "45.00", true],
  ["Notebooks", "EUR 515.90", true],
  ["Folders", "EUR 267.30", true],
  ["Name badges", "EUR 58.00", false],
  ["Autumn brochure", "EUR 1,730.60", true],
  ["Proofs", "EUR 39.95", false],
];

const invoices = INVOICES.map(([what, total, dated], i): Seed => {
  const days = 8 + 7 * i;
  const line = `The total is ${total}${dated ? `, due ${isoDay(days - 30)}` : ""}.`;
  return { from: "Harbour Print", address: "billing@harbourprint.example", subject: `Invoice HP-${1114 - i}`, preview: what, body: [`${what} for Northstar.`, line, "Harbour Print"], date: at(days, 8, 15), account: WORK, role: "archive" };
});

const STEPS = [
  "The pallet was collected from the printer.", "The pallet reached the depot in Basel.", "Customs asked for a second copy of the papers.", "The papers were accepted.", "The truck left Basel at 06:40.",
  "Roadworks cost the truck two hours.", "The pallet reached the depot in Cologne.", "One box was repacked.", "The weight was checked again.", "The truck left Cologne at 05:15.",
  "The pallet reached the local depot.", "The driver will call before arriving.", "The delivery moved to the afternoon.", "The pallet was signed for at reception.",
];

/** One long conversation. The sample model fails on the third part of it, see askAnswer.ts. */
const deliveries = STEPS.map((step, i): Seed => ({
  from: "Northline Freight", address: "tracking@northline.example", subject: `Delivery update ${i + 1}`, preview: step, body: [step, "Northline Freight"], date: at(30 - i, 7, 5), account: WORK, role: "archive", thread: "northline-delivery",
}));

export const ASK_MAIL: Seed[] = [
  ...invoices,
  // Its text is not on this computer: only the subject can be searched.
  { from: "Harbour Print", address: "billing@harbourprint.example", subject: "Invoice statement for November", preview: "", body: [], date: at(9, 8, 30), account: WORK, role: "archive", files: [["statement-november.pdf", 61 * 1024]] },
  ...deliveries,
];
