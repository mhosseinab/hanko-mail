# Deploy deltas — calendar

Changes outside the code that the code needs, one row per step with a non-`none` Deploy delta.
HankoMail is a desktop app: there is no server and no staging, so a delta is a console setting
(Google Cloud, Microsoft Entra), the website, or CI. Appended by the `integrator` at merge.
Types: **codified** (repo config), **scripted** (a CLI line a human runs — verbatim), **manual**
(console action — runbook line; ≤ 2 per review checkpoint). The human applies scripted and manual
rows.

| Step | Type | What | How to apply | Status |
|---|---|---|---|---|
| S11 | manual | Google Cloud: enable the Google Calendar API; add `https://www.googleapis.com/auth/calendar.events` and `https://www.googleapis.com/auth/calendar.calendarlist.readonly` to the consent screen's data access; add test users while in Testing; update the verification submission (mhosseinab/hanko-mail#4) with the calendar justification and demo | Google Cloud console → APIs & Services | pending |
| S11 | manual | Microsoft Entra: app registration → API permissions → Microsoft Graph → delegated `Calendars.ReadWrite` (no admin consent for personal accounts) | Entra admin center → App registrations | pending |
| S14 | codified | CI engine job: `python3 -m venv ~/.cache/hankomail-radicale && ~/.cache/hankomail-radicale/bin/pip install radicale==3.9.3`, then `sh tests/caldav-server.sh`; `HANKOMAIL_TEST_CALDAV: 127.0.0.1:5232` in the cargo test env | codified in `.github/workflows/ci.yml` (applies on push; verify the first CI run) | pending |
| S18 | manual | Publish docs/ (website, privacy.html); point the Google verification form and the consent screen's privacy-policy link at the updated page; add both calendar scopes to the verification with a consent video | GitHub Pages / site host; Google Cloud console → OAuth consent screen and verification | pending |

Status values: `pending` → `applied(<date>)`.
