# Calendar — live accounts checklist

Run it on a build of the calendar branch, after the setup steps below. Record each result (pass /
fail + note) here; a written go/no-go closes it.

## Setup steps outside the code (pending)
- **Google Cloud** (APIs & Services): enable the Google Calendar API; add
  `https://www.googleapis.com/auth/calendar.events` and
  `https://www.googleapis.com/auth/calendar.calendarlist.readonly` to the consent screen's data
  access; add test users while in Testing.
- **Microsoft Entra** (App registrations → API permissions → Microsoft Graph): delegated
  `Calendars.ReadWrite` (no admin consent for personal accounts).
- **Website**: publish `docs/` (site and `privacy.html`); point the Google verification form and the
  consent screen's privacy-policy link at it; add both calendar scopes to the verification, with a
  consent video.
- **CI**: the engine job installs Radicale 3.9.3 and sets `HANKOMAIL_TEST_CALDAV`
  (`.github/workflows/ci.yml`); check the first CI run after the push.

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

## Not verifiable without live accounts
- Google: keys omitted from a PATCH are kept; `useDefault:true` on create; bare rules expand from the start; `<br>` in a description renders as a line break; the 304 path ([Inferred]).
- Graph: IANA zones outside its list are accepted; `recurrence:null` on a master; omitted PATCH keys kept; whether sending attendees mails guests; DST-gap local times; live `@odata.nextLink` shapes; calendar groups, all-day UTC and delete notifications ([Inferred]).
- CalDAV: a scheduling server sending invitations and replies; a server other than Radicale; real Outlook/Exchange-origin objects; `expand` on Radicale and the second server ([Inferred]).
- CalDAV, likely to fail: iCloud keeps calendars on another host (`pNN-caldav.icloud.com`), which the same-origin rule refuses, so try iCloud early; a server that returns weak ETags (`W/"…"`) will refuse every edit as "changed on the server".
- Writes: live writes on all three providers; token renewal while offline; a real DNS failure and connect timeout give "You're offline. Nothing was changed."
- Reminders: a real desktop notice; real suspend and resume on Linux, macOS and Windows.
- Consent and site: Google's sensitivity rating of `calendar.events` and `calendar.calendarlist.readonly`; the live consent screens' wording; the published website renders.

## Assumptions to confirm (one `Decision:` line each)
- Google 304.
- Graph calendar groups, all-day UTC and IANA zones, delete notifications.
- Radicale and the second server's `expand`.

## Go / no-go
Written by the human. After a go, open the PR from `calendar/main` to `main`.
