import { BlockButton } from "../ui/BlockButton";

/**
 * A timed event placed in a day column ("Event block", 177:13748). `top` and `height` are shares
 * of the day; `column` of `columns` is its place among the blocks it overlaps. A block too short
 * for two lines (`oneLine`) shows "09:30 Standup"; a taller one the title over the time and where
 * ("12:30 – 13:15 · Café Lume").
 */
export function EventBlock({ hue, title, time, start, place, label, top, height, column, columns, oneLine, selected, focusable, onClick, onMove, onFocus }: {
  hue: number; title: string; time: string; start: string; place?: string; label: string;
  top: number; height: number; column: number; columns: number; oneLine: boolean;
  selected?: boolean; focusable: boolean; onClick: () => void; onMove: (by: 1 | -1) => void; onFocus: () => void;
}) {
  const share = 100 / columns;
  // 2 px apart from the column's edges and from each other, 1 px from the block below.
  const style = {
    top: `${top * 100}%`, height: `calc(${height * 100}% - 1px)`,
    left: `calc(${column * share}% + 2px)`, width: `calc(${share}% - 4px)`,
  };
  return (
    <span className={`absolute flex min-h-4.5 ${selected ? "z-[2]" : "z-[1]"}`} style={style}>
      <BlockButton hue={hue} label={label} selected={selected} focusable={focusable} onClick={onClick} onMove={onMove} onFocus={onFocus}>
        {oneLine ? (
          <span className="flex min-w-0 items-center gap-1 whitespace-nowrap font-medium">
            <span className="shrink-0 tabular-nums">{start}</span> <span className="min-w-0 truncate">{title}</span>
          </span>
        ) : (
          <>
            <span className="min-w-0 pt-0.5 font-medium break-words">{title}</span>
            <span className="min-w-0 truncate tabular-nums">{place ? `${time} · ${place}` : time}</span>
          </>
        )}
      </BlockButton>
    </span>
  );
}
