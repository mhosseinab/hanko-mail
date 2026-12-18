# Architecture map — HankoMail

The map, not the manual. Update it in the same commit as the code it describes. If this file and
the code disagree, the code is right and this file is a bug.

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
| `src-tauri/src/ai` | Ask Hanko, model requests, mail tools and recovery | `tauri` outside `ai/commands.rs` | `ai/question.rs`, `ai/agent.rs`, `ai/tools/mod.rs` |
| `src-tauri/src/oauth` | Google and Microsoft sign-in, tokens, scopes; the separate calendar consent (`oauth/calendar.rs`) | — | `oauth/config.rs`, `oauth/tokens.rs` |
| `src-tauri/src/sync_loop.rs`, `sync.rs`, `imap.rs`, `pop3_sync.rs` | one mail task per account | — | `sync_loop.rs:spawn_account` |
| `src-tauri/src/graph.rs` | Outlook categories over Microsoft Graph | — | `graph.rs` |
| `src-tauri/src/parse.rs` | MIME parsing and HTML sanitising (`ammonia`) | — | `parse.rs:sanitize_html` |
| `src-tauri/src/calendar/` | the calendar switch per account and its runtime token cache (`mod.rs` `Runtime`, `connect.rs`), shared types (`model.rs`); provider clients: Google (`google.rs`), Graph (`graph_calendar.rs`), CalDAV (`caldav.rs`, `caldav/objects.rs`, `dav_xml.rs`) over shared helpers (`remote.rs`); one refresh (`sync.rs`, no `tauri`) and the task per account (`task.rs`) | `tauri` (except `task.rs`) | `calendar/sync.rs`, `calendar/connect.rs` |
| `src-tauri/src/ical.rs`, `ical/writer.rs` | iCalendar VEVENT parse and write (for CalDAV) | — | `ical::parse` |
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
4. Calendar read path (built): calendar task per account (`calendar/task.rs`, only if switched on; every 10 minutes, on wake and on a network change) → `calendar/sync.rs` refresh → provider client (Google, Graph or CalDAV) → window replaced in the calendar tables, guarded by the round's account identity → events `calendar-changed` and `calendar-status` → `commands/calendar.rs` `list_calendars` / `list_events` / `get_event` → `db/calendar.rs` → calendar views. Access tokens only via `sessions::calendar_secret`, which requires Calendar on, cached in `calendar::Runtime`. Descriptions reach the interface only through `get_event` (mail sanitiser) and are shown through the reading pane's `useCleanHtml` and MailBody.
   The mail path is not touched by it.
5. Calendar writes: `commands/calendar.rs` → `calendar/write.rs` → the provider (`google/write.rs`, `graph_calendar/write.rs`, `caldav_write.rs`); the cache is written only after the provider accepts, then the calendar is refreshed and `calendar-changed` sent. Reminders: `calendar/task.rs` reads `db::reminder_rows` and shows the notice locally (`calendar/reminders.rs`), with no request.

## Ask Hanko

[AskPanel](../src/features/ask/AskPanel.tsx) shows progress for a question managed by
[assistant.ts](../src/state/assistant.ts). The chat opts into persistence through `ai_ask`.
Closing the panel keeps the run alive. The header shows activity without showing the question.

![Ask Hanko stages and the encrypted checkpoint used to resume a batch](assets/ask-hanko.svg)

### One attempt

1. [question.rs](../src-tauri/src/ai/question.rs) builds the scope and masks the question.
   The open thread restricts the visible message IDs. The two report tools and remote search
   are available only in the all-mail scope.
2. [agent.rs](../src-tauri/src/ai/agent.rs) drives Rig’s `AgentRun` through up to 12 planning
   rounds per attempt. Reading batches and retries can add model requests. [Line](../src-tauri/src/ai/run.rs)
   handles request review, history and cancellation.
3. [plan.rs](../src-tauri/src/ai/tools/plan.rs) derives Find, Read, Check and Answer from the
   work in progress. Checking a gap can send the reader back to an earlier stage.
   Local queries see the restricted, read-only [mail window](../src-tauri/src/db/window.rs).
   Remote search can fetch missing text from the user's mail server.
4. [Collect](../src-tauri/src/ai/tools/collect.rs) stores checked fields in local tables for SQL.
   The same IDs and fields can reuse a completed collection within the question. Remote search
   invalidates that lookup. The two report tools calculate and format their own final answers.

### Context and recovery

[Compaction](../src-tauri/src/ai/agent/compact.rs) estimates the input budget from explicit
window hints in the model name, a conservative fallback and any smaller limit reported by the
server. It reserves room for output and accounts for instructions and tool definitions.
When history grows, the engine keeps the goal and a [bounded summary](../src-tauri/src/ai/tools/resume.rs)
of progress, gaps, table schemas and recent results. Verified rows and numeric evidence stay
available locally even when their original text leaves the prompt.

[Checkpoint writes](../src-tauri/src/ai/tools/checkpoint.rs) store the scope, work, request
tally and reader position in the encrypted `ask_checkpoints` table
([migration 20](../src-tauri/migrations/0020_ask_checkpoints.sql)). The UI receives the saved
count after the write succeeds. [Storage](../src-tauri/src/db/checkpoints.rs) keeps the latest
four questions, rejects checkpoints older than seven days and removes expired rows on listing.

On startup, `ai_paused` lists previews. **Resume** claims the checkpoint under a new run token,
checks the scope, model, sharing rules and message identities, refreshes masking and starts
with fresh review decisions. The reader continues from the saved position. A failed batch
can resume at half size. [Automatic retries](../src-tauri/src/ai/agent/retry.rs) are bounded
and cancellable. Completion, Stop and discard remove the checkpoint. Clearing chat or removing
an account clears saved questions. [Request history](../PRIVACY.md) is separate.

### Financial tools

| Tool | Model task | Local checks |
| --- | --- | --- |
| [`recurring_costs`](../src-tauri/src/ai/tools/recurring.rs) | Group receipts and notices, select price positions | Validate the price and billing interval, use the latest plan status, recheck unresolved messages once across batches and link remaining gaps. Sum by currency. |
| [`financial_report`](../src-tauri/src/ai/tools/financial.rs) | Classify documents by flow and category, identify dates and amounts | Check evidence and period, [reconcile copies and payments](../src-tauri/src/ai/tools/financial/reconcile.rs), report gross amounts and stated tax. [Scanned pages](../src-tauri/src/ai/tools/financial/scans.rs) require separate approval and confirmation. |

## Invariants (each enforced somewhere — name where)
- Mail scope strings — tests in `src-tauri/src/oauth/mod.rs`.
- Command, event and setting contracts — `src-tauri/tests/contract/*.txt`, checked by
  `src-tauri/tests/contract.rs`.
- Generated types match the engine — `pnpm gen:types:check`.
- Interface layers and rules — `scripts/check-ui.mjs`.
- Engine size limits — `scripts/check-engine.mjs` with `scripts/engine-limits-baseline.txt`.
- The engine names only hosts PRIVACY.md lists — `scripts/check-hosts.sh` with
  `scripts/allowed-hosts.txt`.
- Migrations are append-only — `src-tauri/src/store.rs` `MIGRATIONS`.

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
