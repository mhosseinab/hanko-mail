// The events the event being written overlaps, for the dialog's "Overlaps …" note (frame 37).

interface Timed {
  id: number;
  startUtc: number | null;
  endUtc: number | null;
}

/** The timed events, other than `except`, that overlap [fromMs, toMs); touching ends do not count. */
export function clashes<T extends Timed>(events: T[], fromMs: number, toMs: number, except: number | null): T[] {
  return events.filter((e) => e.id !== except && e.startUtc !== null && e.endUtc !== null && e.startUtc * 1000 < toMs && e.endUtc * 1000 > fromMs);
}
