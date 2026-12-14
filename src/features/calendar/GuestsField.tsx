import { chipLabel, splitRecipients, validAddress } from "../../lib/recipients";
import { useApp } from "../../state";
import { DetailCard, DetailRow } from "../../patterns/DetailRow";
import { RecipientField } from "../../ui/RecipientField";
import { Switch } from "../../ui/Switch";
import { Text } from "../../ui/Text";
import type { CalendarInfo } from "../../types";

/**
 * The guests (frame 33): chips typed as the composer's recipients are, with the address book's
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
    return (
      <DetailCard label="Guests">
        <DetailRow icon="users" title="Guests" detail="Events in this calendar cannot have guests." muted />
      </DetailCard>
    );
  }
  return (
    <DetailCard label="Guests">
      <div className="flex flex-col gap-1 py-3">
        <Text variant="strong" as="h3">{guests.length > 0 ? `Guests · ${guests.length}` : "Guests"}</Text>
        <RecipientField label="Add" entries={guests} onChange={onGuests} suggest={suggest} split={splitRecipients}
          chip={(e) => ({ label: chipLabel(e), valid: validAddress(e) })} />
        {account && <Text variant="small" tone="secondary">{`Invitations are sent from ${account.address}, your ${account.name} account.`}</Text>}
      </div>
      <DetailRow icon="users" title="Guests can invite others" detail="And see the guest list, but not edit"
        end={<Switch label="Guests can invite others" checked={canInvite} onChange={onCanInvite} />} />
    </DetailCard>
  );
}
