# S19 — Live accounts checklist (the human runs this)

Run it after the manual deltas in `DEPLOY_DELTAS.md` (Google Cloud S11, Entra S11, website S18), on a
build of `calendar/main`. Record each result (pass / fail + note) here, then copy the outcome and the
`Decision:` lines into `docs/calendar-plan.md`, as S19's Verify asks. A written go/no-go closes it.

Accounts: **G** Google (test user until verification) · **M** Outlook personal · **W** Outlook work/school
(if available) · **F** Fastmail or iCloud (app password) · **R** self-hosted Radicale.

| # | Check | G | M | W | F | R |
|---|---|---|---|---|---|---|
| 1 | Connect; the consent screen names only the calendar permissions; mail keeps syncing during and after | | | | | |
| 2 | Signing in to the wrong account in the browser is refused; mail is unaffected | | | | – | – |
| 3 | Calendars and holidays shown; holiday calendars read-only | | | | | |
| 4 | Create, edit, delete — "this event" and "series" | | | | | |
| 5 | Invite a second address; the invitation arrives | | | | | – |
| 6 | RSVP from the second address; it is reflected here | | | | | – |
| 7 | RSVP here; the organizer gets it | | | | | – |
| 8 | A CalDAV server without scheduling disables guests with its note | – | – | – | | |
| 9 | Offline reading after quitting and restarting without a network | | | | | |
| 10 | Reminder notification with "Show the event title" on and off | | | | | |
| 11 | "Reconnect calendar" after withdrawing access at the provider | | | | – | – |
| 12 | A Google mail re-sign-in drops the calendar grant; Reconnect restores it | | – | – | – | – |
| 13 | Disconnect removes the calendars here and changes nothing on the server | | | | | |
| 14 | Removing the account deletes its calendar data and cancels the Google token | | | | | |
| 15 | The mail of each account is unaffected | | | | | |
| 16 | Mail keeps syncing during a calendar 401 or Reconnect state | | | | | |

## Gathered from the step records (not verifiable without live accounts)
- Google: keys omitted from a PATCH are kept; `useDefault:true` on create; bare rules expand from the start; `<br>` in a description renders as a line break; the 304 path ([Inferred]).
- Graph: IANA zones outside its list are accepted; `recurrence:null` on a master; omitted PATCH keys kept; whether sending attendees mails guests; DST-gap local times; live `@odata.nextLink` shapes; calendar groups, all-day UTC and delete notifications ([Inferred]).
- CalDAV: a scheduling server sending invitations and replies; a server other than Radicale; real Outlook/Exchange-origin objects; `expand` on Radicale and the second server ([Inferred]).
- Writes: live writes on all three providers; token renewal while offline; a real DNS failure and connect timeout give "You're offline. Nothing was changed."
- Reminders: a real desktop notice; real suspend and resume on Linux, macOS and Windows.
- Consent and site: Google's sensitivity rating of `calendar.events` and `calendar.calendarlist.readonly`; the live consent screens' wording; the published website renders.

## [Inferred] items to resolve (one `Decision:` line each)
- Google 304.
- Graph calendar groups, all-day UTC and IANA zones, delete notifications.
- Radicale and the second server's `expand`.

## Go / no-go
Written by the human. After a go, open the PR from `calendar/main` to `main`.
