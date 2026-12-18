import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode, type UIEvent } from "react";

// Draws only the rows in view (plus a few), so a folder of 50,000 messages keeps a small document.
// Every row has a known height; the scroll area is the sum of them.
export interface VirtualItem {
  key: string | number;
  height: number;
  render: () => ReactNode;
}

const OVERSCAN = 600;

/** `scrollTo` brings a row to the top; a new `n` scrolls again to the same row. `onNearEnd` (given while
 * there is more) loads more: near the end, and while the rows do not fill the list; one load at a time. */
export function VirtualRows({ items, onNearEnd, label, scrollTo }: { items: VirtualItem[]; onNearEnd?: () => Promise<unknown> | void; label: string; scrollTo?: { key: string | number; n: number } | null }) {
  const box = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ top: 0, height: 1000 });
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const on = () => setView({ top: el.scrollTop, height: el.clientHeight });
    on();
    const ro = new ResizeObserver(on);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  // The last offset is the bottom edge. A scroll changes only the visible interval.
  const offsets = useMemo(() => {
    const tops = [0];
    for (const item of items) tops.push(tops[tops.length - 1] + item.height);
    return tops;
  }, [items]);
  const total = offsets[items.length];
  const targetTop = useMemo(() => {
    const target = scrollTo ? items.findIndex((it) => it.key === scrollTo.key) : -1;
    return target >= 0 ? offsets[target] : null;
  }, [items, offsets, scrollTo]);
  useLayoutEffect(() => {
    if (box.current && targetTop !== null) box.current.scrollTop = targetTop;
    // eslint-disable-next-line react-hooks/exhaustive-deps -- scroll once per jump, not on every layout
  }, [scrollTo?.n]);
  const loading = useRef(false);
  const [, setLoads] = useState(0);
  const askMore = () => {
    if (!onNearEnd || loading.current) return;
    loading.current = true;
    // A load that added no rows (a page folded into rows already drawn) looks again once it is done.
    const done = (ok: boolean) => ((loading.current = false), ok && setLoads((n) => n + 1));
    void Promise.resolve(onNearEnd()).then(() => done(true), () => done(false));
  };
  const nearEnd = view.top + view.height > total - 2000;
  useEffect(() => {
    if (nearEnd) askMore();
  });
  const from = view.top - OVERSCAN;
  const to = view.top + view.height + OVERSCAN;
  let first = 0;
  let end = items.length;
  while (first < end) {
    const mid = Math.floor((first + end) / 2);
    if (offsets[mid + 1] < from) first = mid + 1;
    else end = mid;
  }
  let last = first;
  while (last < items.length && offsets[last] < to) last++;
  const onScroll = (e: UIEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    setView({ top: el.scrollTop, height: el.clientHeight });
    if (el.scrollTop + el.clientHeight > total - 2000) askMore();
  };
  return (
    <div ref={box} role="list" aria-label={label} onScroll={onScroll} className="min-h-0 flex-1 overflow-y-auto">
      <div className="relative w-full" style={{ height: total }}>
        {items.slice(first, last).map((it, i) => (
          <div key={it.key} role="listitem" className="absolute inset-x-0" style={{ top: offsets[first + i], height: it.height }}>
            {it.render()}
          </div>
        ))}
      </div>
    </div>
  );
}
