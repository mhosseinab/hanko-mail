// The Today page's date, as a postmark: the logo is a postmark ring. Decorative; the page's
// heading says the date in words.
export function PostmarkStamp({ weekday, day, month }: { weekday: string; day: number; month: string }) {
  return (
    <span aria-hidden="true" className="relative flex size-[84px] shrink-0 -rotate-[8deg] flex-col items-center justify-center rounded-pill border-[2.5px] border-brand-text text-brand-text opacity-90">
      <span className="absolute inset-[7px] rounded-pill border border-dashed border-brand-text" />
      <span className="text-caption uppercase">{weekday}</span>
      <span className="text-title leading-none">{day}</span>
      <span className="text-caption uppercase">{month}</span>
    </span>
  );
}
