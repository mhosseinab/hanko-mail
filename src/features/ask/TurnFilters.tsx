import { useCallback, useRef, useState } from "react";
import { useApp } from "../../state";
import type { Turn } from "../../state/assistant";
import { Button } from "../../ui/Button";
import { Field } from "../../ui/Field";
import { FilterChip } from "../../ui/FilterChip";
import { Popover } from "../../ui/Popover";
import { Text } from "../../ui/Text";
import { changed, filtersOf, type Filter } from "./filters";

// What was searched for, filter by filter. Changing one searches again on this computer; nothing
// is sent until the user asks again.
export function TurnFilters({ turn }: { turn: Turn }) {
  const edit = useApp((s) => s.editPlan);
  const filters = turn.plan && turn.messageId === null ? filtersOf(turn.plan) : [];
  if (filters.length === 0) return null;
  return (
    <div role="group" aria-label="Filters of this search" className="flex flex-wrap gap-2">
      {filters.map((f) => <Chip key={f.key} filter={f} onChange={(value) => void edit(turn.id, changed(f.key, value))} />)}
    </div>
  );
}

function Chip({ filter: f, onChange }: { filter: Filter; onChange: (value: string) => void }) {
  const touch = useApp((s) => s.narrow);
  const chip = useRef<HTMLSpanElement>(null);
  const [value, setValue] = useState<string | null>(null);
  const close = useCallback(() => setValue(null), []);
  const apply = () => {
    close();
    if (value !== null && value.trim() !== f.field?.value) onChange(value ?? "");
  };
  return (
    <>
      <FilterChip ref={chip} label={f.label} touch={touch} open={value !== null} onEdit={f.field && (() => setValue(f.field!.value))} onRemove={() => onChange("")} />
      {f.field && (
        <Popover anchor={chip} open={value !== null} onClose={close} width={260} label={`Change ${f.label}`}>
          <div className="flex flex-col gap-3 p-1">
            <Field label={f.field.label} type={f.field.date ? "date" : "text"} value={value ?? ""} onChange={setValue} autoFocus onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), apply())} />
            {f.key === "words" && <Text variant="small" tone="secondary">Separate words with commas. One of them is enough to match.</Text>}
            <div className="flex justify-end"><Button size={touch ? 44 : 32} variant="primary" onClick={apply}>Apply</Button></div>
          </div>
        </Popover>
      )}
    </>
  );
}
