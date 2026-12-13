import { FOCUS } from "./Button";
import { Icon } from "./Icon";
import { Tag } from "./Tag";

// Amounts drawn from mail ("Ask/Table row"): each with the message it comes from, and their totals.
interface AmountRow {
  /** The number of its message; null when none was named. */
  source: number | null;
  sourceTitle?: string;
  what: string;
  due: string;
  amount: string;
  /** Why the total leaves it out. */
  warning?: string;
}

interface AmountTableProps {
  label: string;
  rows: AmountRow[];
  totals: { label: string; amount: string }[];
  /** 44 px around a row's number, for a finger. */
  touch?: boolean;
  onOpen: (source: number) => void;
}

export function AmountTable({ label, rows, totals, touch, onOpen }: AmountTableProps) {
  return (
    <table aria-label={label} className="w-full border-collapse text-left text-ui text-primary">
      <thead>
        <tr className="border-b border-border text-small text-secondary">
          <th scope="col" className="pb-2 font-normal">What</th>
          <th scope="col" className="px-3 pb-2 font-normal">Due</th>
          <th scope="col" className="pb-2 text-right font-normal">Amount</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r, i) => (
          <tr key={i} className="border-b border-border align-top">
            <td className="py-2">
              <span className="flex items-start gap-2">
                {r.source !== null && (
                  <button type="button" aria-label={`Source ${r.source}`} title={r.sourceTitle} onClick={() => onOpen(r.source!)} className={`relative flex min-w-6 shrink-0 cursor-pointer rounded-2 hover:opacity-80 ${touch ? "before:absolute before:-inset-x-2.5 before:-inset-y-2" : ""} ${FOCUS}`}>
                    <Tag tone="brand">{r.source}</Tag>
                  </button>
                )}
                <span className="flex min-w-0 flex-col gap-0.5 pt-0.5">
                  <span className="break-words">{r.what}</span>
                  {r.warning && (
                    <span className="flex items-start gap-1.5 text-small text-warning">
                      <span className="mt-0.5 flex"><Icon name="alert-triangle" size={14} tone="warning" /></span>{r.warning}
                    </span>
                  )}
                </span>
              </span>
            </td>
            <td className="whitespace-nowrap px-3 py-2.5 text-secondary">{r.due}</td>
            <td className={`whitespace-nowrap py-2.5 text-right tabular-nums ${r.warning ? "text-muted" : "text-strong"}`}>{r.amount}</td>
          </tr>
        ))}
      </tbody>
      {totals.length > 0 && (
        <tfoot>
          {totals.map((t, i) => (
            <tr key={i} className="text-strong">
              <th scope="row" colSpan={2} className="pt-2 font-[inherit]">{t.label}</th>
              <td className="whitespace-nowrap pt-2 text-right tabular-nums">{t.amount}</td>
            </tr>
          ))}
        </tfoot>
      )}
    </table>
  );
}
