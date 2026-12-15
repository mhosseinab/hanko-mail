import { chipLabel, splitRecipients, validAddress } from "../../lib/recipients";
import { useApp } from "../../state";
import { RecipientField } from "../../ui/RecipientField";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import type { CalendarInfo } from "../../types";

/**
 * The guests (frame 37): chips typed as the composer's recipients are, with the address book's
 * suggestions (the composer's own field and contact search); where the invitations come from; and
 * "Guests can invite others". A calendar whose events cannot have guests says so instead.
 */
export function GuestsField({ calendar, guests, canInvite, onGuests, onCanInvite }: {
  calendar: CalendarInfo | undefined;
  guests: string[];
  canInvite: boolean;
  onGuests: (guests: string[]) => void;
  onCanInvite: (on: boolean) => void;
}) {
  const account = useApp((s) => s.accounts.find((a) => a.id === calendar?.accountId));
  const suggest = useApp((s) => s.suggestContacts);
  if (calendar && !calendar.canInvite) {
    return <section aria-label="Guests" className="flex h-10 items-center"><Text tone="secondary">Events in this calendar cannot have guests.</Text></section>;
  }
  return (
    <section aria-label="Guests" className="flex flex-col gap-1">
      <Text variant="strong" as="h3">{guests.length > 0 ? `Guests · ${guests.length}` : "Guests"}</Text>
      <RecipientField label="Add" entries={guests} onChange={onGuests} suggest={suggest} split={splitRecipients}
        chip={(e) => ({ label: chipLabel(e), valid: validAddress(e) })} />
      <div className="flex flex-wrap items-center gap-3">
        <span className="min-w-0 flex-1">{account && <Text variant="small" tone="secondary">{`Invitations are sent from ${account.address}, your ${account.name} account.`}</Text>}</span>
        <Switch label="Guests can invite others" checked={canInvite} onChange={onCanInvite} />
        <Text variant="small">Guests can invite others</Text>
      </div>
    </section>
  );
}
