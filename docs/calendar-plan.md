# Calendar — month, week, day and agenda views, events from Google, Microsoft and CalDAV

**Status: PROPOSED (2026-12-14).** HankoMail gains a Calendar beside Mail, behind a Mail / Calendar
switch in the sidebar. It shows the calendars of the user's accounts: Google Calendar, Outlook
(Microsoft Graph) and any CalDAV server. The user can create, edit, delete and answer events, and
invite guests. Calendar access is opt-in per account. Mail sign-in, mail sync and the scopes that
mail sign-in asks for stay exactly as they are.

> Design: Figma file `bsfg3qgFBQND8NlUaHwe8k`, page "01 · Desktop", frames
> `32 / Calendar · month` (172:12963), `33 / Calendar · new event` (174:13181),
> `33b / Overlay · new event, full length` (174:13875), `34 / Calendar · week` (178:13699),
> `35 / Calendar · day` (180:13837), and the Mail / Calendar switch on every mail frame. Components:
> page "03 · Components", frame "Calendar · components" (170:12998).
> Rules: `AGENTS.md`, `src-tauri/CLAUDE.md`, `PRIVACY.md`, `docs/oauth-setup.md`.
> Steps: `calendar-implementation-steps.md`. Driver: `calendar-orchestrator-prompt.md`.
> State: `calendar-progress.md`.

---

## 1. Why, and the honest scope

**End state:**
- A user who switches Calendar on for an account sees that account's calendars, including
  subscribed holiday calendars, in Month, Week, Day and Agenda views. They can:
  - create, edit and delete events;
  - invite guests, who get the provider's invitation;
  - answer an invitation with Yes, Maybe or No;
  - get a desktop reminder before an event.
- Events are kept in the encrypted local database and stay readable offline.
- Every new connection is listed in PRIVACY.md and on the website, and is made only after the user
  switches Calendar on for that account.

**What does NOT change:**
- **Mail sign-in is untouched.** `GMAIL_SCOPE`, `OUTLOOK_SCOPE`, `OUTLOOK_EXCHANGE_SCOPE`,
  `OUTLOOK_REFRESH_SCOPE` and `GRAPH_SCOPE` keep their values, and the tests that pin them
  (`oauth/mod.rs:80-103, 189-214, 262-296, 680, 765-806`) are not edited. Calendar access is a
  second, separate consent (§4.2).
- **Mail sync is untouched.** The calendar has its own task per account. A calendar failure never
  delays or stops mail. This is the same rule `graph.rs:1-3` applies to Outlook categories.
- **Nothing calendar-related goes to the AI model server.** Ask Hanko and summaries do not read
  events in this change.
- **No HankoMail server.** Events travel only between the provider and the user's computer.
- **Out of v1:**
  - turning `text/calendar` invitations that arrive in mail into an RSVP card (there is no .ics
    handling today, and the design has no screen for it);
  - sending invitations ourselves (iMIP) for CalDAV servers that do not schedule;
  - a narrow-window calendar design beyond Agenda;
  - editing a calendar's own properties (name, colour on the server);
  - queuing calendar edits while offline.

**Why it's lower-risk than it sounds:**
- The pieces it leans on already exist:
  - OAuth with token renewal per account, including a second token for Microsoft Graph
    (`sessions.rs:125-195`);
  - an encrypted store with append-only migrations (`store.rs:10-19`);
  - a per-account sync task with backoff (`sync_loop.rs:22-29, 165`);
  - typed command and event contracts with snapshots (`tests/contract/*.txt`);
  - a sample backend that drives every UI test;
  - a token-based design system.

  The views are pure date arithmetic over a list of instances.
- The real risk is in three places:
  - **recurrence and time zones**, which §4.4 avoids by having every provider expand repeating
    events;
  - **CalDAV**, the widest protocol and the least uniform across servers;
  - **the consent and verification work at Google and Microsoft**, a human gate outside the repo.

## 2. Current state (verified against the repo 2026-12-14)

| Piece | Location (`file:line`) | Status today |
|---|---|---|
| Google mail scope | `src-tauri/src/oauth/config.rs:4, 50-51` | `https://mail.google.com/` plus `openid email profile`, with `prompt=consent` and `access_type=offline` |
| Microsoft scopes | `oauth/config.rs:7-8, 12, 17-18` | IMAP, SMTP, Graph `Mail.ReadWrite` and `MailboxSettings.Read`. The renewal asks for mail only |
| Token exchange / refresh / Graph token | `oauth/tokens.rs:182, 212, 232` | `graph_token` makes a refresh grant for `GRAPH_SCOPE offline_access` |
| Granted-scope check | `oauth/tokens.rs:148-177` | Checks mail scopes only. Granted scopes are **not stored** |
| Graph token cache and renewal lock | `sessions.rs:125-195`, `state.rs:29, 31` | Separate caches for mail and Graph tokens. A rotated refresh token is saved to the keyring |
| Re-consent | `src/state/accounts.ts:146-155` → `commands/accounts.rs:348, 359-410` → `signin.rs:107-134, 203` | A full sign-in again. Offered only after a sync error |
| Secrets | `sessions.rs:12, 26, 39, 111-122`; keyring service `lib.rs:47` | Keyed by address. Holds the password (IMAP/POP3) or the refresh token (OAuth) |
| Account model | `model.rs:78-97, 102-105, 507, 513, 524`; `migrations/0001_initial.sql:9` | `AccountSettings` JSON holds `oauth` and `provider`. The kind CHECK allows gmail/imap/pop3 only |
| HTTP clients | `graph.rs:20-28`, `oauth/tokens.rs:56-65` | Each module builds its own `reqwest` client: no redirects, https only, 10 s connect, 30 s total |
| reqwest features | `src-tauri/Cargo.toml` | `rustls-no-provider`, `form`, `json`. No XML, no iCalendar, no time-zone database. `chrono` has only `clock`. *As built: `jiff` (time-zone database, R-35) and `quick-xml` (S14) are now direct dependencies.* |
| Migrations | `store.rs:10-19, 65-77` | 0001–0005, through `include_str!`, version in `user_version`, append-only |
| DB layer | `db/mod.rs:7-23`; rule `src-tauri/CLAUDE.md:27` | One module per concern, re-exported. Reached only through `state.rs` and `db/` |
| Sync loop | `sync_loop.rs:22-29, 53-94, 117, 134-148, 165`; `app.rs:281` | One task per account for mail. Graph categories ride inside it. A Graph failure is `eprintln!` only |
| Events | `events.rs:23-54`; `tests/contract/events.txt` | Six events. Sent only through `events.rs` |
| Commands contract | `lib.rs:241-325`; `tests/contract/commands.txt` (checked at `tests/contract.rs:308`); `scripts/gen-types.sh`; `src/backend/generated.ts` | A new command needs all of these, plus `api.ts`, `tauri.ts` and the sample backend |
| Interface API | `src/backend/api.ts:46-236` | `MailApi`, `AccountApi`, `ComposeApi`, `SettingsApi`, `AiApi`, `SystemApi`; `Backend` is their union |
| Sample backend | `src/backend/sample/index.ts:9`; clock `sample/clock.ts:2-6` | `SAMPLE_NOW` = Thu 10 Dec 2026 10:30 local. `fixClock()` freezes `Date` in screen mode (`src/app/screens.ts:153-166`) |
| Shell | `src/app/Shell.tsx:45, 91-94, 104, 138`; `Workspace.tsx:7, 23, 62-66` | No router. A `wide` main slot is already used by settings and search; the settings nav replaces the folders pane |
| Sidebar | `src/features/folders/FolderNav.tsx:82` | `<nav aria-label="Folders">` inside `Surface label="Folders"` |
| UI state | `src/state/index.ts:21-40`; `state/ui.ts:27, 36, 149` | A zustand store built from slices. No mail/calendar view field |
| Keymap | `src/app/keymap.ts:5, 22, 75`; wired at `Shell.tsx:67-77` | Scopes list/app/composer |
| Screens for tests | `src/app/screens.ts:63-149`; `screenSetups.ts`, `narrowSetups.ts` | `?screen=` names map to renders |
| UI tests | `playwright.config.ts`; `tests/ui/*.spec.ts` (28 specs) | Port 1420, `pnpm dev`, **reuses any server on 1420**. No screenshot comparisons |
| UI rules | `scripts/check-ui.mjs:12, 18-23, 39-49, 52, 100-124` | 250-line limit, layers, layout-only features, raw controls only in `src/ui`, no raw colours, Tauri only in `tauri.ts` |
| Unused exports | `scripts/unused-exports.mjs` | Fails on any export nothing imports |
| Engine limits | `src-tauri/CLAUDE.md:29-33` | Command ≤ 25 lines, file ≤ 400 lines before tests, function ≤ 60 lines, `lib.rs` ≤ 150 lines. **Written only, not enforced** |
| Settings pages | `state/types.ts:27`; `features/settings/pages.ts:5-17`; `SettingsView.tsx:15-25` | The Accounts page is `features/settings/Accounts.tsx` |
| iCalendar / XML | — | **None.** No `text/calendar` handling anywhere. `quick-xml` is in `Cargo.lock` only as a transitive dependency. *As built: iCalendar handling in calendar/caldav*, `quick-xml` direct (S14).* |
| Privacy docs | `PRIVACY.md:7-17, 29, 87`; `docs/privacy.html:71-72, 88, 108`; `docs/index.html:220-226`; `docs/oauth-setup.md:37, 70-74, 101-104, 120-122` | `oauth-setup.md:120-122` requires both privacy pages to list exactly the scopes in `config.rs` |
| Guard hook | `.claude/hooks/guard-bash.sh` | Blocks `git stash`, force pushes, remote deletes, and pushes to main, master and `ui-refactor/main` |
| Stop hook | `.claude/settings.json` | Runs `scripts/check.sh`, Playwright included, at every agent stop |

**Invariants this change must keep:**

| Invariant | How it is enforced today |
|---|---|
| Mail scope strings | Tests: `oauth/mod.rs` |
| Command, event and setting contracts | Snapshots: `tests/contract/*.txt`, checked by `tests/contract.rs` |
| Generated types | `pnpm gen:types:check` |
| UI layers and rules | `check-ui.mjs` |
| HTML sanitising | Existing tests. Event descriptions from providers are HTML or text and must go through the same sanitising as mail (`ammonia`) |
| "Connects only to what PRIVACY.md lists" | **Prompt-only.** S0 adds a host tripwire, S11 adds a scope-consistency test |
| "Privacy pages list exactly the scopes in `config.rs`" | **Prompt-only** (`oauth-setup.md:120-122`). S11 adds a test |
| Engine size limits | **Prompt-only.** S0 adds a script |

**Harness facts (from Phase 1):**
- **Bootstrap:** `pnpm install --frozen-lockfile`. The engine needs `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev` (from `.github/workflows/ci.yml`). They are **missing in this cloud container** [Verified: `pkg-config --exists webkit2gtk-4.1` fails]. S0's `scripts/calendar-init.sh` installs them where `apt-get` is allowed, and otherwise names the engine checks as not run.
- **Fast verify:**
  - Interface: `pnpm typecheck && pnpm test` plus the step's own Playwright spec.
  - Engine: `cargo test --manifest-path src-tauri/Cargo.toml --lib <module>`.
- **Full verify (merge gate, = CI):** `scripts/check.sh && pnpm build && cargo test --manifest-path src-tauri/Cargo.toml`.
- **Codegen:** `pnpm gen:types`. CI runs `--check`.
- **E2E proof:** Playwright against the sample backend (`?screen=` and the real flow), plus a screenshot read by the reviewer against the Figma frame.
- **Review agents:** none in the repo. S0 installs them.
- **Flag mechanism:** none. The integration branch `calendar/main` is the dark state (§4.9).
- **CI entry point:** the three commands of `.github/workflows/ci.yml`, listed above under full verify.
- **Shared-machine resources:**
  - The UI port 1420. S0 makes the port configurable per worktree (`HANKOMAIL_UI_PORT`).
  - The Cargo target directory. Use one shared `CARGO_TARGET_DIR`; Cargo's own lock serialises builds.
  - Radicale's port for CalDAV tests: one per worktree.
- **Worker slots:** 3. The two lanes (§6) plus one for fixers.
- **Spec map:** this file, the steps doc, `AGENTS.md`, `src-tauri/CLAUDE.md`, `PRIVACY.md`.
- **Standards doc:** `AGENTS.md` plus `src-tauri/CLAUDE.md`.
- **Deploy target truth:** a desktop app; there is no server and no staging.
  - "Promotion" here is the human's own act: a PR from `calendar/main` into `main`, then a release.
  - Google Cloud and Microsoft Entra settings (Calendar API enabled, scopes on the consent screen, the verification submission) live only in their consoles. They are `manual` deltas.

## 3. Target architecture

```
BEFORE                                    AFTER
──────                                    ─────
sidebar: FolderNav                        sidebar: [Mail | Calendar] switch
                                            Mail → FolderNav (unchanged)
                                            Calendar → CalendarNav (new event, mini month,
                                                       calendars by account, sync status)
main: list + reading | wide: settings,    main wide slot: CalendarView
      search                                (toolbar, Month | Week | Day | Agenda,
                                             details panel, event dialog)

engine per account:                       engine per account:
  mail task (IMAP/POP3 + Graph cats)        mail task (unchanged)
                                            calendar task (only if switched on):
                                              Google Calendar v3 | Graph calendars | CalDAV
                                              → refresh window → calendar tables
                                              → event `calendar-changed`
                                            reminder timer (local, from the cache)
keyring: password | mail refresh token    keyring: + the calendar grant for Google is in the same
                                            refresh token (incremental consent). Microsoft:
                                            a separate calendar token from the same refresh
                                            token, like the Graph categories token
```

The calendar is a second, independent pipeline: provider client → local cache → read commands →
UI. What it costs is three provider clients and a second consent flow. What it buys is that the
mail path cannot regress.

## 4. Key design decisions (decided before S1)

### 4.1 Sources — Google Calendar API, Microsoft Graph and CalDAV, all in v1
**Decision (2026-12-14, the user's choice):**
- **Google accounts:** Google Calendar API v3.
- **Outlook accounts:** Microsoft Graph `/me/calendars` and `/me/calendarView`.
- **IMAP and POP3 accounts:** CalDAV (RFC 4791), found through RFC 6764 discovery
  (`/.well-known/caldav` on the mail domain, then `current-user-principal` and
  `calendar-home-set`), or a server address the user types. It uses the account's stored password
  over basic auth; iCloud, Fastmail and others need an app password, which the form says.

Why: it covers every account kind the app supports.
Trade accepted: three protocols to test. CalDAV servers differ.
Consequences:
- The steps are split by provider.
- A local Radicale server runs in the engine tests (CI delta).
- Live checks against real Google, Outlook and CalDAV accounts are a deferred human gate (S19).

Dissent: "Google and Microsoft only" was smaller by about four steps.

### 4.2 Consent — a separate, opt-in calendar consent per account; mail scopes unchanged
**Decision:** calendar access is switched on per account, in Settings → Accounts and from the
calendar's empty state. That opens its own consent:
- **Google:** a second authorize request with `include_granted_scopes=true`, for
  `https://www.googleapis.com/auth/calendar.events` (read and write events on all the user's
  calendars) and `https://www.googleapis.com/auth/calendar.calendarlist.readonly` (the list of
  calendars, subscribed holiday calendars included). The returned refresh token replaces the
  stored one and covers mail and calendar.
- **Microsoft:** a second authorize request for `Calendars.ReadWrite offline_access`. The calendar
  access token is then a refresh grant for that scope, built like `graph_token`
  (`oauth/tokens.rs:232`) with its own cache, like `state.graph_tokens`.
- **CalDAV:** no consent. Switching it on is the agreement. Discovery runs only then.
- The granted state is stored as `calendar: bool` in `AccountSettings`. Absent means off, which
  keeps existing rows identical.

Why:
- The mail sign-in and its pinned tests stay as they are.
- Calendar scopes are a new connection, which `AGENTS.md:59-60` says needs the user's agreement.
- An existing user is never pushed through re-consent to keep reading mail.

Trade accepted: two consent screens for a user who wants both.
Consequences:
- New constants `GOOGLE_CALENDAR_SCOPE` and `MICROSOFT_CALENDAR_SCOPE`.
- New tests pin them, and a test checks they appear in `PRIVACY.md` and `docs/privacy.html`.
- Google Cloud must enable the Calendar API and add both scopes to the consent screen. The
  verification prepared in PR mhosseinab/hanko-mail#4 must be updated (manual deltas, S11).
- The scope names are [Inferred] from Google's and Microsoft's documentation as of training. S11
  checks them against the current documentation before pinning them.

Dissent: adding calendar scopes to the mail sign-in is one screen, but it forces every existing
user to re-consent and edits pinned tests.

### 4.3 Local store — instances in a rolling window, not rules
**Decision:** migration `0006_calendar.sql` adds:
- `calendars`: account, remote id, name, colour token, read-only, shown, `sync_state`.
- `events`: calendar, remote id, instance key, series id, title, location, description, start,
  end, all-day, time zone id, status, busy/free, visibility, organizer, my response, video link,
  etag, updated.
- `attendees`: event, address, name, response, organizer flag.

Each row of `events` is an **instance**, inside a window from 60 days back to 400 days ahead. The
window is refreshed by the sync task.
Why: the views need instances, and every provider can expand repeating events itself (§4.4). No
RRULE engine is needed in the app.
Trade accepted: an event 401 days out appears only when the window moves. "Edit all events in the
series" goes through the provider's series id.
Consequences: deleting an account cascades to its calendars, through foreign keys `ON DELETE
CASCADE`.

### 4.4 Recurrence and time zones — the provider expands; the engine stores UTC and the zone name
**Decision:**
- **Expansion:** Google with `singleEvents=true` over the window; Graph with `calendarView`;
  CalDAV with `calendar-query` and `<C:expand>`, which returns instances in UTC (RFC 4791 §9.6.5).
- **Storage:**
  - Timed events: the UTC instant, in Unix seconds, plus the event's IANA zone name when the
    provider gives one.
  - All-day events: dates, as `YYYY-MM-DD`.
- **Display:** in the system zone through `Intl` in the interface. The zone is shown only when the
  event's zone differs from the system zone (the `ui-ux-date` rule).
- **Writes:**
  - Google: its IANA zone.
  - Graph: the IANA zone in `start.timeZone`, with `Prefer: outlook.timezone="UTC"` on reads.
  - CalDAV: UTC (`Z`) times. *As built (R-35): single events in UTC; repeating events in their own zone with a VTIMEZONE; Outlook keeps its IANA zone through `jiff`.*
- **Repeat rules on create:** the presets in the dialog (daily, weekdays, weekly, monthly, yearly)
  map to a provider recurrence (RRULE for Google and CalDAV, `patternedRecurrence` for Graph).

Why: there is then no time-zone database or recurrence engine in the app (`src-tauri/CLAUDE.md`:
"no new dependency without a reason"), and the interface already has the system zone.
Trade accepted:
- A CalDAV event created here loses its original zone name; it keeps the same instant. *As built (R-35): only single events; a repeating one keeps its zone, so the series stays on wall time across daylight saving.*
- A server that does not support `expand` is reported as unsupported for repeating events. Its
  single events still work.
Consequences: S14 detects `expand` support. Graph's IANA support is [Inferred]; S13 checks it and
records a fallback to UTC in a `Decision:` line if needed.

### 4.5 Parsing — one dependency, `quick-xml`; a small iCalendar subset of our own
**Decision:**
- Add `quick-xml` (already in `Cargo.lock` transitively) for WebDAV XML.
- Write `ical.rs`, a parser and writer for the VEVENT subset CalDAV needs: UID, SUMMARY, DTSTART,
  DTEND/DURATION, VALUE=DATE, RECURRENCE-ID, LOCATION, DESCRIPTION, STATUS, TRANSP, CLASS,
  ORGANIZER, ATTENDEE with PARTSTAT, RRULE (write only), and line folding.
- Google and Graph use JSON through the existing `serde_json`.

Why: expanded instances arrive in UTC, so no VTIMEZONE resolution is needed. A full iCalendar
crate would be a large dependency for a subset.
Trade accepted: our own parser must be fuzzed against fixtures. S2 ships the fixtures.

### 4.6 Invitations and RSVP — the provider sends them
**Decision:**
- Guests are written to the event. The provider sends the invitations: Google with
  `sendUpdates=all`; Graph does it on its own; CalDAV only when the server advertises scheduling
  (RFC 6638 `calendar-auto-schedule`).
- On a CalDAV calendar without scheduling, the Guests section is disabled and its note explains
  why.
- RSVP changes the user's own attendee status through the provider.
- The sender note in the dialog names the account the invitation goes from.

Why: the app never sends calendar mail itself (no iMIP), so no new mail path.
Trade accepted: guests are not available on non-scheduling CalDAV servers.

### 4.7 Sync — a calendar task per account, full window refresh, no offline queue
**Decision:**
- `calendar_loop.rs` starts one task for each account with `calendar: true`. It refreshes the
  window every 10 minutes, on start, on network change and after every write. Backoff is the mail
  loop's: 30 s, 2 m, 10 m, 60 m.
- A calendar whose change marker is unchanged is skipped. The markers are Google's `etag` on the
  events list, Graph's calendar `changeKey`, and CalDAV's `getctag` or `sync-token`.
- Writes go to the provider at once, and the cache is updated from the reply. Offline, a write
  fails with a message and nothing is queued.
- Errors are shown in the sidebar's sync status, and a lost grant shows a "Reconnect calendar"
  action. A calendar error is never only `eprintln!`, unlike today's Graph path.

Why: incremental tokens (Google `syncToken`, Graph delta) are an optimisation, and a window
refetch is simple and correct.
Trade accepted: more traffic for large calendars. Incremental sync can come later.

### 4.8 Interface — a `view` field in the UI slice; the calendar in the wide slot
**Decision:**
- `state/ui.ts` gets `view: "mail" | "calendar"`. `Shell` reads it the way it reads
  `settingsOpen`:
  - the calendar takes the `wide` main slot;
  - `CalendarNav` replaces `FolderNav`;
  - the switch sits at the top of both navs.
- Calendar state is a new slice, `state/calendar.ts`: range, view mode, selected event, shown
  calendars and the dialog draft.
- Date arithmetic and layout are pure functions in `src/lib/calendar/`:
  - weeks follow the locale's first day, with Monday as the fallback;
  - overlap columns;
  - block geometry;
  - "+N more" in month cells.
- Colours come from six new calendar colour tokens in `src/design/tokens.css`, in light and dark.
  The Work and Personal hues must be clearly apart, since the Figma pair is too close.
- The narrow window shows Agenda only.

Why: the shell has no router, and settings and search already use the wide slot.

### 4.9 Shipping dark — the integration branch is the flag
**Decision:**
- No runtime flag. All work lands on `calendar/main`. `main` and releases do not see it until the
  human merges the final PR (AGENTS.md: "Commit, push and release only when asked").
- The run's "promotion" is a **review checkpoint**: a tag `review/calendar-N` and a one-page brief.
  It is not a merge to `main`.
- The window cap is measured against these checkpoints.

Why: the repo has no flag mechanism, and building one for this would be invented infrastructure.
Trade accepted: the calendar reaches users in one release, after S19.

### 4.10 Holidays — whatever the provider account subscribes to
**Decision (the user's choice):** holiday calendars are ordinary read-only calendars from Google's
calendar list or Outlook's calendar groups. No bundled data and no extra connection.

### 4.11 Desktop reminders — local timer from the cache
**Decision:** each event's reminder minutes are stored. A local timer posts a notification
through the existing `tauri-plugin-notification`, at most once per instance, and only while the
app runs. The provider's own reminders (phone, web) are untouched.

## 5. Protocol / interface changes

- **Schema:** `0006_calendar.sql` adds the three new tables only. No existing table changes.
  Absent rows mean "no calendar", identical to today.
- **`AccountSettings`:** a new optional field `calendar` (absent means `false`), plus, for CalDAV,
  `caldav_url` (absent means discover). Existing JSON stays valid.
- **Commands (new, in `commands/calendar.rs`):**
  - `list_calendars`
  - `list_events(from, to)`
  - `set_calendar_shown`
  - `create_event`
  - `update_event(scope: this|series)`
  - `delete_event(scope)`
  - `respond_to_event`
  - `connect_calendar(account_id)`
  - `disconnect_calendar(account_id)`
  - `calendar_status`
  - `refresh_calendars`

  Each is added to `tests/contract/commands.txt` and to `CalendarApi` in `src/backend/api.ts`.
  No existing command changes.
- **Events:** `calendar-changed` and `calendar-status`, added to `tests/contract/events.txt`.
- **Settings:** none in v1. The view mode is UI state only.
- **Network:** new hosts:
  - `www.googleapis.com`, `/calendar/v3` only;
  - `graph.microsoft.com`, already contacted, with new paths `/me/calendars` and
    `/me/calendarView`;
  - the user's CalDAV server.

  All are listed in PRIVACY.md (S18).

## 6. Phased plan (P0 … P5)

Two lanes run in parallel after P0: **Engine** (E) and **Interface** (U). They join at S15/S16.

### P0 — Harness (unattended)
- Bootstrap script, per-worktree UI port, shared Cargo target.
- The engine-limits script and the calendar host tripwire.
- Agents, loop tooling and the integration branch.

**Acceptance:** a fresh worktree runs `scripts/calendar-init.sh` and the fast verify in one
command; two worktrees run Playwright at once without crossing.

### P1 — Foundations (unattended; dark)
- S1: schema and DB layer.
- S2: the iCalendar subset.
- S3: date and layout library.
- S4: read-only commands, `CalendarApi` and sample calendar data.

**Acceptance:** contract snapshots, generated types and the new unit tests are green; the sample
backend serves the Figma week.

### P2 — Interface on sample data (unattended; dark)
- S5: switch and shell.
- S6: month view.
- S7: week and day views.
- S8: agenda and narrow window.
- S9: details panel and RSVP.
- S10: event dialog.

All of it works against the sample backend.

**Acceptance:** each Figma frame has a Playwright spec through the real flow, and a reviewer
screenshot compared with the frame in light and dark.

### P3 — Providers (stub phase; expanded after P1, unattended except where marked)
- S11: consent and scopes.
- S12: Google client.
- S13: Graph client.
- S14: CalDAV client.
- S15: calendar task and write commands.
- S16: the Tauri backend for calendar writes and the connect flow in Settings.
- S17: reminders.

Each provider is tested against a local fake server (recorded JSON) and Radicale.

**Acceptance:** engine tests are green with `HANKOMAIL_TEST_CALDAV` set in CI.

### P4 — Docs and privacy (gated: wording sign-off)
- S18: PRIVACY.md, `docs/privacy.html`, `docs/index.html` (with a calendar section), `docs/oauth-setup.md`,
  `THIRD-PARTY-NOTICES.md`.

**Acceptance:** the S11 scope-consistency test is green, and the human has signed off the
wording.

### P5 — Live validation (HUMAN sign-off)
- S19: real Google, Outlook and CalDAV accounts (Fastmail or iCloud, and a self-hosted Radicale).
  Covers create, edit, invite, RSVP, delete, holidays, offline reading and reminders.
- The Google verification update is submitted.

**Acceptance:** a written go/no-go. Then the human opens the PR into `main`.

No destructive phase: nothing is removed.

## 7. Decommission / cleanup checklist

Nothing existing is removed. At the end of the run:

```
.claude/settings.json ... keep the guard hook; remove nothing else
scripts/check-hosts.sh ....... keep (it guards the hosts permanently)
docs/calendar-progress.md, docs/progress/calendar/ ... move to docs/progress/archive/ in the final PR
```

## 8. Rule and doc updates

- **`AGENTS.md`:** add to "Security and privacy": "Calendar data never goes to the AI model
  server." Add to Commands: `HANKOMAIL_TEST_CALDAV` for the CalDAV tests.
- **`src-tauri/CLAUDE.md`:** "Where things are": calendar clients are in `calendar/` (one file per
  provider); the calendar task is in `calendar_loop.rs`, and `tauri` is allowed there.
- **`docs/development.md`:** Radicale for the CalDAV tests; `HANKOMAIL_UI_PORT`.
- **`PRIVACY.md` and the site:** S18.

## 9. Privacy, security and compatibility impact

- **New egress:** the calendar endpoints of Google and Microsoft, and the user's CalDAV server,
  for accounts where the user switched Calendar on.
- **Unchanged:** mail egress; the AI path (calendar data is never sent); the update check.
- **Stored:** calendars, events and attendees in the SQLCipher database. Removing an account
  deletes them, through the cascade.
- **Tokens:**
  - Google's single refresh token now also carries calendar access (incremental consent);
    revoking it on account removal already cancels both.
  - The Microsoft calendar access token is kept in memory only.
- **Sanitising:**
  - Event descriptions that contain HTML go through the mail sanitiser.
  - Links in descriptions and the video link go through the existing link checks.
  - Remote images in descriptions are blocked, as in mail.
- **CalDAV:**
  - HTTPS only.
  - The certificate check is the mail one (`certificate.rs`), including a user-trusted
    certificate for the same host.
  - **The password is sent only after the server's certificate is accepted** (AGENTS.md).
  - A redirect to a different host is refused.
- **Compatibility:** schema 0006 is additive; old builds never see it. Downgrading is not
  supported, which is the existing policy for migrations.

## 10. Risks and rollback

| Risk | Mitigation / rollback |
|---|---|
| A change to the mail OAuth path breaks sign-in | The mail scope tests are read-only for workers; consent is a separate function (S11); `security-reviewer` on S11 |
| CalDAV servers differ (expand, scheduling, ctag) | Detect the capability and say what is not supported; Radicale in CI; at least two real servers in S19 |
| Google refuses the new scopes or verification takes long | Calendar is opt-in per account; Google calendar ships only after verification, and Outlook and CalDAV do not depend on it. If needed, the release hides the Google option behind "awaiting verification" (S19 decision) |
| Time zones are shown wrong | Engine stores UTC; interface tests run in two zones (`TZ=Europe/Berlin` and `TZ=America/Los_Angeles` Playwright projects, added in S3) |
| Parallel worktrees test each other's dev server | `HANKOMAIL_UI_PORT` per worktree, set by S0 |
| Description HTML injects script or tracks | Same sanitiser and image blocking as mail; a test per provider with a hostile description |
| Rollback | Nothing reaches `main` before the final PR; within the run, `git revert` of a step's squash commit |

## 11. Acceptance criteria (whole change)

- Each Figma frame (32, 33, 33b, 34, 35, and the switch on the mail frames) is matched by a screen
  in the sample backend. Evidence: a Playwright spec per frame, and the reviewer's screenshot
  comparison recorded in the step records.
- Mail is unaffected. Evidence: the existing test suites unchanged and green (`git diff` on
  existing test files empty), and the mail scope tests untouched.
- Each provider passes create, edit, delete, RSVP and list over its window. Evidence: engine tests
  against fakes and Radicale in CI; S19 live checklist.
- The privacy pages list exactly the calendar scopes and hosts. Evidence: the S11 consistency test
  and the S0 host tripwire.
- Offline: cached events show with no network. Evidence: an engine test (no network, cache read)
  and S19.
- Full verify is green on `calendar/main`. Evidence: the CI run of the final PR.

## 12. Implementation map

| Area | Files |
|---|---|
| Engine: store | `src-tauri/migrations/0006_calendar.sql`, `store.rs`, `db/calendar.rs`, `db/mod.rs`, `model.rs` (types) |
| Engine: protocol | `src-tauri/src/ical.rs`, `src-tauri/src/calendar/{mod,google,graph,caldav,dav_xml}.rs` |
| Engine: consent | `oauth/config.rs` (new constants only), `oauth/flow.rs`, `oauth/tokens.rs` (a new function), `sessions.rs` |
| Engine: runtime | `calendar_loop.rs`, `reminders.rs`, `events.rs`, `commands/calendar.rs`, `lib.rs`, `state.rs`, `app.rs` |
| Interface | `src/lib/calendar/*`, `src/state/calendar.ts`, `src/state/ui.ts`, `src/backend/{api,tauri}.ts`, `src/backend/sample/calendar.ts`, `src/features/calendar/*`, `src/patterns/*` (new calendar patterns), `src/ui/*` (event block, date cell, time field), `src/design/tokens.css`, `src/app/{Shell,Workspace,screens,screenSetups}.tsx/ts`, `src/features/settings/Accounts.tsx` |
| Tests | `src-tauri/tests/caldav_sync.rs`, `tests/ui/calendar-*.spec.ts`, `tests/caldav-server.sh` |
| Docs | `PRIVACY.md`, `docs/{privacy,index}.html`, `docs/oauth-setup.md`, `docs/development.md`, `AGENTS.md`, `src-tauri/CLAUDE.md`, `THIRD-PARTY-NOTICES.md` |

Sources, verified in the repo on 2026-12-14: every path in §2, read directly or through a
read-only grounding pass, with spot checks of `oauth/config.rs:1-20`, `store.rs:10-19`,
`Shell.tsx:90-96`, `sample/clock.ts:2-6`, `sync_loop.rs:143` and `.claude/hooks/guard-bash.sh`.
