// The Today page's day line: where each pin sits (x as a fraction of 08:00–20:00) and in which of
// two lanes, so pins never overlap and no pin's stem runs through another pin's label.

interface Pin { at: number; label: string }
interface Placed<T extends Pin> { pin: T; x: number; lane: 0 | 1; flip: boolean }

const FROM = 8, TO = 20;
/** Where a time falls on the line, 0 at 08:00 and 1 at 20:00, clamped. */
export function fraction(at: Date): number {
  const h = at.getHours() + at.getMinutes() / 60;
  return Math.min(1, Math.max(0, (h - FROM) / (TO - FROM)));
}

/** A pin's time: "17:00", or "Overdue" for a deadline from before `startOfDay`. */
export function pinTime(at: number, startOfDay: number): string {
  return at < startOfDay ? "Overdue" : new Date(at * 1000).toTimeString().slice(0, 5);
}

/** Lanes for pins on a line `width` px wide; a label is about 6.5 px a letter plus 40 for its icon
 * and padding, and may run 24 px past the end before it flips to the pin's left. */
export function placePins<T extends Pin>(pins: T[], width: number): Placed<T>[] {
  const out: Placed<T>[] = [];
  const spans: [number, number, 0 | 1][] = [];
  const upperStems: number[] = [];
  for (const pin of [...pins].sort((a, b) => a.at - b.at)) {
    const x = fraction(new Date(pin.at * 1000));
    const px = x * width, w = pin.label.length * 6.5 + 40;
    const flip = px - 12 + w > width + 24;
    const left = flip ? px + 12 - w : px - 12, right = left + w;
    // An upper pin's stem runs down through the lower lane: neither may cross the other's label.
    const stemFree = (lane: 0 | 1) => (lane === 0 ? spans.filter((s) => s[2] === 1).every(([l, r]) => px < l || px > r) : upperStems.every((x) => x < left || x > right));
    const fits = (lane: 0 | 1) => spans.filter((s) => s[2] === lane).every(([l, r]) => right + 8 < l || left > r + 8) && stemFree(lane);
    // With no room in either lane the pin stays off the line; the page lists it under the line.
    if (!fits(0) && !fits(1)) continue;
    const lane: 0 | 1 = fits(0) ? 0 : 1;
    if (lane === 0) upperStems.push(px);
    out.push({ pin, x, lane, flip });
    spans.push([left, right, lane]);
  }
  return out;
}
