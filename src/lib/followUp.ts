// "Remind me if no reply" times: at 08:00, one day, three days or a week after now.

interface FollowUpChoice { key: string; label: string; hint: string; at: number; /** As the menu shows it: "Mon 08:00", or "Thu 17 Dec" a week or more on. */ shown: string }

const DAY = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const two = (n: number) => String(n).padStart(2, "0");
const startOf = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();

/** "Mon 08:00" within six days, otherwise "Thu 17 Dec". */
function reminderTime(at: number, now: Date): string {
  const d = new Date(at * 1000);
  const days = Math.round((startOf(d) - startOf(now)) / 86_400_000);
  return days >= 7 ? `${DAY[d.getDay()]} ${d.getDate()} ${MONTH[d.getMonth()]}` : `${DAY[d.getDay()]} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** The composer's chip: "Remind me Mon 08:00 if no reply". */
export const followUpChip = (at: number, now: Date) => `Remind me ${reminderTime(at, now)} if no reply`;

export function followUpChoices(now: Date): FollowUpChoice[] {
  return ([["1", "In 1 day", 1], ["3", "In 3 days", 3], ["7", "In a week", 7]] as const).map(([key, label, days]) => {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, 8, 0);
    const at = Math.floor(d.getTime() / 1000);
    return { key, label, hint: `${DAY[d.getDay()]} 08:00`, at, shown: reminderTime(at, now) };
  });
}

/** The first recipient's first name, or their address when there is no name. */
function firstRecipient(to: string): string {
  const first = to.split(",")[0]?.trim() ?? "";
  const name = first.replace(/<[^>]*>/, "").replace(/"/g, "").trim();
  return name ? name.split(/\s+/)[0] : first.replace(/[<>]/g, "");
}

/** The bar on a sent message past its reminder: "No reply yet from Lena since Tue 15 Dec." */
export function noReplyLine(to: string, sent: number): string {
  const d = new Date(sent * 1000);
  const who = firstRecipient(to);
  return `No reply yet${who ? ` from ${who}` : ""} since ${DAY[d.getDay()]} ${d.getDate()} ${MONTH[d.getMonth()]}.`;
}
