// Mail with attached files, and what stands in them, for the search in files and the search by meaning.
// All of it is in Archive, read, and older than what the design shows.
import { at } from "./clock";
import type { Seed } from "./data";

const [PERSONAL, WORK] = [1, 2];
const CLARA = { from: "Clara Vogt", address: "clara.vogt@vogtproperty.example", account: WORK, role: "archive" } as const;
const JONAS = { from: "Jonas Frei", address: "jonas.frei@northstar.example", account: WORK, role: "archive" } as const;

export const FILE_MAIL: Seed[] = [
  { ...CLARA, subject: "Office lease papers", preview: "The lease for the new rooms, ready to file.", body: ["Hi Alex,", "The lease for the new rooms, ready to file.", "Clara"], date: at(44, 10, 5), files: [["office-lease.pdf", 182 * 1024]] },
  { ...CLARA, subject: "The page you signed", preview: "Here is the scan.", body: ["Hi Alex,", "Here is the scan.", "Clara"], date: at(43, 15, 20), files: [["lease-signed-scan.pdf", 940 * 1024]] },
  { ...CLARA, subject: "Keys for the new place", preview: "You can pick them up at our desk.", body: ["Hi Alex,", "You can pick them up at our desk.", "Clara"], date: at(42, 9, 40) },
  { ...JONAS, subject: "Budget for 2027", preview: "The numbers are in the sheet, with the new tenancy.", body: ["Hi Alex,", "The numbers are in the sheet, with the new tenancy.", "Jonas"], date: at(45, 11, 30), files: [["budget-2027.xlsx", 24 * 1024]] },
  { ...JONAS, subject: "Salary bands", preview: "The file is locked; I will call you.", body: ["Hi Alex,", "The file is locked; I will call you.", "Jonas"], date: at(46, 16, 10), files: [["salary-bands.pdf", 88 * 1024]] },
  { from: "Alder Insurance", address: "service@alderinsurance.example", subject: "Home insurance policy", preview: "Your policy for the coming year.", body: ["Your policy for the coming year.", "Alder Insurance"], date: at(47, 8, 0), account: PERSONAL, role: "archive", files: [["home-policy.pdf", 130 * 1024]] },
];

/** One page of a file; a sheet has no pages. */
export interface FilePage {
  page: number | null;
  text: string;
}

/** What was read, by file name. A scan, a locked file and one that was not downloaded have no text. */
export const FILE_TEXT: Record<string, FilePage[] | "scan" | "locked"> = {
  "office-lease.pdf": [
    { page: 1, text: "Lease for the rooms at 12 Quay Street, second floor. The lease starts on 2027-02-01." },
    { page: 2, text: "The monthly rent is EUR 3,400.00. Two parking spaces are included." },
    { page: 3, text: "The notice period is six months. Notice is given in writing to clara.vogt@vogtproperty.example." },
  ],
  "lease-signed-scan.pdf": "scan",
  "budget-2027.xlsx": [{ page: null, text: "Travel 12,000.00\nTraining 8,500.00\nSoftware 21,300.00" }],
  "salary-bands.pdf": "locked",
  "home-policy.pdf": [{ page: 1, text: "The policy covers the household. The notice period is three months." }],
  "launch-checklist-v3.pdf": [{ page: 1, text: "Launch checklist. Three open items." }],
};
