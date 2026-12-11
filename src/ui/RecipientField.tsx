import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { FOCUS } from "./Button";
import { Icon } from "./Icon";
import { Popover } from "./Popover";

// Recipients as chips (Figma 10:807): typing suggests people; `,` `;` Enter and Tab make a chip;
// Backspace in the empty field takes the last one off; an entry that is not an address is marked.

interface RecipientFieldProps {
  label: string;
  entries: string[];
  onChange: (entries: string[]) => void;
  /** People who match what is typed. */
  suggest: (typed: string) => Promise<{ name: string; address: string }[]>;
  /** The text a chip shows, and whether it is an address. */
  chip: (entry: string) => { label: string; valid: boolean };
  /** Split pasted or typed text into entries. */
  split: (text: string) => string[];
  /** Things at the right end of the row (Cc, Bcc). */
  end?: ReactNode;
  autoFocus?: boolean;
  node?: string;
  /** 48 high, as in the narrow composer (R04, 15:1989). */
  compact?: boolean;
}

export function RecipientField({ label, entries, onChange, suggest, chip, split, end, autoFocus, node, compact }: RecipientFieldProps) {
  const [typed, setTyped] = useState("");
  const [found, setFound] = useState<{ name: string; address: string }[]>([]);
  const [at, setAt] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let live = true;
    const t = typed.trim();
    if (!t) return setFound([]);
    void suggest(t).then((list) => live && (setFound(list.filter((p) => !entries.some((e) => e.toLowerCase().includes(p.address.toLowerCase())))), setAt(0)));
    return () => void (live = false);
  }, [typed]);

  const add = (more: string[]) => {
    const fresh = more.map((e) => e.trim()).filter(Boolean);
    if (fresh.length) onChange([...entries, ...fresh]);
    setTyped("");
    setFound([]);
  };
  const pick = (p: { name: string; address: string }) => add([p.name ? `${p.name} <${p.address}>` : p.address]);
  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (found.length && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      setAt((i) => (i + (e.key === "ArrowDown" ? 1 : -1) + found.length) % found.length);
    } else if ((e.key === "Enter" || e.key === "Tab") && found.length && typed.trim()) {
      e.preventDefault();
      pick(found[at]);
    } else if (e.key === "," || e.key === ";" || ((e.key === "Enter" || e.key === "Tab") && typed.trim())) {
      if (!typed.trim()) return e.key !== "Tab" && e.preventDefault();
      e.preventDefault();
      add(split(typed));
    } else if (e.key === "Backspace" && !typed && entries.length) {
      onChange(entries.slice(0, -1));
    } else if (e.key === "Escape" && found.length) {
      e.stopPropagation();
      setFound([]);
    }
  };

  return (
    <div data-node={node} className={`flex ${compact ? "min-h-12 py-1.5" : "min-h-[52px] py-2"} w-full items-center gap-2`}>
      <label className="w-12 shrink-0 text-small text-secondary" onClick={() => input.current?.focus()}>{label}</label>
      <div ref={box} className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
        {entries.map((e, i) => {
          const c = chip(e);
          return (
            <span key={`${e}-${i}`} title={e} className={`inline-flex h-7 items-center gap-1 rounded-2 pl-2 pr-1 text-ui ${c.valid ? "bg-subtle text-primary" : "bg-danger-bg text-danger"}`} aria-invalid={!c.valid || undefined}>
              {c.label}
              {!c.valid && <span className="sr-only"> (not an address)</span>}
              <button type="button" aria-label={`Remove ${c.label}`} onClick={() => onChange(entries.filter((_, j) => j !== i))} className={`inline-flex size-6 cursor-pointer items-center justify-center rounded-1 hover:bg-border ${FOCUS}`}>
                <Icon name="x" size={16} tone={c.valid ? "secondary" : "danger"} />
              </button>
            </span>
          );
        })}
        <input
          ref={input}
          aria-label={label}
          aria-autocomplete="list"
          autoFocus={autoFocus}
          value={typed}
          onChange={(e) => {
            const v = e.target.value;
            // Pasted lists become chips at once.
            if (/[,;]/.test(v)) {
              const parts = split(v);
              const last = /[,;]\s*$/.test(v) ? "" : (parts.pop() ?? "");
              add(parts);
              setTyped(last);
            } else setTyped(v);
          }}
          onKeyDown={onKey}
          onBlur={() => typed.trim() && !found.length && add(split(typed))}
          className="h-7 min-w-[120px] flex-1 bg-transparent text-ui text-primary outline-none"
        />
      </div>
      {end}
      <Popover anchor={box} open={found.length > 0} onClose={() => setFound([])} label="Suggestions" role="listbox" width={360}>
        {found.map((p, i) => (
          <button
            key={p.address}
            type="button"
            role="option"
            aria-selected={i === at}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => pick(p)}
            className={`flex h-10 w-full cursor-pointer flex-col justify-center rounded-3 px-3 text-left ${i === at ? "bg-subtle" : "hover:bg-subtle"}`}
          >
            <span className="truncate text-ui text-primary">{p.name || p.address}</span>
            {p.name && <span className="truncate text-small text-secondary">{p.address}</span>}
          </button>
        ))}
      </Popover>
    </div>
  );
}
