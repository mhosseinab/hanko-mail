import { useEffect, useId, useState } from "react";

/**
 * A start or an end ("Time field", frame 33): its caption ("Starts", "Ends · 1 hour"), the time large
 * and the date under it, in a box that is outlined in the brand colour while it has the focus. The
 * time is typed freely and taken on Enter or when the focus leaves; `onTime` says whether it was a
 * time, and the box is marked while it is not. No time for an all-day event.
 */
interface TimeFieldProps {
  label: string;
  caption: string;
  time?: string;
  onTime?: (typed: string) => boolean;
  /** YYYY-MM-DD. */
  date: string;
  /** The date as people read it ("Wed, 16 Dec 2026"), shown over the date field. */
  dateText: string;
  onDate: (day: string) => void;
  invalid?: boolean;
}

export function TimeField({ label, caption, time, onTime, date, dateText, onDate, invalid }: TimeFieldProps) {
  const id = useId();
  const [typed, setTyped] = useState(time ?? "");
  const [wrong, setWrong] = useState(false);
  useEffect(() => (setTyped(time ?? ""), setWrong(false)), [time]);
  const take = () => {
    if (!onTime || typed === time) return;
    setWrong(!onTime(typed));
  };
  const border = invalid || wrong ? "border-[1.5px] border-danger bg-surface" : "border-2 border-transparent bg-subtle focus-within:border-brand focus-within:bg-surface";
  return (
    <div role="group" aria-labelledby={id} className={`flex min-w-0 flex-1 flex-col gap-1 rounded-4 px-4 py-3 ${border}`}>
      <span id={id} className="text-small text-secondary">{caption}</span>
      {onTime && (
        <input
          aria-label={`${label} time`}
          aria-invalid={wrong || invalid || undefined}
          value={typed}
          onChange={(e) => setTyped(e.target.value)}
          onBlur={take}
          onKeyDown={(e) => e.key === "Enter" && !e.ctrlKey && !e.metaKey && (e.preventDefault(), take())}
          className="w-full min-w-0 bg-transparent text-title text-primary tabular-nums outline-none"
        />
      )}
      {/* The date written out; the date field lies unseen over it and opens its picker on a click. */}
      <span className="relative flex">
        <span aria-hidden="true" className="text-small text-secondary">{dateText}</span>
        <input
          type="date"
          aria-label={`${label} date`}
          value={date}
          onClick={(e) => e.currentTarget.showPicker?.()}
          onChange={(e) => /^\d{4}-\d{2}-\d{2}$/.test(e.target.value) && onDate(e.target.value)}
          className="absolute inset-0 w-full cursor-pointer opacity-0"
        />
      </span>
    </div>
  );
}
