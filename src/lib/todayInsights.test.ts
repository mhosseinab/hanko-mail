import { expect, it } from "vitest";
import { actionFor } from "./dayPlan";
import { inspectMail, proposedDate, businessDate } from "./todayInsights";
import { freeTime, defaults, readingTime } from "./workHours";

const date = new Date(2026, 11, 10, 10);
const mail = { subject: "Invoice", preview: "Please pay by Friday at 15:00.", fromAddress: "billing@example.com", date: date.getTime() / 1000 };

it("distinguishes automated requests from receipts", () => {
  expect(actionFor(mail)).toBe("Task");
  expect(actionFor({ ...mail, preview: "Your payment failed." })).toBe("Task");
  expect(actionFor({ ...mail, preview: "Payment received." })).toBe("Reference");
  expect(inspectMail({ ...mail, preview: "Your flight time has changed" }, false)?.kind).toBe("Travel change");
});

it("anchors evidence to the message, rejects impossible and ambiguous dates and ignores quotes", () => {
  expect(proposedDate(mail.preview, date)).toBe("2026-12-11T15:00");
  expect(proposedDate("due 2026-02-31", date)).toBeUndefined();
  expect(proposedDate("due 04/05/26", date)).toBeUndefined();
  expect(proposedDate("due tomorrow at 9 pm", date)).toBe("2026-12-11T21:00");
  expect(inspectMail({ ...mail, preview: "I’ll send the draft tomorrow." }, true)?.kind).toBe("Promise");
  expect(inspectMail({ ...mail, preview: "> I'll send it tomorrow." }, true)).toBeUndefined();
  expect(businessDate(new Date(2026, 11, 11), 1)).toBe("2026-12-14");
});

it("combines overlapping busy intervals and subtracts lunch and buffers once", () => {
  const at = (hours: number) => new Date(2026, 11, 10, hours).getTime() / 1000;
  const slots = freeTime(date, [{ at: at(11), end: at(13) }, { at: at(12), end: at(14) }],
    { ...defaults, end: "17:00", buffer: 15, lunch: "12:00", pause: 30 });
  expect(slots.minutes).toBe(210);
  expect(slots.gaps[0].end).toBe(at(11) - 900);
  expect(freeTime(new Date(2026, 11, 10, 20), [], defaults).minutes).toBe(0);
});

it("repeats weekday reading after the weekend", () => {
  const friday = new Date(2026, 11, 11, 18);
  expect(new Date(readingTime(friday.getTime(), "weekdays", new Date(2026,11,13,9))!)).toEqual(new Date(2026,11,14,18));
});

it("uses the due date instead of the earlier meeting date", () => {
  const request = inspectMail({ ...mail, preview: "We meet today, please submit by Friday at 11:00." }, false);
  expect(request?.when).toBe("2026-12-11T11:00");
});

it("retains a booking code even when a trip was changed", () => {
  const trip = inspectMail({ ...mail, subject: "Flight delayed", preview: "Booking reference SNBRTD" }, false);
  expect(trip?.kind).toBe("Travel change");
  expect(trip?.code).toBe("SNBRTD");
});
