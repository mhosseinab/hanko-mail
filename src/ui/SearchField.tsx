import { forwardRef } from "react";
import { Icon } from "./Icon";
import { Kbd } from "./Kbd";

/** The header's one field for search and questions (Figma 7:161): subtle tint, radius 12, padding 14/8, the "/" hint. */
interface SearchFieldProps {
  value: string;
  onChange: (value: string) => void;
  onSubmit: (value: string) => void;
  /** Escape in the field: leave the search. */
  onEscape?: () => void;
  placeholder: string;
  hint?: string;
  node?: string;
  parts?: { icon?: string; text?: string; hint?: string };
  /** 44 high with no key hint: the narrow window's search row (15:1731). */
  tall?: boolean;
}

export const SearchField = forwardRef<HTMLInputElement, SearchFieldProps>(function SearchField({ value, onChange, onSubmit, onEscape, placeholder, hint = "/", node, parts = {}, tall }, ref) {
  return (
    <div data-node={node} role="search" className={`flex ${tall ? "h-11" : "h-10"} w-full items-center gap-3 rounded-4 bg-subtle px-3.5 focus-within:outline-2 focus-within:outline-focus`}>
      <Icon name="search" size={18} node={parts.icon} />
      <input
        ref={ref}
        data-node={parts.text}
        type="search"
        aria-label={placeholder}
        placeholder={placeholder}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") onSubmit(value);
          else if (e.key === "Escape" && onEscape) {
            e.preventDefault();
            onEscape();
          }
        }}
        className={`min-w-0 max-w-[510px] flex-1 bg-transparent text-ui outline-none ${value ? "text-primary" : "text-secondary"} placeholder:text-secondary`}
      />
      {!value && !tall && (
        <span className="contents" aria-hidden>
          <KbdHint text={hint} node={parts.hint} />
        </span>
      )}
    </div>
  );
});

const KbdHint = ({ text, node }: { text: string; node?: string }) => <Kbd keys={[text]} node={node} />;
