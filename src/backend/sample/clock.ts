/** The design's "now": Thursday 10 December 2026, 10:30, local time. Every sample date is relative to it. */
export const SAMPLE_NOW = new Date(2026, 11, 10, 10, 30, 0);

/** A time `days` days before SAMPLE_NOW at the given clock time, in Unix seconds. */
export function at(days: number, h: number, m: number): number {
  const d = new Date(SAMPLE_NOW.getFullYear(), SAMPLE_NOW.getMonth(), SAMPLE_NOW.getDate() - days, h, m);
  return Math.floor(d.getTime() / 1000);
}

/** SAMPLE_NOW in Unix seconds. */
export const sampleSeconds = () => Math.floor(SAMPLE_NOW.getTime() / 1000);
