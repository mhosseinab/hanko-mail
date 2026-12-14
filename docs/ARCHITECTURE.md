# Architecture map — HankoMail

The map, not the manual. Maintained by the calendar run's loop; every edit ships in the same
commit as the code it describes; `doc-truth-checker` samples claims against code at every review
checkpoint. If this file and the code disagree, the code is right and this file is a bug. Sources:
`docs/calendar-plan.md` §2 (current state) and §3 (target); rows marked *planned* do not exist yet.

## Modules and boundaries
| Module | Owns | Must not import | Entry points |
|---|---|---|---|
| `src/design` | tokens (`tokens.css`) | any other layer | `src/design/tokens.css` |
| `src/ui` | controls; the only raw `<button>`, `<input>`, `<a>` … | everything but `design` | `src/ui/Icon.tsx` |
| `src/patterns` | compositions of controls | `features`, `state`, `backend`, `lib` | — |
| `src/features` | screens: folders, list, reading, composer, search, settings, calendar | `backend`, `app` | `src/features/folders/FolderNav.tsx` |
| `src/state` | zustand slices (calendar in `state/calendar.ts`); the only consumer of `backend` | `design`, `ui`, `patterns`, `features` | `src/state/index.ts` |
| `src/backend` | the `Backend` API; Tauri calls only in `tauri.ts`; sample mail | everything but `lib` | `src/backend/api.ts`, `tauri.ts`, `sample/index.ts` |
| `src/app` | shell, panes, keymap, `?screen=` test renders | — | `src/app/Shell.tsx`, `src/app/screens.ts` |
| `src-tauri/src/commands` | commands the interface calls, one file per domain (body ≤ 25 lines) | the database except through `state.rs` | `lib.rs` handler list |
| `src-tauri/src/db` | all SQL, one file per concern, re-exported by `db/mod.rs` | `tauri` | `db/mod.rs` |
| `src-tauri/src/oauth` | Google and Microsoft sign-in, tokens, scopes; the separate calendar consent (`oauth/calendar.rs`) | — | `oauth/config.rs`, `oauth/tokens.rs` |
| `src-tauri/src/sync_loop.rs`, `sync.rs`, `imap.rs`, `pop3_sync.rs` | one mail task per account | — | `sync_loop.rs:spawn_account` |
| `src-tauri/src/graph.rs` | Outlook categories over Microsoft Graph | — | `graph.rs` |
| `src-tauri/src/parse.rs` | MIME parsing and HTML sanitising (`ammonia`) | — | `parse.rs:sanitize_html` |
| `src-tauri/src/calendar/` | the calendar switch per account and its runtime token cache (`mod.rs` `Runtime`, `connect.rs`), shared types (`model.rs`); provider clients: Google (`google.rs`), Graph (`graph_calendar.rs`), CalDAV (`caldav.rs`, `caldav/objects.rs`, `dav_xml.rs`) over shared helpers (`remote.rs`); one refresh (`sync.rs`, no `tauri`) and the task per account (`task.rs`) | `tauri` (except `task.rs`) | `calendar/sync.rs`, `calendar/connect.rs` |
| `src-tauri/src/ical.rs` | iCalendar VEVENT parse and write (for CalDAV) | — | `ical::parse` |
| `src-tauri/src/db/calendar.rs`, `calendar_accounts.rs` | calendars, events, attendees; which accounts have Calendar on | `tauri` | `db/mod.rs` |
| `src/lib/calendar/` | date, layout and label rules for the calendar views (pure) | every other layer | `dates.ts`, `layout.ts`, `format.ts` |

## Data flow (the flows that matter)
1. Mail sync: `sync_loop.rs:spawn_account` → push queued local changes → pull folders, headers and
   flags → fetch bodies → IDLE. Rows go through `db/`; the interface hears it through `events.rs`.
   Failure: the account's status shows the error; the next round retries.
2. A user action: interface → `src/backend/tauri.ts` → `commands/<domain>.rs` → `db/` and a queued
   server change → event. The same call in `pnpm dev` goes to `src/backend/sample/`.
3. Showing mail: `parse.rs:sanitize_html` → sandboxed frame with scripts off and remote images
   blocked until "Show images".
4. Calendar read path (built): calendar task per account (`calendar/task.rs`, only if switched on; every 10 minutes, on wake and on a network change) → `calendar/sync.rs` refresh → provider client (Google, Graph or CalDAV) → window replaced in the calendar tables, guarded by the round's account identity → events `calendar-changed` and `calendar-status` → `commands/calendar.rs` `list_calendars` / `list_events` / `get_event` → `db/calendar.rs` → calendar views. Access tokens only via `sessions::calendar_secret`, which requires Calendar on, cached in `calendar::Runtime`. Descriptions reach the interface only through `get_event` (mail sanitiser) and are shown through the reading pane's `useCleanHtml` and MailBody. *Planned (S12B–S15B):* writes go to the provider, then the cache.
   The mail path is not touched by it.

## Invariants (each enforced somewhere — name where)
- Mail scope strings — tests in `src-tauri/src/oauth/mod.rs` (read-only for the calendar run).
- Command, event and setting contracts — `src-tauri/tests/contract/*.txt`, checked by
  `src-tauri/tests/contract.rs`.
- Generated types match the engine — `pnpm gen:types:check`.
- Interface layers and rules — `scripts/check-ui.mjs`.
- Engine size limits — `scripts/check-engine.mjs` with `scripts/engine-limits-baseline.txt`.
- The engine names only hosts PRIVACY.md lists — `scripts/check-hosts.sh` with
  `scripts/allowed-hosts.txt`.
- Migrations are append-only — `src-tauri/src/store.rs` `MIGRATIONS`; `scripts/promote-check.sh`.

## Risk areas (where a change needs a flagged review)
- Sign-in, scopes and tokens — `src-tauri/src/oauth/`, `src-tauri/src/sessions.rs`, `signin.rs`.
- Schema — `src-tauri/migrations/`, `src-tauri/src/store.rs`.
- Sanitising, images and links — `src-tauri/src/parse.rs`, `src-tauri/src/guard.rs`.
- New network hosts — anything that changes `scripts/allowed-hosts.txt` or `PRIVACY.md`.

## How to debug at 02:00
- Interface: `pnpm dev`, then `?screen=<name>` (names in `src/app/screens.ts`). One UI spec:
  `HANKOMAIL_UI_PORT=<n> npx playwright test tests/ui/<spec> --trace off`.
- Engine: `cargo test --manifest-path src-tauri/Cargo.toml --lib <module>`; a sync error shows as
  the account's status in the app.
- Rollback: within the run, `git revert` of a step's squash commit on `calendar/main`; nothing
  reaches `main` before the human's final PR.

## Decisions
See `docs/decisions/` — one ADR per plan §4 fork and per worker edge-case decision.
