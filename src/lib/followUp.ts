// "Remind me if no reply" times: at 08:00, one day, three days or a week after now.

interface FollowUpChoice { key: string; label: string; hint: string; at: number }

const DAY = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

export function followUpChoices(now: Date): FollowUpChoice[] {
  return ([["1", "In 1 day", 1], ["3", "In 3 days", 3], ["7", "In a week", 7]] as const).map(([key, label, days]) => {
    const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, 8, 0);
    return { key, label, hint: `${DAY[d.getDay()]} 08:00`, at: Math.floor(d.getTime() / 1000) };
  });
}
