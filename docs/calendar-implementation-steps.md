# Calendar — Step-by-Step Implementation

**Status: READY TO EXECUTE (2026-12-14).** Companion to `calendar-plan.md` (the *why*). This file
is the *how*: ordered changes, each one standalone and verifiable on its own, each with a
paste-ready prompt and an explicit Verify block. **Read-only for workers.**

## How to use this

Run the steps in the order the graph allows. Each step lands, verifies and is squash-merged onto
`calendar/main` before anything that depends on it starts:
- The driver (`calendar-orchestrator-prompt.md`) pastes a step's fenced prompt into a fresh worker.
- Fresh reviewers re-run the step's **Verify** block.
- The integrator writes the step record.

Nothing reaches `main` until the human merges the final PR (plan §4.9).

- **S0–S10 are fully specified.**
- **S11–S19 are fully specified too.** The **P3 expansion gate** was passed on 2026-12-14 (R-16):
  a fresh planner rewrote the stubs against the code on `calendar/main` into the provider steps
  S11–S19 (with S11B–S15B), the adviser's amendments were applied, and it was committed as
  `plan: expand P3`.

## Decisions baked in (final, 2026-12-14 — from plan §4)

- **Sources:** Google Calendar API v3, Microsoft Graph calendars, and CalDAV (RFC 4791 and 6764
  discovery) for IMAP and POP3 accounts, using the stored password.
- **Consent:** calendar access is a **separate, opt-in consent per account**. The mail scope
  constants and their tests do not change. The grant is stored as `AccountSettings.calendar`
  (absent = false).
- **Store:** **instances** within the window −60 / +400 days. Timed events are stored as UTC Unix
  seconds plus an optional IANA zone name; all-day events as `YYYY-MM-DD`. **Providers expand
  recurrence.** There is no RRULE engine and no time-zone database in the engine.
- **Parsing:** `quick-xml` is the only new crate. `ical.rs` covers the VEVENT subset we need.
- **Invitations:** the provider sends them. On a CalDAV server without scheduling, guests are
  disabled, with a note. RSVP sets the user's own attendee status.
- **Sync:** a calendar task per account with Calendar switched on. It refreshes the whole window
  every 10 minutes and after writes, and skips calendars whose change marker is unchanged. Writes
  go online at once; nothing is queued offline.
- **Interface:**
  - `view: "mail" | "calendar"` in `state/ui.ts`;
  - the calendar takes `Workspace`'s wide slot, and `CalendarNav` replaces `FolderNav`;
  - pure date and layout functions live in `src/lib/calendar/`;
  - six calendar colour tokens, in light and dark;
  - a narrow window shows Agenda only.
- **No runtime flag.** `calendar/main` is the dark state.
- **Holidays** are whatever calendars the provider account already has.
- **Reminders:** a local timer drives desktop notifications, at most one per instance.

## Project rules every prompt must respect (stated once)

From `AGENTS.md` and `src-tauri/CLAUDE.md`. Each prompt restates only the rules it touches.

- **R-layers.** Interface layers import only what is allowed (`design` ← `ui` ← `patterns` ←
  `features`; `state` ← `backend`, `lib`; `lib` imports no other layer; `app` imports everything).
  Features and `app` use layout classes only; colour, type and border classes are only in
  `src/ui` and `src/patterns`. Raw `<button>`, `<input>`, `<select>`, `<textarea>` and `<a>`
  appear only in `src/ui`. `src/ui` components take typed props, never `className`. Colours are
  tokens from `src/design/tokens.css`; icons come from `src/ui/Icon.tsx`. A file is at most 250
  lines. `node scripts/check-ui.mjs` enforces this.
- **R-backend.** Only `src/backend/tauri.ts` calls Tauri. A backend change works in both
  `tauri.ts` and `src/backend/sample/`.
- **R-engine.**
  - A command lives in `commands/<domain>.rs`, plus one line in `lib.rs`'s handler list and one in
    `tests/contract/commands.txt`. The body is at most 25 lines.
  - Queries live in `db/<concern>.rs`, re-exported by `db/mod.rs`. The database is reached only
    through `state.rs` and `db/`.
  - Events are sent only through `events.rs`. Settings are read only through `settings.rs`.
  - `tauri` is used only in the files `src-tauri/CLAUDE.md` lists.
  - No file over 400 lines before its tests; no function over 60 lines; `lib.rs` at most 150
    lines.
  - No trait, generic or macro with only one user; no new dependency without a reason.
  - Every engine change comes with a Rust test.
- **R-contract.** The command names, event names and payloads, setting keys and the schema are
  contracts. Change them on purpose only, and update `tests/contract/*.txt`. After an engine type
  changes, run `pnpm gen:types` and commit `src/backend/generated.ts`; never edit it by hand.
- **R-migrations.** Never edit a released migration. Append a new file and add it to `MIGRATIONS`
  in `store.rs`.
- **R-security.**
  - Never weaken certificate checks, HTML sanitising, remote image blocking, link checks or the
    masking of AI requests.
  - A password is sent only after the server's certificate is accepted.
  - The app connects only to what PRIVACY.md lists; a new host fails `scripts/check-hosts.sh`
    until it is listed.
  - Never log or print passwords, tokens or mail and event content. Use made-up data in tests.
  - Calendar data never goes to the AI model server.
- **R-tests.**
  - Write a failing test first.
  - Existing tests, this document and the Verify blocks are read-only. Do not edit or weaken an
    existing test.
  - No stubs or TODOs.
  - Mail content and the calendar must look as they do in the Figma frames named in the step.
- **R-style.**
  - Make the smallest change that does the job, in the style of the code around it.
  - Do not run `cargo fmt`, and do not reformat code you are not changing.
  - Stage files by name.
  - Commit message: `S<N>: <what changed for the user, in plain words>`.
  - Do not edit `CHANGELOG.md`.

## Commands (the only ones Verify blocks use)

Every check runs through `scripts/agent-check.sh <label> <cmd>`, which S0 installs. It prints one
digest line with the real exit code and keeps the full log.

| Purpose | Command | Expected |
|---|---|---|
| Bootstrap a worktree | `scripts/calendar-init.sh` (S0) | exit 0; prints `UI port <n>` and `engine: ready` or `engine: NOT RUN (<reason>)` |
| Interface fast verify | `pnpm typecheck && pnpm test` | exit 0 |
| One UI spec | `HANKOMAIL_UI_PORT=$UI_PORT npx playwright test tests/ui/<spec> --trace off` | `N passed` |
| UI rules | `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` | exit 0 |
| Engine fast verify | `cargo test --manifest-path src-tauri/Cargo.toml --lib <module> -q` | `test result: ok` |
| Contract | `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q` | ok |
| Generated types | `pnpm gen:types:check` | exit 0 |
| Engine limits | `node scripts/check-engine.mjs` (S0) | exit 0 (no new violations over the baseline) |
| Hosts tripwire | `scripts/check-hosts.sh` (S0) | exit 0; every host literal is in `scripts/allowed-hosts.txt` |
| Mail scope tests untouched | `git diff calendar/main -- src-tauri/src/oauth/mod.rs \| grep -c '^-[^-]'` | `0` |
| CalDAV against Radicale | `sh tests/caldav-server.sh && HANKOMAIL_TEST_CALDAV=127.0.0.1:5232 cargo test --manifest-path src-tauri/Cargo.toml --test caldav_sync -q` | `test result: ok` (skips itself without the variable) |
| Full verify (merge gate = CI) | `scripts/check.sh && pnpm build && cargo test --manifest-path src-tauri/Cargo.toml` | exit 0 |

Engine checks need the system libraries S0 installs. Where they cannot be installed, the step
records `Not verified: engine (<reason>)` and the integrator runs them at merge. A merge never
happens without them.

## Hotspots (serialized by the driver)

```
hotspots:
  - src-tauri/src/lib.rs                 # module list + handler list
  - src-tauri/tests/contract/*.txt
  - src-tauri/src/model.rs
  - src-tauri/src/store.rs
  - src-tauri/src/commands/calendar.rs     # S4, S9, S10, S11B, S15, S15B, S17
  - src-tauri/src/calendar/mod.rs          # S11B creates; S12, S13, S14, S12B–S14B, S15, S17 add lines
  - src-tauri/src/calendar/remote.rs       # S12 creates; S12B adds Target/rrule/video helpers
  - src-tauri/src/calendar/connect.rs      # S11B creates; S14 adds the CalDAV branch; S15 starts the task
  - src-tauri/src/db/mod.rs, src-tauri/src/sessions.rs, src-tauri/src/app.rs, src-tauri/src/events.rs
  - scripts/allowed-hosts.txt, scripts/engine-limits-baseline.txt
  - src-tauri/Cargo.toml, src-tauri/Cargo.lock   # Cargo.lock regenerated at merge
  - src/backend/generated.ts             # regenerated at merge (pnpm gen:types)
  - src/backend/api.ts, src/backend/tauri.ts, src/backend/sample/index.ts
  - src/app/screens.ts, src/app/screenSetups.ts, src/app/Shell.tsx
  - src/design/tokens.css
  - PRIVACY.md, docs/privacy.html
```

Hotspot rate: 14 of 20 steps touch a hotspot. That is over the 25% bar, but no
refactor-for-parallelism step is added, because each lane is serial on its own. The engine
(S1 → S11 → …) and interface (S5 → … → S10) lanes share only S4 and S16. Serializing hotspots
costs no parallelism beyond the lanes. Recorded as ruling R-0.

## Dependency graph

```
P0  S0
P1  S0→S1 ; S0→S2 ; S0→S3 ; S1→S4
P2  (interface lane)  {S3,S4}→S5→S6→S7→S8→S9→S10
P3  (engine lane) S0→S11 ; {S1,S4,S11}→S11B ; S11B→S12 ; S12→S13 ; {S2,S12}→S14
                  {S12,S10}→S12B ; {S13,S12B}→S13B ; {S14,S12B}→S14B
                  {S12,S13,S14}→S15 ; {S15,S12B,S13B,S14B}→S15B ; {S15,S10}→S16 ; {S15,S11B}→S17
P4  {S11,S11B,S14,S15B,S16,S17}→S18  (wording "go"; adviser per R-1)
P5  all→S19                     (HUMAN: live accounts)
```

Parallel batches:
- S1, S2 and S3 run together.
- After S4, the interface lane (S5…S10) runs beside the engine lane (S11…S15).
- S11 can start now, beside the interface lane.
- S13 and S14 run together after S12.
- S12B, S13B and S14B run in that order (S12B adds the helpers the other two use).
- S16 and S17 run together.

---

# Phase 0 — Harness

### S0 — Harness: per-worktree UI port, bootstrap, tripwires, loop tooling, agents
**Goal:**
- A fresh worktree is runnable with one command.
- Two worktrees can run Playwright at once without testing each other's dev server.
- New hosts and new engine-limit violations fail mechanically.
- The loop's agents and tools are in the repo.
**Depends on:** none.
**Deploy delta:** none.
**Edits:**
- `playwright.config.ts`, `vite.config.ts`, `scripts/calendar-init.sh`
- `scripts/check-engine.mjs`, `scripts/engine-limits-baseline.txt`, `scripts/check-hosts.sh`,
  `scripts/allowed-hosts.txt`, `scripts/check.sh`
- `scripts/agent-check.sh`, `scripts/progress-lint.sh`, `scripts/doc-index.sh`,
  `scripts/promote-check.sh`
- `.claude/hooks/guard-bash.sh`, `.claude/agents/*.md`, `.claude/skills/explain/`,
  `.claude/skills/promote/`, `.gitignore`
- `docs/loop-contract.md`, `docs/ARCHITECTURE.md`, `docs/decisions/ADR-0000-template.md`,
  `DEPLOY_DELTAS.md`
- `AGENTS.md` (the Commands table and a "Calendar run" note), `docs/development.md`

```
Read AGENTS.md, src-tauri/CLAUDE.md, docs/development.md, scripts/check.sh, playwright.config.ts,
vite.config.ts, .github/workflows/ci.yml and .claude/hooks/guard-bash.sh first. The skill templates
live at /root/.claude/plugins/synced/92c5231d-c450-44f8-8869-2226056e3e0b_239ad4ab-8ce0-447d-9332-dbd093f1db71/implementation-orchestration/skills/implementation-orchestration
(call it SKILL below); if that path is missing, STOP and report.

1. UI port per worktree. playwright.config.ts and vite.config.ts read HANKOMAIL_UI_PORT (default
   1420, so `pnpm dev` and CI behave exactly as today). When HANKOMAIL_UI_PORT is set, Playwright
   sets reuseExistingServer: false and starts its own `pnpm dev --port $HANKOMAIL_UI_PORT
   --strictPort`. Do not change any test file.
2. scripts/calendar-init.sh (idempotent, quiet, one ERROR line on failure):
   - pnpm install --frozen-lockfile;
   - derive UI_PORT from the worktree path (a hash mapped into 20000–29999) and print
     `UI port <n>` and `export HANKOMAIL_UI_PORT=<n>`;
   - export CARGO_TARGET_DIR=$HOME/.cache/hankomail-target (shared; cargo locks it);
   - if pkg-config finds webkit2gtk-4.1, print `engine: ready`. Otherwise, if `apt-get` is
     usable without a prompt, install the packages ci.yml installs, then print `engine: ready`.
     Otherwise print `engine: NOT RUN (webkit2gtk-4.1 missing)` and still exit 0.
3. scripts/check-engine.mjs enforces src-tauri/CLAUDE.md's limits:
   - lines of each src-tauri/src/**/*.rs file before its first `#[cfg(test)]` ≤ 400;
   - lib.rs ≤ 150 lines;
   - each fn body ≤ 60 lines (brace counting is enough);
   - each `#[tauri::command]` body ≤ 25 lines.
   Today's violators go into scripts/engine-limits-baseline.txt (one `path:item:count` per line).
   The script fails only on a violation that is not in the baseline, or that has grown.
4. scripts/check-hosts.sh lists every `https://<host>` literal in src-tauri/src outside test
   modules and `#[cfg(test)]` blocks. It fails when a host is not in scripts/allowed-hosts.txt.
   Seed the allowed list with today's hosts, each followed by the PRIVACY.md row it belongs to as
   a comment.
5. Add `check-engine` and `check-hosts` as steps in scripts/check.sh, after check-ui.
6. Loop tooling, from SKILL/scaffold:
   - scripts/agent-check.sh, scripts/progress-lint.sh, scripts/doc-index.sh and
     scripts/promote-check.sh. Fill promote-check's items: full verify, check-hosts,
     check-engine, "no existing test file modified since the last review tag", and progress-lint.
     There is no staging, so mark those items n/a with the reason "desktop app; promotion is a
     review tag".
   - .claude/skills/explain and .claude/skills/promote; DEPLOY_DELTAS.md; docs/ARCHITECTURE.md,
     filled from calendar-plan.md §2–§3; docs/decisions/ADR-0000-template.md.
   - Copy SKILL/references/loop-contract.md to docs/loop-contract.md verbatim.
7. Extend .claude/hooks/guard-bash.sh (keep every existing refusal):
   - also refuse `git reset --hard`, `git clean -f*`, `git checkout -- .` and
     `git restore --source`;
   - refuse a push to `calendar/main` from any session that is not on `calendar/main`.
8. Agents: copy SKILL/agents/*.md (not README.md) to .claude/agents/ and replace every
   placeholder with this repo's commands from calendar-implementation-steps.md "Commands". Drop
   mobile-implementer, platform-reviewer and performance-reviewer. Then:
   - ui-conformance-reviewer must compare a screenshot with the Figma frame the step names (file
     bsfg3qgFBQND8NlUaHwe8k), in light and dark;
   - security-reviewer must check R-security above;
   - the lock is "none — the shared cargo target locks itself; UI ports are per worktree".
   `grep` for leftover placeholders must be empty.
9. .gitignore: .claude/worktrees/ and .claude/agent-check-logs/.
10. AGENTS.md: add one row to the Commands table: `HANKOMAIL_UI_PORT=<n> npx playwright test …` —
    "UI tests on their own port (parallel worktrees)". Add one sentence under Working here
    pointing to docs/calendar-progress.md while the calendar run is open.
    docs/development.md: document HANKOMAIL_UI_PORT and calendar-init.sh.

Rules: R-tests (no existing test edited), R-style. Do not change application code under src/ or
src-tauri/src/. No stubs. Run the Verify block and paste the ACTUAL digest lines.
```

**Verify:**
- `scripts/calendar-init.sh` → exit 0 and prints `UI port <n>`.
- `HANKOMAIL_UI_PORT=$UI_PORT npx playwright test tests/ui/shell.spec.ts --trace off` → all
  passed. The same spec run at the same time from a second worktree on its own port also passes.
- `node scripts/check-engine.mjs` → exit 0. Appending a 30-line command body to a scratch copy
  makes it exit 1 with that file named.
- `scripts/check-hosts.sh` → exit 0. Adding `"https://example.invalid/x"` to a scratch copy of
  `graph.rs` makes it exit 1 and name `example.invalid`.
- `scripts/check.sh` → `check: ok`.
- `echo '{"tool_input":{"command":"git stash"}}' | bash .claude/hooks/guard-bash.sh; echo $?`
  → `2`, and the same for `git reset --hard`.
- `scripts/progress-lint.sh calendar` → `0 error(s)`.
- `scripts/agent-check.sh smoke true` → `smoke: exit 0`.
- `grep -rln '<[a-z /-]*cmd>\|<slug>' .claude/agents/` → empty.
- `git diff --stat calendar/main -- src src-tauri/src tests` → empty.

---

# Phase 1 — Foundations (dark)

### S1 — Calendar tables and the DB layer
**Goal:** migration 0006 creates `calendars`, `events` and `attendees`. `db/calendar.rs` can
replace a calendar's window of instances, read instances in a range, and toggle "shown". Removing
an account removes its calendar data.
**Depends on:** S0.
**Deploy delta:** none. The migration runs at app start, as every migration does.
**Edits:**
- `src-tauri/migrations/0006_calendar.sql` (new), `src-tauri/src/store.rs` (one line in
  `MIGRATIONS`)
- `src-tauri/src/db/calendar.rs` (new), `src-tauri/src/db/mod.rs`
- `src-tauri/src/model.rs` (types only)

```
Read src-tauri/CLAUDE.md, migrations/0001_initial.sql and 0004_pop3.sql, store.rs:1-80, db/mod.rs,
db/accounts.rs and one test module in db/ (e.g. db/folders.rs's tests) first, and calendar-plan.md
§4.3–§4.4.

Write 0006_calendar.sql:
- calendars(id INTEGER PK, account_id → accounts ON DELETE CASCADE, remote_id TEXT, name TEXT,
  color INTEGER 0–5 (an index into the interface's six calendar tokens), read_only INTEGER,
  shown INTEGER DEFAULT 1, can_invite INTEGER, change_marker TEXT, UNIQUE(account_id, remote_id));
- events(id INTEGER PK, calendar_id → calendars ON DELETE CASCADE, remote_id TEXT, instance_key
  TEXT, series_id TEXT NULL, title, location, description, description_is_html INTEGER,
  start_utc INTEGER NULL, end_utc INTEGER NULL, start_date TEXT NULL, end_date TEXT NULL,
  zone TEXT NULL, status TEXT CHECK(status IN ('confirmed','tentative','cancelled')),
  busy INTEGER, private INTEGER, organizer TEXT, my_response TEXT NULL
  CHECK(... IN ('accepted','tentative','declined','needs-action')), video_url TEXT NULL,
  reminder_minutes INTEGER NULL, etag TEXT, UNIQUE(calendar_id, instance_key));
  exactly one of (start_utc, end_utc) or (start_date, end_date) is set (a CHECK);
- attendees(event_id → events ON DELETE CASCADE, address, name, response, organizer INTEGER);
- index events(calendar_id, start_utc), events(calendar_id, start_date).
Append it to MIGRATIONS (never edit an older migration).

db/calendar.rs, re-exported from db/mod.rs:
- upsert_calendars(account, &[CalendarRow]), which deletes the account's calendars missing from
  the list;
- replace_window(calendar, from_utc, to_utc, &[EventRow]), in one transaction: the instances
  overlapping the window are replaced; instances outside it are kept;
- events_between(from_utc, to_utc), across shown calendars, with all-day rows matched by date,
  sorted by start;
- set_shown(calendar, bool); calendars(); event(id), with attendees.
Types in model.rs (CalendarInfo, CalendarEvent, Attendee, Response) derive ts_rs::TS with
export_to = "generated.ts", like the existing model types. Do not add any command yet.

Tests first, in db/calendar.rs:
- migration on a fresh store and on a store at version 5;
- replace_window keeps instances outside the window;
- a timed row and an all-day row both appear in a range;
- a hidden calendar's events are excluded;
- deleting the account cascades;
- the CHECK rejects a row with both time forms.
Use made-up data. Then run pnpm gen:types and commit generated.ts.
Rules: R-engine, R-migrations, R-contract, R-tests, R-style. Stay inside Edits. Run the Verify
block and paste the ACTUAL digests.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib db::calendar -q` → ok, with ≥ 6 tests.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib store -q` → ok, existing tests unchanged.
- `pnpm gen:types:check` → exit 0.
- `node scripts/check-engine.mjs` → exit 0.
- `git diff calendar/main --stat -- src-tauri/migrations` → only `0006_calendar.sql`, added.

### S2 — iCalendar subset: parse and write VEVENT
**Goal:** `ical.rs` parses the VEVENT subset in plan §4.5 into a plain struct and writes it back.
It handles line folding, escaping, `VALUE=DATE`, UTC times, `TZID` times (kept as a local time
plus the zone name), `RECURRENCE-ID` and `ATTENDEE;PARTSTAT`.
**Depends on:** S0.
**Deploy delta:** none.
**Edits:**
- `src-tauri/src/ical.rs` (new)
- `src-tauri/src/lib.rs` (one `mod` line)
- `src-tauri/tests/fixtures/ical/*.ics` (new, made up)

```
Read src-tauri/CLAUDE.md, calendar-plan.md §4.4–§4.5 and RFC 5545 §3.1 (content lines),
§3.3.5 (DATE-TIME) and §3.8 (the properties listed) first.

Write src-tauri/src/ical.rs with:
- pub fn parse(text: &str) -> Result<Vec<VEvent>>;
- pub fn write(event: &VEvent, rrule: Option<&str>) -> String.
VEvent holds uid, summary, start/end (an enum: Utc(i64) | Local{date_time, zone} | Date), location,
description, status, transp, class, organizer, attendees (address, name, partstat), recurrence_id.

Behaviour:
- Unknown properties and components are skipped, not errors.
- A VEVENT with no DTSTART is an error that names the UID.
- DURATION is turned into an end time.
- Lines are unfolded on read and folded at 75 octets on write, splitting only on UTF-8 boundaries.
- Text is escaped and unescaped (\\, \;, \, and \n).
- Output always uses CRLF.

Fixtures (made-up people and addresses) in src-tauri/tests/fixtures/ical/:
- a simple event;
- an all-day event;
- folded long lines with multibyte text;
- an event with attendees;
- an expanded instance with RECURRENCE-ID;
- a calendar with VTIMEZONE and VTODO, which are skipped.
Tests: each fixture parses to the expected struct; write → parse is identity for each; a 10 kB
description round-trips.
Add no dependency.
Rules: R-engine, R-tests, R-security (no event content in logs), R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib ical -q` → ok, with ≥ 8 tests.
- `git diff calendar/main -- src-tauri/Cargo.toml` → empty.
- `node scripts/check-engine.mjs` → exit 0.

### S3 — Date and layout library for the views
**Goal:** pure, tested functions in `src/lib/calendar/` that cover:
- month grid weeks, with the locale's first day of the week and Monday as the fallback;
- week and day ranges;
- the position of an event block from its start and end in minutes;
- overlap columns (Thursday's 16:00 and 16:30 pair from the Figma week sits side by side);
- month-cell overflow ("+N more");
- the "now" line position;
- formats: `14 – 20 December 2026`, `Monday, 14 December 2026` and `14:00 – 15:00`, from `Intl`
  in the user's locale;
- "show the zone only when it differs from the system zone".

The UI tests run in two time zones.
**Depends on:** S0.
**Deploy delta:** none.
**Edits:** `src/lib/calendar/{dates,layout,format}.ts` and their `.test.ts` files (new);
`playwright.config.ts` (two projects).

```
Read AGENTS.md "Interface rules", src/lib/ (its existing style and tests), the ui-ux-date rules
in calendar-plan.md §4.4, and the Figma frames 32 (month), 34 (week) and 35 (day) of file
bsfg3qgFBQND8NlUaHwe8k (use the Figma screenshot tool if you have it; otherwise the plan's
description is enough). src/lib imports no other layer.

Functions take plain values (Date, minutes, locale string, zone string) and return plain values.
No React and no store.

Rules:
- An all-day event spanning days becomes one segment per week row.
- An event crossing midnight is clipped per day.
- Overlap columns share the width equally inside a cluster of overlapping events.
- Blocks shorter than 30 minutes are flagged `compact`; the time then goes in the title line, as
  in the Figma week.

Tests (vitest), first:
- DST days in Europe/Berlin (29 March and 25 October 2026);
- a week starting Sunday for en-US and Monday for en-GB and de-DE;
- a 3-event overlap cluster;
- "+2 more" in a month cell with 5 events;
- the zone shown only when it differs.

Add to playwright.config.ts two projects, `tz-berlin` (Europe/Berlin) and `tz-la`
(America/Los_Angeles). Calendar specs run in both; existing specs keep their current single
project — do not edit any existing spec. Every export must have an importer (a test counts only if
unused-exports allows it; check scripts/unused-exports.mjs).
Rules: R-layers, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `pnpm test -- src/lib/calendar` → all passed, ≥ 15 tests.
- `pnpm typecheck` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `HANKOMAIL_UI_PORT=$UI_PORT npx playwright test tests/ui/shell.spec.ts --trace off` → passed,
  with the project list unchanged for it.

### S4 — Read-only calendar commands, `CalendarApi` and sample calendar data
**Goal:**
- The interface can list calendars and events and toggle a calendar, through `CalendarApi`, in
  both backends.
- The sample backend serves a week shaped like the Figma week (frame 34), placed in the week of
  `SAMPLE_NOW`, with "today" = `SAMPLE_NOW`'s day. That week includes:
  - personal, work, family and holiday calendars;
  - an all-day trip;
  - an overlapping pair;
  - events under 30 minutes;
  - a busy Friday.
**Depends on:** S1.
**Deploy delta:** none.
**Edits:**
- `src-tauri/src/commands/calendar.rs` (new), `src-tauri/src/commands/mod.rs`,
  `src-tauri/src/lib.rs` (handler lines)
- `src-tauri/tests/contract/commands.txt`
- `src/backend/api.ts`, `src/backend/tauri.ts`, `src/backend/generated.ts` (regenerated)
- `src/backend/sample/calendar.ts` (new), `src/backend/sample/index.ts`, `src/types.ts`

```
Read src-tauri/CLAUDE.md "Where things are", commands/folders.rs (a small command module),
lib.rs:241-325, tests/contract.rs:300-320, src/backend/api.ts, src/backend/tauri.ts,
src/backend/sample/{index,clock,mail}.ts and db/calendar.rs (from S1) first.

Add the commands list_calendars(), list_events(from_utc, to_utc) and
set_calendar_shown(calendar_id, shown). Each body is at most 25 lines and makes one db call
through state. Register them in lib.rs and in tests/contract/commands.txt (sorted). Run
pnpm gen:types and commit generated.ts.

In api.ts, add `CalendarApi` with the three methods and add it to the `Backend` union.
Implement it in tauri.ts (invoke) and in sample/calendar.ts, typed
`Pick<Backend, keyof CalendarApi>`, spread into sample/index.ts. Sample events are built with
at() from sample/clock.ts, so they follow SAMPLE_NOW. Use made-up names. The sample
set_calendar_shown changes the in-memory state, so a later list_events reflects it.

Tests:
- Rust: a command-level test that list_events returns S1's rows in a range;
- vitest: in sample.test.ts or a new sample/calendar.test.ts, the sample week has an overlapping
  pair, an all-day multi-day event and a compact event; a hidden calendar disappears.
Rules: R-engine, R-contract, R-backend, R-tests, R-style. Stay inside Edits. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q` → ok.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib commands::calendar -q` → ok.
- `pnpm gen:types:check` → exit 0.
- `pnpm typecheck && pnpm test` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `git diff calendar/main -- src-tauri/tests/contract/commands.txt` → exactly 3 added lines.

---

# Phase 2 — Interface on sample data (dark)

Every P2 step has the same extra rules:
- **Figma fidelity.** The `ui-conformance-reviewer` compares screenshots of the step's screens
  with the named frames, in light and in dark.
- **States.** Loading, empty, error and read-only states use the existing patterns
  (`EmptyState`, `Banner`).
- **Accessibility.** Keyboard and screen-reader access: every interactive element is a `src/ui`
  control with a label; the grids use roles and labels; focus returns after a dialog closes.
- **Screens.** New `?screen=` entries in `src/app/screens.ts` let the reviewer open each state.

### S5 — Mail / Calendar switch, calendar shell, sidebar and toolbar
**Goal:**
- A segmented **Mail / Calendar** switch at the top of the sidebar, in both modes, as on every
  mail frame and frame 32.
- Choosing Calendar shows:
  - `CalendarNav`: the "New event" button (it opens nothing yet; S10 wires it); the mini month,
    with today marked and a click that moves the range; calendars grouped by account, each with a
    colour checkbox that toggles visibility through `set_calendar_shown`; and the sync status at
    the bottom.
  - The calendar toolbar: Today, previous and next, the range title, and the
    Day / Week / Month / Agenda switch.
- The mail views are unchanged when Mail is chosen.
- Shortcuts: `g c` goes to calendar and `g m` to mail. In calendar, `t` is today, `j`/`k` or the
  arrow keys go next and previous, and `d`/`w`/`m`/`a` change the view. All of them are listed in
  the shortcuts sheet.
**Depends on:** S3, S4.
**Deploy delta:** none.
**Edits:**
- `src/state/ui.ts`, `src/state/calendar.ts` (new), `src/state/index.ts`, `src/state/types.ts`
- `src/app/Shell.tsx`, `src/app/Workspace.tsx`, `src/app/keymap.ts`, `src/app/screens.ts`,
  `src/app/screenSetups.ts`
- `src/features/calendar/{CalendarNav,CalendarToolbar,CalendarView,MiniMonth}.tsx` (new)
- `src/features/folders/FolderNav.tsx` (switch slot only)
- `src/patterns/{ViewSwitch,CalendarToggle}.tsx` (new), `src/ui/SegmentedControl.tsx` (new, if no
  existing segmented control fits)
- `src/design/tokens.css` (six calendar colours in light and dark)
- `src/features/shortcuts/*` (list entries only)
- `tests/ui/calendar-shell.spec.ts` (new), `tests/ui/summary.ts` (carried: print the project name)

```
Read AGENTS.md "Interface rules", src/app/Shell.tsx, src/app/Workspace.tsx, src/state/ui.ts,
src/state/index.ts, src/app/keymap.ts, src/features/folders/FolderNav.tsx,
src/features/settings/SettingsNav.tsx (how a nav replaces FolderNav), src/design/tokens.css,
src/ui/Icon.tsx, and Figma frames 32 and any mail frame (e.g. the inbox, 7:147) first.

Add `view: "mail" | "calendar"` to the ui slice. Shell reads it like settingsOpen: calendar →
CalendarView in the wide slot and CalendarNav in the folders pane. The switch is a shared pattern
rendered at the top of both FolderNav and CalendarNav. Calendar state goes in state/calendar.ts:
range anchor date, mode (day/week/month/agenda), calendars and shown flags, the selected event,
and load status. It calls CalendarApi through the backend.

Six calendar tokens go in tokens.css with light and dark values. Make the Work and Personal hues
clearly distinct (the Figma pair is too close). Check AA contrast of the text tokens on their soft
backgrounds.

CalendarView, for this step, renders the toolbar and an empty body region labelled with the mode.
S6–S8 fill it. Persist nothing new to settings.

Tests first, in tests/ui/calendar-shell.spec.ts, running in both tz projects:
- the switch moves between mail and calendar, and back to the same mail folder;
- the toolbar title follows Today, next and previous for each mode;
- hiding a calendar calls set_calendar_shown;
- the keyboard shortcuts work;
- the switch is reachable by Tab and announces its state.
Do not edit existing specs; they must still pass, since mail is the default view.
Carried in:
- tests/ui/summary.ts prints only test.title, so calendar specs print twice (tz-berlin, tz-la) —
  include the project name.
- The six calendar colour tokens follow hue anchors 0 blue, 1 green, 2 orange, 3 purple, 4 red,
  5 teal (calendar/remote.rs, S12).
Rules: R-layers, R-backend, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `pnpm typecheck && pnpm test` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `HANKOMAIL_UI_PORT=$UI_PORT npx playwright test tests/ui/calendar-shell.spec.ts --trace off` →
  all passed in both projects.
- `HANKOMAIL_UI_PORT=$UI_PORT npx playwright test --trace off` → the full UI suite is green.
- Reviewer screenshot of `?screen=calendar-month` compared with frame 32's sidebar and toolbar, in
  light and dark.

### S6 — Month view with "Up next"
**Goal:** frame 32:
- the "Up next" cards: the next 4 events from now, each with day, calendar colour, title, time and
  an icon for the video or location;
- a month grid of 5 or 6 weeks, with muted days outside the month and today marked;
- event chips by calendar colour; all-day events spanning across days;
- "+N more", which opens the day.

Clicking a day goes to Day view. Clicking an event selects it (the details are S9).
**Depends on:** S5.
**Deploy delta:** none.
**Edits:**
- `src/features/calendar/{MonthView,UpNext}.tsx` (new), `src/features/calendar/CalendarView.tsx`
- `src/patterns/{EventChip,UpNextCard,MonthCell}.tsx` (new), `src/ui/DateBadge.tsx` (new)
- `src/app/screens.ts`, `tests/ui/calendar-month.spec.ts` (new)

```
Read the S3 layout functions, the S5 CalendarView and state/calendar.ts, AGENTS.md "Interface
rules", and Figma frame 32 and the components frame 170:12998 (Event chip, Date, Up next card)
first.

Build the month view on S3's month grid and overflow functions; do not re-implement date maths.
The empty state: a month with no events still shows the grid, and "Up next" says "Nothing
coming up". Loading: a skeleton grid, no spinner over content. Error: the existing Banner with
"Retry".
Tests in both tz projects:
- 35 or 42 cells;
- today marked;
- "+2 more" on the busy day opens Day view;
- an all-day trip spans its days;
- Up next lists 4 cards in order;
- keyboard: arrow keys move the focused day, Enter opens it.
Rules: R-layers, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `pnpm typecheck && pnpm test` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `npx playwright test tests/ui/calendar-month.spec.ts` (on `$UI_PORT`) → all passed in both
  projects.
- Reviewer screenshot compared with frame 32, in light and dark.

### S7 — Week and day views
**Goal:** frames 34 and 35:
- a day header, with today in the Today date style;
- an all-day row;
- a time grid that scrolls to 07:00 at first;
- hour lines and subtle weekend columns;
- event blocks by calendar colour, with a left edge, the title, and the time unless compact;
- overlapping events side by side;
- the red "now" line with its dot and time label, on today's column only in week view, and across
  the column in day view;
- Day view's header summary, e.g. "5 events · 3 hours busy".
  busy:false events are not counted as busy (ruling at S7 review)

Clicking empty time does nothing yet (S10). Clicking a block selects it, with the selected style
of frame 35.
**Depends on:** S6.
**Deploy delta:** none.
**Edits:**
- `src/features/calendar/{WeekView,DayView,TimeGrid,AllDayRow,NowLine}.tsx` (new),
  `src/features/calendar/CalendarView.tsx`
- `src/patterns/EventBlock.tsx` (new)
- `src/app/screens.ts`, `tests/ui/calendar-week-day.spec.ts` (new)
- `src/lib/calendar/layout.ts`, `src/lib/calendar/layout.test.ts` (new test only; carried from S3)

```
Read the S3 layout functions (block geometry, overlap columns, now line), S6's files, AGENTS.md
"Interface rules", and Figma frames 34 and 35 and the Event block component (177:13748) first.

Geometry comes only from S3's functions. The now line updates every minute from the store's
clock (the sample clock is fixed in screen mode). Very long days must not grow the page: the grid
scrolls inside the view. Each block has an accessible name "<title>, <time>, <calendar>". The
grid is navigable: arrow keys between events in time order, and Enter selects.

Tests in both tz projects:
- the overlapping pair renders side by side, at half width each;
- a compact block shows "09:30 Standup" on one line;
- the all-day trip spans Saturday and Sunday;
- the now line sits on today only in week view;
- the day summary is right;
- on the DST day in Berlin the 02:00–03:00 hour is handled without a gap in the block positions
  (use a screen with that date).
Carried in from S3 round 2 (open MEDIUM): src/lib/calendar/layout.ts:41 — `endMin = max(wallEnd,
startMin + elapsed)` over-extends a block that covers the whole repeated hour (Berlin 25 Oct 2026,
23:00Z–03:00Z → [60,300], should be [60,240]; 22:00Z–21:00Z → 1380, should be 1320). Fix: use
`startMin + elapsed` only when wallEnd <= startMin, else wallEnd; keep 00:30Z–01:30Z → 150–210;
add a test for an event covering the whole repeated hour. Also decide whether week/day blocks of
multi-day events show day context (timeRange shows times only), and ja-JP consistency of
timeRange across midnight.
Rules: R-layers, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `pnpm typecheck && pnpm test` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `npx playwright test tests/ui/calendar-week-day.spec.ts` → all passed in both projects.
- Reviewer screenshots compared with frames 34 and 35, in light and dark.

### S8 — Agenda view and the narrow window
**Goal:**
- Agenda: a list grouped by day, from today, 30 days, with "Load more". Each row shows the time
  (or "All day"), the calendar colour, the title and the location.
- In a narrow window (the existing `compact` breakpoint), the calendar shows Agenda only, and the
  view switch hides Day, Week and Month.
- Empty state: "No events in the next 30 days".
**Depends on:** S7.
**Deploy delta:** none.
**Edits:**
- `src/features/calendar/AgendaView.tsx` (new), `src/features/calendar/CalendarView.tsx`,
  `src/features/calendar/CalendarToolbar.tsx`
- `src/app/narrowSetups.ts`, `src/app/screens.ts`, `tests/ui/calendar-agenda.spec.ts` (new)

```
Read S5–S7's calendar files, src/app/narrowSetups.ts, src/app/NarrowTop.tsx and
tests/ui/narrow.spec.ts (read only) first. There is no Figma frame for Agenda. Reuse the patterns
EventChip and GroupLabel and the ListHeader style of the mail list, so it looks like the app's
own lists.
Tests in both tz projects: grouping by day; all-day rows first within a day; Load more;
narrow-window behaviour; the empty state.
Rules: R-layers, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `pnpm typecheck && pnpm test` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `npx playwright test tests/ui/calendar-agenda.spec.ts tests/ui/narrow.spec.ts` → all passed.

### S9 — Event details panel and RSVP
**Goal:** frame 35's right panel, for the selected event in Day view. Week and Month show the
same panel as a popover anchored to the event. It contains:
- the calendar name and account, with Edit, More (Delete, Copy link) and Close;
- the title, the date and time, and the repeat summary;
- "Join video call" with the link shown, through the existing link check;
- the guests with their responses and the count;
- "Going?" with Yes / Maybe / No, which calls `respond_to_event`;
- the description, sanitised as mail is, with remote images blocked;
- related mail, a link to messages whose subject or invitation matches. v1 matches on the event's
  title in mail from the organizer within 30 days, or is hidden when there is none;
- the reminder.

A read-only calendar hides Edit and Delete. Escape closes the panel and returns focus to the
event.
**Depends on:** S7.
**Deploy delta:** none.
**Edits:**
- `src/features/calendar/{EventDetails,EventPopover,RsvpChoice}.tsx` (new),
  `src/features/calendar/{DayView,WeekView,MonthView}.tsx` (mount points)
- `src/state/calendar.ts`, `src/backend/api.ts`, `src/backend/calendarApi.ts` (new; carried),
  `src/backend/sample/calendar.ts`, `src/backend/tauri.ts`
- `src-tauri/src/commands/calendar.rs`, `src-tauri/src/lib.rs`,
  `src-tauri/tests/contract/commands.txt`, `src/backend/generated.ts`
- `src/app/screens.ts`, `tests/ui/calendar-details.spec.ts` (new)

```
Read S5–S7's files, src/features/reading/ (how mail HTML is sanitised and links checked, and how
remote images are blocked; reuse it, never a second sanitiser), src/ui/Dialog.tsx, and Figma
frame 35 and the Guest and Choice chip components first.

Add respond_to_event(event_id, response) to CalendarApi. In this step, the engine command only
records the response in the cache and returns. Sending it to the provider is S15's work, and that
is noted in the command's doc comment as the contract: "S15 sends it to the provider". That note
is not a TODO. The sample backend updates its in-memory event.

Hostile description test:
- a description with <script>, an onerror attribute and a remote <img> shows no script and no
  remote load;
- a "javascript:" link is not clickable.
Other tests in both tz projects: open and close by keyboard with focus returned; RSVP updates the
count; a read-only calendar has no Edit; the popover in Week and Month.
Carried in:
- From P3: move `CalendarApi` from src/backend/api.ts (246/250 lines) to src/backend/calendarApi.ts.
- Write the 'not connected'/'cache only' tests on an account with no `calendar_accounts` row.
Rules: R-security (sanitising, links, images), R-layers, R-backend, R-contract, R-engine,
R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q` → ok.
- `pnpm gen:types:check` → exit 0.
- `pnpm typecheck && pnpm test` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `npx playwright test tests/ui/calendar-details.spec.ts` → all passed, including the hostile
  description case.
- Reviewer screenshot compared with frame 35's panel.

### S10 — New and edit event dialog
**Goal:** frames 33 and 33b.
- **Open it:** from "New event", by dragging or clicking on empty time (it starts with that slot),
  or from Edit in the details panel.
- **Fields:**
  - the title, with focus on open;
  - Event / Task chips (Task is shown disabled, with a tooltip "Tasks are coming later");
  - Starts and Ends, each with date and time. Typing is always allowed. The end follows the start
    and keeps the duration. An end before the start is prevented, with the suggestion "Ends at
    <start + 1 hour>?", and the "Ends · 1 hour" hint;
  - All day;
  - the time zone row, shown only when it differs from the system zone, or after "Change";
  - Repeat: None, Daily, Weekdays, Weekly on <day>, Monthly on <date>, or Yearly;
  - calendar chips, writable calendars only;
  - guests, with the address book's suggestions from `db/contacts`, the "Invitations are sent
    from <address>" note, and "Guests can invite others";
  - the video link;
  - location, reminder, description and attachment (the attachment is shown disabled, with
    "Attachments are coming later");
  - visibility.
- **Save** with the button or Ctrl+Enter. Cancel or Escape with unsaved changes asks first, using
  the existing pattern.
- **Edit** of a repeating event asks "This event / All events".

The sample backend implements create, update and delete.
**Depends on:** S9.
**Deploy delta:** none.
**Edits:**
- `src/features/calendar/{EventDialog,WhenFields,GuestsField,RepeatField}.tsx` (new),
  `src/features/calendar/{CalendarView,TimeGrid,CalendarNav,EventDetails}.tsx` (open points)
- `src/ui/TimeField.tsx` (new), `src/patterns/{DetailRow,ChoiceChips}.tsx` (new)
- `src/state/calendar.ts`, `src/backend/api.ts`, `src/backend/sample/calendar.ts`,
  `src/backend/tauri.ts`
- `src-tauri/src/commands/calendar.rs`, `src-tauri/src/lib.rs`,
  `src-tauri/tests/contract/commands.txt`, `src/backend/generated.ts`
- `src/app/screens.ts`, `tests/ui/calendar-dialog.spec.ts` (new)

```
Read S5–S9's files, the compose dialog (src/features/compose/: how unsaved changes are guarded
and how recipients are suggested from contacts), src/ui/Field.tsx, src/ui/Dialog.tsx, and Figma
frames 33 and 33b and the Time field, Detail row, Choice chip and Guest components first.

Add to CalendarApi: create_event(draft), update_event(id, draft, scope: "this" | "series") and
delete_event(id, scope). The draft type is in model.rs, with ts-rs. In this step, the engine
commands validate the draft and return an error "Calendar is not connected"; S15 makes them
write. That contract is in the doc comment. The sample backend applies the changes in memory.

Validation in the interface and the engine:
- a title is required, and otherwise "(No title)" is used, as Google does — the sample shows it;
- the end must be after the start;
- an all-day end is inclusive in the interface and exclusive on the wire;
- a guest address must be valid;
- a read-only calendar is refused.
The time zone row is shown only when the zone differs.

Tests in both tz projects:
- create from "New event" and from a time slot;
- the end follows the start;
- an end before the start gives the suggestion, and accepting it fixes the end;
- Ctrl+Enter saves;
- Escape with changes asks;
- editing a repeating event asks for the scope;
- delete with scope;
- after save, the event appears in Week view at the right place;
- a guest suggestion from contacts;
- focus returns after close.
Carried in: write the 'not connected'/'cache only' tests on an account with no
`calendar_accounts` row.
Rules: R-layers, R-backend, R-contract, R-engine, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q` → ok.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib commands::calendar -q` → ok, including
  validation tests.
- `pnpm gen:types:check` → exit 0.
- `pnpm typecheck && pnpm test` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `npx playwright test tests/ui/calendar-dialog.spec.ts` → all passed.
- Reviewer screenshots compared with frames 33 and 33b.

---

# Phase 3 — Providers (expanded at the P3 gate, 2026-12-14, against calendar/main eca3e78)

Every P3 step has these extra rules:
- **Mail path frozen.** `sync_loop.rs`, `signin.rs`, `commands/accounts.rs`, the mail scope
  constants and every existing test stay unchanged. Each Verify has a `git diff` tripwire.
- **Fakes.** Provider tests run against a local HTTP server written in the test module (tokio
  `TcpListener` on 127.0.0.1 serving canned JSON or XML), like the token tests in `oauth/mod.rs`.
  Data is made up. Base URLs are parameters, so tests pass `http://127.0.0.1:<port>`. Production
  code passes the `https://` constants. The clients use `https_only(!cfg!(test))`, as
  `oauth/tokens.rs:56-65` does.
- **Secrets and content.** No token, password, response body or event text goes into an error,
  `eprintln!` or the log. Errors name the provider and the HTTP status only.
- **Limits.** Every response body is read through `remote::read_capped` (8 MiB per page). At most
  40 pages are read per calendar. A listing that hits a limit or fails part-way is an error, and the
  cache is kept: nothing is deleted on the strength of a partial list (as `graph.rs:16-18` does).
- **New engine modules** live under `src-tauri/src/calendar/`. `lib.rs` has a single line for them
  (`pub mod calendar;`, which replaces `pub mod calendar_model;` in S11B), because `lib.rs` is in
  the engine-limits baseline.
- **No `AppState` field is added.** Calendar runtime state is `calendar::Runtime`, a separate
  `app.manage(...)` value, because S4's tests build `AppState` field by field.

### S11 — Calendar consent and scopes (high blast radius: plan reviewed by the adviser, then security-reviewer)
**Goal:** `oauth/` can run the separate, opt-in calendar consent of plan §4.2 and fetch a
calendar access token for Google and Microsoft. The mail sign-in, its scopes and its tests do not
change.
- New pinned constants `GOOGLE_CALENDAR_SCOPE` and `MICROSOFT_CALENDAR_SCOPE`.
- A consent request per provider:
  - Google: `include_granted_scopes=true`, `access_type=offline` and `prompt=consent`;
  - Microsoft: `Calendars.ReadWrite offline_access`;
  - both: `openid email` and a `login_hint`.
- A code exchange that is refused unless the provider granted the calendar scopes and, for Google,
  the mail scope too, and unless the validated identity is the account's own login.
- `calendar_token(config, refresh)` for Google and Microsoft, built like `graph_token`.
- A privacy-consistency test, `#[ignore]`d until S18.

**Depends on:** S0. It touches only `oauth/`, so it can start now.
**Deploy delta:**
- manual(Google Cloud console: enable the Google Calendar API; add
  `https://www.googleapis.com/auth/calendar.events` and
  `https://www.googleapis.com/auth/calendar.calendarlist.readonly` to the OAuth consent screen's
  data access; add test users while in Testing; update the verification submission prepared in
  PR mhosseinab/hanko-mail#4 with the calendar justification and demo);
- manual(Microsoft Entra: app registration → API permissions → Microsoft Graph → delegated
  `Calendars.ReadWrite`. No admin consent is required for personal accounts.)

**Hotspots:** `scripts/allowed-hosts.txt`, `scripts/engine-limits-baseline.txt`.
**Edits:**
- `src-tauri/src/oauth/config.rs` (new constants only, appended after `OUTLOOK_REFRESH_SCOPE`,
  line 19)
- `src-tauri/src/oauth/tokens.rs`:
  - `Purpose` (`tokens.rs:96-101`) gains `Calendar`;
  - the scope check at `tokens.rs:148-178` moves unchanged into a new `fn has_access`;
  - `token_request` becomes `pub(super)`;
  - a `pub(super) fn granted(&self) -> Option<&str>` on `Tokens`.
- `src-tauri/src/oauth/calendar.rs` (new: consent config, exchange, `calendar_token`, tests)
- `src-tauri/src/oauth/mod.rs`: **two new lines only**, `mod calendar;` after line 11 and
  `pub use calendar::{…};` after line 16. Line 16 itself is not touched.
- `scripts/allowed-hosts.txt`:
  - add `www.googleapis.com  # Google Calendar (only for accounts where you switched Calendar on): calendar scope names; API from S12; PRIVACY.md row added by S18`;
  - extend the `graph.microsoft.com` comment with `; Calendar (Calendars.ReadWrite, S18 row)`.
- `scripts/engine-limits-baseline.txt` (lower or delete `oauth/tokens.rs:fn token_request:76`)

```
Read src-tauri/CLAUDE.md, calendar-plan.md §4.2 and §9, oauth/config.rs, oauth/flow.rs,
oauth/tokens.rs, oauth/id_token.rs (validate_direct_id_token), oauth/mod.rs (tests only — READ ONLY),
sessions.rs:124-195 and commands/accounts.rs:345-456 (the mail sign-in, for shape) first. Then
check the three scope names against Google's and Microsoft's current documentation and write the
result as a `Decision:` line in your report.

Spec:
1. config.rs, appended (do not edit any existing line):
   pub const GOOGLE_CALENDAR_SCOPE = "https://www.googleapis.com/auth/calendar.events https://www.googleapis.com/auth/calendar.calendarlist.readonly"
   pub const MICROSOFT_CALENDAR_SCOPE = "https://graph.microsoft.com/Calendars.ReadWrite"
   pub(super) const GOOGLE_CALENDAR_EXTRA = [("access_type","offline"),("prompt","consent"),("include_granted_scopes","true")]
   Each gets a doc comment saying what it reads and writes and that it is asked for only when the
   user switches Calendar on.
2. tokens.rs:
   - Move the granted-scope check from token_request into
     `fn has_access(provider, purpose, granted: Option<&str>) -> bool`. Mail and Graph keep
     today's behaviour exactly, including "no scope field = accepted".
   - Calendar requires the scope field. Google needs GMAIL_SCOPE and both calendar scopes, so the
     replaced refresh token still carries mail. Microsoft needs Calendars.ReadWrite, with or
     without the graph prefix.
   - token_request calls has_access, and shrinks. Lower its baseline line, or delete it if it is
     now ≤ 60 lines.
   - The refusal message for Calendar: "Calendar access was not granted. Switch Calendar on
     again and allow it." It is `pub const CALENDAR_NOT_GRANTED: &str`, defined in
     oauth/calendar.rs, used by tokens.rs, and exported from `oauth` (in the `pub use calendar::{…}`
     line).
3. oauth/calendar.rs:
   - pub fn calendar_config(mail: &Config) -> Config. Same client and endpoints.
     - Google: scope "openid email {GOOGLE_CALENDAR_SCOPE}", extra GOOGLE_CALENDAR_EXTRA.
     - Microsoft: scope "{MICROSOFT_CALENDAR_SCOPE} offline_access openid email", extra [].
   - pub async fn exchange_calendar_code(config, code, verifier, redirect_uri, nonce, logins: &[&str])
     -> Result<Tokens>:
     - Microsoft adds the form scope "{MICROSOFT_CALENDAR_SCOPE} offline_access openid email".
       Use Purpose::Calendar.
     - Validate the identity with validate_direct_id_token. A missing or invalid identity is
       refused ("HankoMail could not confirm which account you signed in to. Nothing was
       changed.").
     - An identity whose address matches none of `logins` (case-insensitive) is refused
       ("You signed in as {who}, but this account is {login}. Nothing was changed.", with
       {login} the first of `logins`).
     - Google must return a refresh token.
   - pub async fn calendar_token(config, refresh_token) -> Result<Tokens>. Microsoft: a
     refresh grant for "{MICROSOFT_CALENDAR_SCOPE} offline_access", with Purpose::Calendar and
     id_token dropped. Google: a refresh grant with no scope, `Purpose::Calendar` (needs
     `GMAIL_SCOPE` and both calendar scopes), id_token dropped.
   - Functions ≤ 60 lines. No new dependency.
4. mod.rs: only the two added lines.
SECURITY:
- This code decides whether a Google account's refresh token may be replaced (S11B does the
  replacing). Identity and scope checks must fail closed.
- Never put a token or a response body in an error.

Tests first, in oauth/calendar.rs `mod tests` (write your own small fake token endpoint; the
helpers in oauth/mod.rs are private and must not be edited):
- calendar_scopes_are_pinned
- mail_sign_in_requests_are_unchanged (Config::google scope = "{GMAIL_SCOPE} openid email profile"
  and its extra; Config::microsoft scope = OUTLOOK_SCOPE and extra [])
- google_calendar_consent_adds_to_the_existing_grant (URL has include_granted_scopes=true,
  access_type=offline, prompt=consent, login_hint, both calendar scopes, openid email, and NOT
  mail.google.com)
- microsoft_calendar_consent_asks_only_for_calendars (no IMAP or SMTP in the scope)
- a_google_calendar_exchange_needs_mail_and_calendar_granted (calendar only → refused; mail only →
  refused; no scope field → refused; both → ok)
- a_calendar_exchange_for_another_account_is_refused
- a_calendar_exchange_without_a_confirmed_identity_is_refused
- a_microsoft_calendar_token_asks_for_calendars_and_needs_it_granted
- a_google_calendar_token_without_the_calendar_grant_is_refused
- calendar_token_requests_do_not_follow_redirects_or_expose_error_bodies
- privacy_pages_name_every_scope, #[ignore = "un-ignored by S18"]:
  - include_str! config.rs, ../../../PRIVACY.md and ../../../docs/privacy.html;
  - for every whitespace-separated token of every `*_SCOPE` string constant in config.rs, a Google
    URL must appear in full, and a Microsoft URL by its permission name (after the last '/');
    openid, email, profile and offline_access appear by name;
  - both files must pass.
Rules: R-engine, R-security, R-tests (oauth/mod.rs tests are read-only), R-style. Stay inside
Edits. Run the Verify block and paste the ACTUAL digests.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib oauth -q` → ok. Every existing oauth test
  passes, the 10 new ones pass, and 1 is ignored.
- Mail scope tests untouched: `git diff calendar/main -- src-tauri/src/oauth/mod.rs | grep -c '^-[^-]'` → `0`.
- `git diff calendar/main -- src-tauri/src/oauth/config.rs | grep -c '^-[^-]'` → `0`.
- `git diff calendar/main -- src-tauri/src/oauth/flow.rs src-tauri/src/oauth/id_token.rs src-tauri/src/oauth/callback.rs` → empty.
- `grep -c 'ignore = "un-ignored by S18"' src-tauri/src/oauth/calendar.rs` → `1`.
- `node scripts/check-engine.mjs` → exit 0, and the `token_request` baseline line is lowered or
  gone.
- `scripts/check-hosts.sh` → exit 0.
- Reviews: `security-reviewer` (scope check refactor, identity binding, fail-closed) and the
  adviser's plan review (R-1).

**Done when:** the Verify is green, both reviews are recorded in the step record, and the two
manual deltas are in `DEPLOY_DELTAS.md`.

### S11B — Calendar switch per account: table, token, connect / disconnect / status
> **Rulings applied at dispatch (2026-12-14):** R-19 — `db/calendar.rs:321` and `:352` pin
> `schema_version == 6`; update both to exactly `7` for migration 0007 (no other test change).
> R-20 — Microsoft: the consent's access token is not cached; the calendar token always comes
> from the stored mail refresh token. R-21 — `oauth/tokens.rs` joins the Edits set for one change
> only: in the `invalid_grant` branch, `Purpose::Calendar` returns `CALENDAR_NOT_GRANTED`
> (mail and Graph text unchanged); `calendar_secret` maps it to a message containing
> "Reconnect calendar". Security reviewer covers all three.
**Goal:**
- Migration 0007 adds `calendar_accounts`, one row per account with Calendar switched on.
  Absent means off, and existing accounts are unchanged. The row goes with the account (cascade).
- The new commands:
  - `connect_calendar(account_id, server, request_id)` runs S11's consent in the browser, owned
    by the sign-in slot that `oauth_cancel_sign_in` cancels. Then:
    - **Google:** under the credentials and renewal locks, the new refresh token replaces the
      stored one, then the new access token is put in `runtime.tokens`.
    - **Microsoft:** the stored refresh token is kept, and the calendar access token is cached in
      `calendar::Runtime`.
    - In both cases the row is written.
  - `disconnect_calendar(account_id)` deletes the row and the account's calendars (their events
    and attendees cascade), and drops the Runtime token. Nothing is revoked, because mail uses
    the same grant.
  - `calendar_status()` lists the rows.
- `sessions::calendar_secret` gives a working calendar access token from `runtime.tokens`
  (`Grant::Calendar`, which calls `oauth::calendar_token`), for Google and Microsoft, renewed under
  the per-account renewal lock, with a rotated refresh token saved.
- `state.tokens` is never written or removed by calendar code.
- Password (IMAP/POP3) accounts get an error from `connect_calendar` and never open the browser.
  S14 adds CalDAV.

**Depends on:** S1, S4, S11.
**Deploy delta:** none. The migration runs at start.
**Hotspots:** `lib.rs`, `model.rs`, `store.rs`, `db/mod.rs`, `sessions.rs`, `app.rs`,
`commands/calendar.rs`, `tests/contract/commands.txt`, `generated.ts`.
**Edits:**
- `git mv src-tauri/src/calendar_model.rs src-tauri/src/calendar/model.rs`; at `lib.rs:8`,
  `pub mod calendar_model;` becomes `pub mod calendar;`; `model.rs:585` becomes
  `pub use crate::calendar::model::*;`
- `src-tauri/src/calendar/mod.rs` (new: `pub mod model; pub(crate) mod connect;` and `Runtime`),
  `src-tauri/src/calendar/connect.rs` (new)
- `src-tauri/src/calendar/model.rs` (adds `CalendarAccount` and `CalendarSource`)
- `src-tauri/migrations/0007_calendar_accounts.sql` (new), `src-tauri/src/store.rs` (one line in
  `MIGRATIONS`)
- `src-tauri/src/db/calendar_accounts.rs` (new), `src-tauri/src/db/mod.rs`
- `src-tauri/src/sessions.rs`:
  - `renewed_token(…, graph: bool)` (`sessions.rs:139-195`) takes `(cache: &TokenCache, grant: Grant)` instead;
  - new `Grant { Mail, Graph, Calendar }`;
  - `TokenCache` (line 130) becomes `pub(crate)`;
  - new `calendar_secret`.
- `src-tauri/src/app.rs` (`manage_state`, `app.rs:232`: one `app.manage(calendar::Runtime::default())`)
- `src-tauri/src/commands/calendar.rs` (3 commands; new tests appended; the helper `state()` is not
  edited), `src-tauri/src/lib.rs` (3 handler lines), `src-tauri/tests/contract/commands.txt`
  (+3), `src/backend/generated.ts` (regenerated)

```
Read src-tauri/CLAUDE.md, calendar-plan.md §4.2, §9; sessions.rs; state.rs; signin.rs:200-300
(SignIns, Attempt) and commands/accounts.rs:345-456 (oauth_sign_in: the browser flow, cancel and
locks — copy its shape, do not edit it); oauth/calendar.rs (S11); db/calendar.rs and its tests;
migrations/0006_calendar.sql; store.rs:10-19; commands/calendar.rs (S4) first.

Spec:
1. 0007_calendar_accounts.sql:
   CREATE TABLE calendar_accounts (
     account_id INTEGER PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
     source TEXT NOT NULL CHECK (source IN ('google','microsoft','caldav')),
     server TEXT,                 -- CalDAV calendar home URL, found or typed (S14)
     reminders INTEGER NOT NULL DEFAULT 1,
     last_synced INTEGER, error TEXT, reconnect INTEGER NOT NULL DEFAULT 0);
   Append to MIGRATIONS.
2. calendar/model.rs: CalendarSource (google|microsoft|caldav, lowercase) and CalendarAccount
   { account_id, source, server: Option<String>, last_synced: Option<i64>, error: Option<String>,
   reconnect: bool, reminders: bool }, camelCase, ts-rs like the other types.
3. db/calendar_accounts.rs, re-exported from db/mod.rs:
   - enable_calendar(conn, account_id, source, server: Option<&str>): an upsert that clears error
     and reconnect;
   - disable_calendar(&mut conn, account_id): one transaction deletes the account's calendars and
     the row;
   - calendar_accounts(conn) and calendar_account(conn, id).
4. calendar/mod.rs: `#[derive(Default)] pub struct Runtime { pub(crate) tokens: TokenCache }`
   (calendar access tokens by account id, Google and Microsoft), managed in app.rs.
5. sessions.rs: renewed_token(state, account_id, address, provider, cache, grant). Grant::Calendar
   calls oauth::calendar_token. graph_secret and account_secret pass their caches; their behaviour
   is unchanged. Add:
     pub(crate) async fn calendar_secret(state, runtime, account_id) -> Result<String>
   - Google and Microsoft: runtime.tokens with Grant::Calendar, which calls
     oauth::calendar_token.
   - state.tokens is never written or removed by calendar code.
   - Password accounts: an error.
6. calendar/connect.rs (no `tauri` import; the browser is opened through a parameter
   `open: &(dyn Fn(String) -> Result<()> + Send + Sync)`):
   - pub(crate) async fn connect(state, runtime, account_id, server, request_id, open)
     -> Result<CalendarAccount>
   - Steps:
     - Read the account. A password account returns
       Err("Calendar for this account needs its CalDAV server, which this build cannot reach
       yet."). S14 replaces this branch; say so in the doc comment, as the contract.
     - Otherwise, the browser half: sign_ins.begin, Loopback::bind(calendar_config), PKCE and
       nonce, open, wait_for_code(300 s) under the attempt's cancellation, and
       exchange_calendar_code with logins = [the account's address, its IMAP username].
     - Then the save half, under state.credentials and the account's renewal lock:
       - check account_exists;
       - attempt.start_saving;
       - Google: save_password(address, refresh), then put the new access token in
         runtime.tokens;
       - Microsoft: do NOT cache the consent's access token (R-20); the first calendar_secret gets it
         from the stored mail refresh token, so calendar data never rests on an ID-token claim
         (the stored refresh token is kept);
       - enable_calendar.
     - At the start of connect, and in disconnect, remove runtime.tokens[id] (account ids can be
       reused).
   - Each function ≤ 60 lines.
7. commands/calendar.rs (bodies ≤ 25 lines):
   - connect_calendar(app, state, runtime, account_id, server: Option<String>, request_id): opens
     the browser with tauri_plugin_opener in a closure passed to connect;
   - disconnect_calendar(state, runtime, account_id);
   - calendar_status(state).
   Register them in lib.rs and commands.txt, and run pnpm gen:types.
SECURITY:
- This replaces a Google refresh token in the keyring. Only after S11's identity and scope checks
  pass, under the credentials lock, and never for an account removed during the browser wait.
- An unconfirmed identity saves nothing.
- Identity matches if it equals the account's address or its IMAP username, case-insensitive.
- Never call `oauth::revoke` on connect or disconnect; the old Google refresh token is not revoked
  (revoking would kill the shared grant).

Tests first:
- db/calendar_accounts.rs:
  - migration_7_adds_calendar_accounts_to_a_version_6_store
  - enabling_twice_keeps_one_row_and_clears_the_error
  - disabling_removes_that_accounts_calendars_and_events_only
  - removing_the_account_removes_its_calendar_switch
  - the_source_check_rejects_an_unknown_source
- sessions.rs (new test; a full AppState literal is fine in a NEW test):
  - a_calendar_token_comes_from_its_own_cache_never_the_mail_one
  - mail_and_graph_renewals_use_their_own_caches
- calendar/connect.rs:
  - a_password_account_never_opens_the_browser (address sam@calendar.invalid; open panics if called)
  - a_consent_for_a_removed_account_saves_nothing (Tokens built with serde_json::from_value; no
    keyring touched)
  - connecting_forgets_a_stale_calendar_token
- commands/calendar.rs:
  - disconnect_keeps_the_mail_token_and_drops_the_calendar_token
  - calendar_status_lists_connected_accounts
Rules: R-engine, R-migrations, R-contract, R-security, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib db::calendar_accounts -q` → ok, ≥ 5 tests.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar -q` → ok. This includes
  `calendar::connect`, `commands::calendar` and S1's `db::calendar`, all unchanged.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib sessions -q` → ok.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib store -q` → ok.
- `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q` → ok, and
  `git diff calendar/main -- src-tauri/tests/contract/commands.txt | grep -c '^+[a-z]'` → `3`.
- `pnpm gen:types:check` → exit 0.
- `node scripts/check-engine.mjs` → exit 0 (lib.rs and model.rs counts unchanged).
- Mail scope tests untouched → `0`.
- `git diff calendar/main --stat -- src-tauri/src/sync_loop.rs src-tauri/src/signin.rs src-tauri/src/commands/accounts.rs src-tauri/src/oauth/mod.rs` → empty.
- Review: `security-reviewer` (keyring replacement, locks, cache invalidation; `sessions.rs`
  renewed_token refactor (mail/graph cache, lock and rotation behaviour unchanged); no
  `oauth::revoke` on connect or disconnect).

**Done when:** the Verify is green and the security review is recorded.
**CARRY-FORWARD (out):**
- S14: replace the password-account branch of `connect`.
- S15: `connect_calendar` starts the account's task, and the status fields are filled.
- S9, S10: write their "not connected" and "cache only" tests on an account with no
  `calendar_accounts` row.

### S12 — Google Calendar: calendars and instances (read) and the shared provider helpers
**Goal:**
- `calendar/remote.rs` holds what every provider shares:
  - the HTTP client (no redirects, https only outside tests, 10 s / 30 s);
  - `read_capped`;
  - `Window`, midnight UTC, −60 / +400 days;
  - `colour_index(hex)` by hue onto the six calendar tokens, with a stable fallback from the
    calendar id;
  - `Fetched { Unchanged, Rows { rows, marker } }`;
  - the `RECONNECT` error and its test.
- `calendar/google.rs` lists calendars, including subscribed holiday calendars as read-only
  (`accessRole` reader or freeBusyReader), and reads instances over a window. It uses
  `singleEvents=true`, pages through `nextPageToken`, and sends `If-None-Match` with the stored
  list ETag (a 304 is `Unchanged`).
- Mapping into S1's `EventRow`:
  - the instance id is `remote_id` and `instance_key`, and `recurringEventId` is `series_id`;
  - `dateTime` or `date`, and `start.timeZone` as the zone;
  - `transparency` gives busy, and `visibility` gives private;
  - the organizer, the attendees, and `self` as my response;
  - `hangoutLink` or a video entry point (https only) as the video link;
  - `reminders.useDefault` falls back to the calendar's default popup minutes;
  - the description is kept as-is with `description_is_html = true`, and sanitised only at
    display (S9).

**Depends on:** S11B (the `calendar/` module; `calendar_secret`).
**Deploy delta:** none. The Calendar API was enabled in S11's manual delta.
**Hotspots:** `calendar/mod.rs`, `scripts/allowed-hosts.txt`.
**Edits:** `src-tauri/src/calendar/{remote,google}.rs` (new), `calendar/mod.rs` (two `mod` lines),
`src-tauri/tests/fixtures/calendar/google/*.json` (new, made up), `scripts/allowed-hosts.txt`
(the `www.googleapis.com` comment now also covers "Google Calendar API, /calendar/v3 only").

```
Read src-tauri/CLAUDE.md, calendar-plan.md §4.3, §4.4, §4.7, §4.10; graph.rs (client and paging
style); db/calendar.rs (CalendarRow, EventRow); calendar/model.rs; the CARRY-FORWARD "midnight-aligned
windows" from S1; src/design/tokens.css (the --calendar-N tokens, if S5 has merged) first.

Spec:
- remote.rs:
  - http(), read_capped(response, limit), MAX_PAGE_BYTES = 8 MiB, MAX_PAGES = 40;
  - Window::around(now): from = UTC midnight − 60 d, to = UTC midnight + 400 d;
  - colour_index(hex): nearest hue to the anchors. Use the tokens' hues if S5 has merged,
    otherwise 0 blue 215°, 1 green 140°, 2 orange 30°, 3 purple 275°, 4 red 355°, 5 teal 180°.
    Grey or no hex: a stable hash of the remote id % 6;
  - Fetched;
  - pub(crate) const RECONNECT and fn reconnect(provider) -> Error, plus fn is_reconnect(&Error).
- google.rs (functions take `base: &str`; production passes the const
  API = "https://www.googleapis.com/calendar/v3"):
  - calendars(client, base, token) -> Result<Vec<(CalendarRow, Option<i64> /*default popup minutes*/)>>
    - summaryOverride is preferred over summary;
    - deleted entries are skipped;
    - can_invite = writable.
  - instances(client, base, token, calendar_id, window, default_reminder, marker: Option<&str>)
    -> Result<Fetched>
    - GET /calendars/{id}/events with singleEvents=true, timeMin, timeMax (RFC 3339 Z),
      maxResults=2500, showDeleted=false;
    - the calendar id is pushed as an escaped path segment (Url::path_segments_mut), never
      formatted;
    - the marker is the first page's ETag;
    - 304 → Unchanged; 410 → restart the listing once, then error;
    - 401 or 403 with reason insufficientPermissions / ACCESS_TOKEN_SCOPE_INSUFFICIENT →
      RECONNECT; 429 / 5xx → an error naming the status;
    - more than MAX_PAGES pages, or an oversized page → error.
  - Cancelled instances are dropped.
- Record `Decision:` lines: whether Google answers 304 (fixture written to the documented
  behaviour; live check in S19), and the hue anchors used.

Tests first (fake server; fixtures include a holiday calendar
"en.usa#holiday@group.v.calendar.google.com", a 3-page listing, an all-day trip, an instance of
a repeating event and a hostile description with <script> and a remote <img>):
- remote:
  - the_window_is_midnight_aligned
  - colours_map_to_the_nearest_calendar_token
  - an_oversized_body_is_refused
- google:
  - calendar_list_includes_holidays_read_only
  - instances_page_through_next_page_tokens
  - an_unchanged_list_is_not_fetched_again
  - an_expired_page_token_restarts_once
  - a_missing_scope_asks_to_reconnect
  - a_hostile_description_is_stored_as_is_and_marked_html
  - calendar_ids_are_escaped_in_the_path
  - all_day_and_timed_instances_map_with_zone_and_my_response
  - default_reminders_apply_when_the_event_uses_them
  - too_many_pages_keep_the_cache
Rules: R-engine, R-security (no token or content in errors), R-tests, R-style. Run Verify.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::remote -q` → ok, ≥ 3 tests.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::google -q` → ok, ≥ 9 tests.
- `scripts/check-hosts.sh` → exit 0.
- `node scripts/check-engine.mjs` → exit 0.
- `git diff calendar/main -- src-tauri/Cargo.toml` → empty.

**Done when:** the Verify is green. CARRY-FORWARD (out): S5 colour hues (Section 3a); S15 uses
`Fetched`, `Window` and `RECONNECT`.

### S12B — Google Calendar: create, edit, delete, RSVP (provider sends invitations)
**Goal:** `google.rs` writes S10's draft.
- **Create:** `POST /calendars/{id}/events?sendUpdates=all`, with the recurrence from the preset
  (`remote::rrule`), guests, `guestsCanInviteOthers`, visibility, a popup reminder and the IANA
  zone. All-day ends are exclusive on the wire.
- **Update:**
  - "this": `PATCH /events/{instanceId}`.
  - "series": `PATCH /events/{seriesId}`. A time change is applied to the master as the shift
    between the instance's old and new start.
- **Delete:** the instance or the series, with `sendUpdates=all`.
- **RSVP:** GET the event, then PATCH the full attendee list with `self.responseStatus` changed
  and `If-Match` set to the etag.
- A typed video link goes in the location when that is empty, and otherwise on the description's
  first line (`remote::place_video_link`, shared with S13B and S14B).

**Depends on:** S12, S10 (the draft type and scope enum).
**Deploy delta:** none.
**Hotspots:** `calendar/remote.rs`.
**Edits:** `src-tauri/src/calendar/google.rs`, `src-tauri/src/calendar/remote.rs`, which gains:
- `Target { calendar_remote, remote_id, series_id, etag }`;
- `rrule(preset, start)` for the presets None, Daily, Weekdays, Weekly on a day, Monthly on a
  date and Yearly;
- `place_video_link`.

```
Read S10's draft and scope types (calendar/model.rs) and its validation, google.rs and remote.rs
(S12) and calendar-plan.md §4.4 and §4.6 first.
Spec:
- create(client, base, token, calendar_remote, &draft) -> Result<String /*new id*/>.
- update(…, &Target, &draft, scope); delete(…, &Target, scope);
  respond(…, &Target, response).
- 412 → Err("This event changed in Google Calendar. It was refreshed; try again.").
- Errors map as in S12. Each function ≤ 60 lines.
Tests first (fake server records each request):
- remote:
  - presets_become_rrules (Weekly on Thursday → "RRULE:FREQ=WEEKLY;BYDAY=TH")
  - a_video_link_goes_to_the_location_or_the_description
- google:
  - creating_sends_updates_to_guests_and_the_zone
  - an_all_day_end_is_exclusive_on_the_wire
  - editing_this_event_patches_the_instance
  - editing_the_series_moves_the_master_by_the_same_shift
  - deleting_the_series_deletes_the_master
  - an_rsvp_changes_only_my_response_and_keeps_the_other_guests
  - a_changed_event_is_not_overwritten
Rules: R-engine, R-security, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::google -q` → ok, ≥ 16 tests (S12's tests plus the new ones).
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::remote -q` → ok.
- `node scripts/check-engine.mjs` → exit 0.

**Done when:** the Verify is green.

### S13 — Microsoft Graph calendars: calendars and instances (read)
**Goal:** `calendar/graph_calendar.rs`. The name avoids `graph.rs`, the mail categories module,
which this step does not touch.
- **Calendars:** `/me/calendars` plus `/me/calendarGroups?$expand=calendars`, de-duplicated by id
  and paged through `@odata.nextLink`. Read-only is `!canEdit`. `hexColor` goes through
  `colour_index`.
- **Instances:** `/me/calendars/{id}/calendarView` over the window, with
  `Prefer: outlook.timezone="UTC"` and `$top=500`, paged through `@odata.nextLink`.
  - **A nextLink is followed only when it is `https://graph.microsoft.com/`. Any other host is an
    error, and the token is never sent there.**
- **Mapping:**
  - `dateTime` strings (7 decimal places, no Z) are read as UTC;
  - for `isAllDay`, the date part of start and end;
  - `originalStartTimeZone` is stored as the zone only when it is an IANA name (contains `/`);
    Windows names give None;
  - `showAs` free gives not busy, and `sensitivity` private or confidential gives private;
  - `isCancelled` events are dropped;
  - the organizer, `attendees[].status.response`, and `responseStatus` as my response;
  - `onlineMeeting.joinUrl` or `onlineMeetingUrl` (https only) as the video link;
  - `isReminderOn` with `reminderMinutesBeforeStart`;
  - an HTML body is kept as-is (`description_is_html`);
  - `seriesMasterId` gives `series_id`, the event id gives `remote_id` and `instance_key`, and
    `changeKey` gives the etag.
- **No skip marker:** `Fetched::Rows` always. Recorded as `Decision:`.

**Depends on:** S12 (`remote.rs`).
**Deploy delta:** none. The Entra permission was S11's delta.
**Hotspots:** `calendar/mod.rs`, `scripts/allowed-hosts.txt`.
**Edits:** `src-tauri/src/calendar/graph_calendar.rs` (new), `calendar/mod.rs` (one line),
`src-tauri/tests/fixtures/calendar/graph/*.json` (new), and `scripts/allowed-hosts.txt`, where the
`graph.microsoft.com` comment adds "calendars (/me/calendars, /me/calendarView)".

```
Read graph.rs (style, error wording), remote.rs and google.rs (S12), calendar-plan.md §4.4 and
§4.7 first. Base URL constant ME = "https://graph.microsoft.com/v1.0/me", passed as `base`.
Errors:
- 401, or 403 ErrorAccessDenied → RECONNECT;
- 429 / 503 → an error naming the status (the task's backoff waits);
- never the response body.
Record as Decision lines:
- whether /me/calendars already lists other groups' calendars;
- how all-day times come back with the UTC Prefer header (fixture to the documented shape; live
  check in S19).
Tests first:
- calendars_of_every_group_are_listed_once
- calendar_view_pages_through_next_links_on_graph_only (a nextLink to another host → error, and
  the fake sees no request there)
- times_come_in_utc_and_all_day_events_as_dates
- windows_zone_names_are_not_stored_as_iana
- my_response_and_attendees_map
- a_withdrawn_grant_asks_to_reconnect
- the_meeting_link_is_kept_only_over_https
- a_hostile_body_is_stored_as_html_untouched
- too_many_pages_keep_the_cache
Rules: R-engine, R-security, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::graph_calendar -q` → ok, ≥ 9 tests.
- `git diff calendar/main --stat -- src-tauri/src/graph.rs src-tauri/src/sync_loop.rs` → empty.
- `scripts/check-hosts.sh` → exit 0.
- `node scripts/check-engine.mjs` → exit 0.

**Done when:** the Verify is green and the Decision lines are recorded.

### S13B — Microsoft Graph calendars: create, edit, delete, RSVP
**Goal:**
- **Create:** `POST /me/calendars/{id}/events` with:
  - `start` / `end` `{dateTime, timeZone}`: the IANA zone, or `"UTC"` when Graph refuses IANA
    (S13B decides it against the documentation and records it as `Decision:`);
  - `isAllDay`;
  - `recurrence` as a `patternedRecurrence` from the presets;
  - attendees typed `required`;
  - `body` (text), `sensitivity`, `isReminderOn` with `reminderMinutesBeforeStart`;
  - a video link through `place_video_link`.
  Graph sends the invitations itself.
- **Update:** `PATCH /me/events/{id}`, the occurrence or its `seriesMasterId`.
- **Delete:** `DELETE /me/events/{id}`. Whether this notifies the guests is [Inferred]. If the
  documentation says it does not, use `POST /cancel` for an organizer with guests, and record it.
- **RSVP:** `POST /me/events/{id}/accept`, `tentativelyAccept` or `decline` with
  `{"sendResponse": true}`.

**Depends on:** S13, S12B.
**Deploy delta:** none.
**Edits:** `src-tauri/src/calendar/graph_calendar.rs`.

```
Read S13's file, remote.rs (Target, place_video_link) and S10's draft first.
Tests first:
- creating_sends_required_guests_and_the_zone
- presets_become_patterned_recurrence
- editing_this_or_the_series_targets_the_right_id
- deleting_a_meeting_notifies_the_guests
- an_rsvp_posts_the_matching_action_with_send_response
- an_all_day_event_is_written_as_midnight_dates
Rules: R-engine, R-security, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::graph_calendar -q` → ok, ≥ 15 tests.
- `node scripts/check-engine.mjs` → exit 0.

**Done when:** the Verify is green, with the two Decision lines recorded.

### S14 — CalDAV: discovery, calendars and instances (read), connect for password accounts (security-reviewer)
**Goal:**
- `quick-xml = "0.42"` becomes a direct dependency. That version is already in `Cargo.lock` and
  `THIRD-PARTY-NOTICES.md:294`. It is the only new crate in this change.
- **`calendar/dav_xml.rs`** parses a 207 multistatus into `(href, status, props by (namespace,
  local name))` with `NsReader`. Limits:
  - the body is at most 16 MiB before parsing;
  - a DOCTYPE is refused;
  - nesting is at most 32 deep;
  - at most 10 000 responses;
  - only XML's own and numeric entities are allowed; anything else is an error.
- **`calendar/caldav.rs`:**
  - **Client:** reqwest with `use_preconfigured_tls`, using a rustls config from
    `certificate::client_config(trusted)` (a new `pub(crate)` function in `certificate.rs`, with
    ALPN http/1.1).
    - The trusted certificate is the account's mail server's own, and only when the CalDAV host
      equals that server's host.
    - Basic auth goes with each request.
    - `https` is required, except for a loopback host (the same rule as `ServerSettings::check_security`).
    - The redirect policy follows only same-scheme, same-host redirects (at most 3).
    - An href that resolves to another origin is refused.
  - **Discovery:**
    - A typed server address is used as given.
    - Otherwise `https://<address domain>/.well-known/caldav` is asked **without credentials**:
      - a 3xx is followed only to that domain or a subdomain of it;
      - any other host gives the error "Your calendar server is at {host}. Type it in the server
        field to use it.";
      - a 401 or 207 means the well-known URL is the context.
    - Then, with credentials: `current-user-principal`, then `calendar-home-set`, then a Depth 1
      PROPFIND of the home. Only calendars whose `supported-calendar-component-set` includes
      VEVENT are kept.
    - Each calendar's props:
      - `displayname`;
      - Apple `calendar-color`, through `colour_index`;
      - `getctag`, or else `sync-token`, as the marker;
      - `current-user-privilege-set`: write or write-content means writable.
    - `OPTIONS` reads the `DAV:` header: `calendar-auto-schedule` with write access gives
      `can_invite`.
  - **Instances:** REPORT `calendar-query` with a time-range and `<C:calendar-data><C:expand/>`
    over the window.
    - Each object's calendar-data is parsed on its own with `ical::parse`. An object that fails is
      skipped and counted (CARRY-FORWARD from S2).
    - An object still carrying `RRULE` or `RDATE` means the server did not expand. Its repeating
      events are dropped, and the account status says "This calendar server does not expand
      repeating events; they are not shown."
    - `Time::Local` instances are skipped and counted. `Time::Utc` gives `start_utc`, and
      `Time::Date` gives dates.
    - `remote_id` is the href, `instance_key` is the href plus `#` plus the RECURRENCE-ID (UTC),
      and `series_id` is the UID when there is a RECURRENCE-ID.
    - No video link or reminder is read on CalDAV in v1 (`Decision:`; `ical::VEvent` cannot gain
      fields without editing S2's tests).
- **`calendar/connect.rs`:** the password-account branch now runs discovery with the account's
  IMAP or POP3 username and keyring password, lists the calendars as proof, and stores
  `source = caldav` and `server = <home URL>`.
- **`tests/caldav-server.sh`** starts Radicale on `127.0.0.1:5232`: it installs a pinned
  `radicale==<version>` (the version recorded as a `Decision:`), htpasswd plain user
  `sam@example.com` / `pass`, with a temporary storage folder.

**Depends on:** S2, S12 (`remote.rs`), S11B (`connect.rs`, the table).
**Deploy delta:** codified(`.github/workflows/ci.yml`, engine job: `pip install radicale==<version>` (the pinned one), run
`sh tests/caldav-server.sh`, and add `HANKOMAIL_TEST_CALDAV: 127.0.0.1:5232` to the env of the
`cargo test` step).
**Hotspots:** `Cargo.toml`, `Cargo.lock`, `calendar/mod.rs`, `calendar/connect.rs`.
**Edits:**
- `src-tauri/Cargo.toml` (one line), `src-tauri/Cargo.lock`
- `src-tauri/src/calendar/{caldav,dav_xml}.rs` (new), `calendar/mod.rs` (two lines),
  `calendar/connect.rs` (the password branch)
- `src-tauri/src/certificate.rs` (one new `pub(crate) fn client_config`; nothing else changes)
- `src-tauri/tests/fixtures/calendar/caldav/*.xml` (new), `src-tauri/tests/caldav_sync.rs` (new)
- `tests/caldav-server.sh` (new), `.github/workflows/ci.yml`

```
Read src-tauri/CLAUDE.md, AGENTS.md "Security and privacy", calendar-plan.md §4.1, §4.4, §4.6, §9;
certificate.rs (all); model.rs ServerSettings::check_security / is_on_this_computer; ical.rs (S2,
read only); remote.rs (S12); calendar/connect.rs (S11B); tests/mail-server.sh and
src-tauri/tests/imap_sync.rs (the skip-without-variable pattern) first. RFC 4791 §7.8, §9.6.5, RFC
6764 §5, RFC 6638 §2 for the details.

SECURITY (each is a review item):
- Never disable or bypass certificate checks. client_config builds exactly what tls() uses today.
- A trusted mail certificate is matched by its exact stored fingerprint, never as accept-any.
- The password is sent only over a connection whose certificate was accepted, and only to the
  address's domain (or its subdomains), the user's typed server, or loopback.
- The well-known probe carries no credentials.
- No cross-origin redirect or href.
- XML: the limits above. quick-xml must never resolve external entities.
- Errors name the host and the HTTP status, never a body or a password.

Tests first:
- dav_xml:
  - multistatus_reads_props_by_namespace
  - a_doctype_is_refused
  - oversized_deep_or_crowded_documents_are_refused
  - entities_beyond_xml_s_own_are_refused
- caldav (fake HTTP server; a self-signed TLS server built as in certificate.rs tests):
  - discovery_follows_well_known_to_the_calendar_home
  - the_well_known_probe_carries_no_password
  - a_redirect_to_another_domain_needs_the_typed_address
  - the_password_is_not_sent_past_a_refused_certificate (the TLS server sees no HTTP bytes)
  - a_trusted_mail_certificate_counts_only_for_the_mail_host
  - hrefs_on_another_host_are_refused
  - plain_http_only_to_this_computer
  - calendars_read_name_colour_marker_write_access_and_scheduling
  - expanded_instances_become_utc_rows
  - a_server_that_does_not_expand_keeps_single_events_and_says_so
  - one_unreadable_event_is_skipped_and_counted
- src-tauri/tests/caldav_sync.rs (skipped without HANKOMAIL_TEST_CALDAV):
  - discovers_and_reads_a_real_calendar_server (seeds one single and one weekly event by a raw PUT
    in the test, then lists calendars and expanded instances over a window)
Then: python3 scripts/third-party.py, and confirm THIRD-PARTY-NOTICES.md is unchanged
(quick-xml 0.42.0 is already listed).
Rules: R-engine, R-security, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::dav_xml -q` → ok, ≥ 4 tests.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::caldav -q` → ok, ≥ 11 tests.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib certificate -q` → ok, existing tests
  unchanged.
- `git diff calendar/main -- src-tauri/src/certificate.rs | grep -c '^-[^-]'` → `0`.
- CalDAV against Radicale (the new Commands row) → `test result: ok` with 1 passed (not
  skipped).
- `git diff calendar/main -- src-tauri/Cargo.toml | grep -c '^+[a-z]'` → `1` (quick-xml).
- `git diff calendar/main --stat -- THIRD-PARTY-NOTICES.md` → empty.
- `scripts/check-hosts.sh` → exit 0 (no new host literal; the user's server is data).
- `node scripts/check-engine.mjs` → exit 0.
- Review: `security-reviewer` on every SECURITY item.

**Done when:** the Verify is green, the CI delta is in the PR and in `DEPLOY_DELTAS.md`, and the
security review is recorded.

### S14B — CalDAV: create, edit, delete, RSVP without losing what the server holds (security-reviewer)
**Goal:** writes to CalDAV that never drop data. Expanded instances are not the stored objects,
so an edit GETs the original resource (its href and `ETag`) and **patches** it: only the lines the
draft changes are replaced, and every other line is kept verbatim (VTIMEZONE, VALARM, RRULE,
EXDATE, X- properties, CATEGORIES, other overrides).
- **Create:** `PUT <calendar>/<uuid>.ics` with `If-None-Match: *`. The body is `ical::write` with
  UTC times and the preset RRULE (`remote::rrule`, without its `RRULE:` prefix). The ORGANIZER is
  the account address when there are guests. The video link goes through `place_video_link`.
- **Update "this" on a repeating event:**
  - add or replace an override VEVENT with `RECURRENCE-ID` (UTC, or `VALUE=DATE` for all-day),
    copied from the master and then changed;
  - **Update "series":** patch the master. A time change becomes a shift of DTSTART and DTEND.
  - **Single event:** patch it.
- **Delete:**
  - "this": add `EXDATE` (UTC, or `VALUE=DATE`) to the master;
  - "series" or a single event: `DELETE` with `If-Match`.
- **RSVP:** set `PARTSTAT` on the `ATTENDEE` whose address is the account's (mailto,
  case-insensitive), drop `RSVP=TRUE`, and PUT with `If-Match`. A scheduling server sends the
  reply.
- **Guests:** a draft with guests on a calendar without `can_invite` is refused with "This
  calendar server does not send invitations, so guests cannot be added here."
- **412:** "This event changed on the server. It was refreshed; try again."

**Depends on:** S14, S12B.
**Deploy delta:** none.
**Edits:**
- `src-tauri/src/calendar/caldav_write.rs` (new: patch and the four writes)
- `src-tauri/src/calendar/mod.rs` (one line)
- `src-tauri/src/ical.rs`: `fold` (line 386) and the escape helper become `pub(crate)`; their
  bodies are unchanged.
- `src-tauri/tests/caldav_sync.rs` (new tests appended)

```
Read caldav.rs and dav_xml.rs (S14), ical.rs (S2), remote.rs (S12B helpers) and S10's draft first.
Spec:
- patch works on unfolded content lines inside the VEVENT that has the target UID (and
  RECURRENCE-ID), and re-folds only the lines it writes.
- It never rewrites a whole object through ical::write.
- Each function ≤ 60 lines.
SECURITY:
- Same client rules as S14.
- Writes go only to hrefs under the stored `server` origin; a PUT or DELETE never follows a
  redirect.
- The body PUT is built from the server's own text plus escaped values. A user value containing
  CR or LF cannot inject a property: test it.
Tests first:
- caldav_write:
  - patching_keeps_every_line_it_does_not_change
  - a_value_with_a_newline_cannot_add_a_property
  - editing_one_instance_adds_an_override
  - editing_the_series_shifts_the_master
  - deleting_one_instance_adds_an_exdate
  - deleting_the_series_deletes_the_resource_with_if_match
  - an_rsvp_changes_only_my_partstat
  - a_changed_event_on_the_server_is_not_overwritten
  - guests_are_refused_without_scheduling
  - new_events_are_written_in_utc_with_the_preset_rrule
- caldav_sync.rs:
  - radicale_create_edit_delete_and_rsvp
Rules: R-engine, R-security, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::caldav_write -q` → ok, ≥ 10 tests.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib ical -q` → ok, S2's tests unchanged.
- CalDAV against Radicale → ok, 2 passed.
- `node scripts/check-engine.mjs` → exit 0.
- Review: `security-reviewer` (injection, If-Match, data preservation).

**Done when:** the Verify is green and the review is recorded.

### S15 — Calendar task per account, refresh, status and events
**Goal:**
- `calendar/sync.rs` (no `tauri`) refreshes one account:
  - read the `calendar_accounts` row and get the token or password (`calendar_secret`, or the
    keyring password for CalDAV);
  - list the calendars and `upsert_calendars`;
  - per calendar, skip when the marker is unchanged; otherwise fetch the window and call
    `replace_window`, then store the marker (`set_change_marker`);
  - prune instances that end before the window (`prune_before`);
  - say whether anything changed.
  - On a 401 only the `runtime.tokens` entry is dropped (never `state.tokens`), and the round is
    retried once.
  - `CALENDAR_NOT_GRANTED` from `calendar_secret` (S11B maps a calendar `invalid_grant` to it, R-21)
    sets `reconnect`.
  - A partial fetch is an error, and the cache is kept.
- `calendar/task.rs` (`tauri` allowed; added to `src-tauri/CLAUDE.md`):
  - one task per account with a row, started by `app.rs` at startup and by `connect_calendar`;
  - it refreshes at once, then every 10 minutes, on a wake, and on a network change
    (`network::next_change`);
  - after N failures in a row it waits `RETRY_DELAYS[min(N−1, 3)]`, re-implemented without
    editing `sync_loop.rs`;
  - it ends when the account or its row is gone, and clears its Runtime token.
- Status is stored by `set_calendar_sync`: last synced, error, and `reconnect` for `RECONNECT`
  errors.
- Events `calendar-changed` (account id) and `calendar-status` (`CalendarAccount`) are added in
  `events.rs` and pinned in `events.txt`.
- `refresh_calendars(account_id: Option<i64>)` wakes one task or all.
- `calendar_status` returns the stored status.
- Mail is untouched.

**Depends on:** S12, S13, S14.
**Deploy delta:** none.
**Hotspots:** `calendar/mod.rs`, `calendar/connect.rs`, `commands/calendar.rs`, `events.rs`,
`app.rs`, `db/mod.rs`, `lib.rs`, `tests/contract/{commands,events}.txt`, `generated.ts`.
**Edits:**
- `src-tauri/src/calendar/{sync,task}.rs` (new); `calendar/mod.rs`:
  - two lines;
  - `Runtime` gains `wakers: Mutex<HashMap<i64, Arc<Notify>>>`;
  - `enum Source { Google, Microsoft, CalDav(caldav::Dav) }` dispatching `calendars` and
    `instances` (an enum, not a trait).
- `src-tauri/src/calendar/connect.rs` (spawn the task after a successful connect; disconnect wakes
  it so it ends)
- `src-tauri/src/db/calendar.rs`: `account_calendars(conn, account) -> Vec<(id, remote_id, marker)>`,
  `set_change_marker`, `prune_before`.
  `src-tauri/src/db/calendar_accounts.rs`: `set_calendar_sync`. Also `src-tauri/src/db/mod.rs`.
- `src-tauri/src/events.rs` (two methods), `src-tauri/tests/contract/events.txt` (+2)
- `src-tauri/src/commands/calendar.rs` (`refresh_calendars`), `lib.rs` (one handler line),
  `tests/contract/commands.txt` (+1), `generated.ts`
- `src-tauri/src/app.rs` (`start_background_tasks`, `app.rs:268-283`: spawn a calendar task per
  row)
- `src-tauri/CLAUDE.md`, "Where things are" and the `tauri` list: `calendar/` holds the provider
  clients, one file each; the task is `calendar/task.rs`, and `tauri` is allowed there.

```
Read sync_loop.rs (READ ONLY — mirror its loop, backoff and removal checks), network.rs, app.rs,
events.rs, remote.rs, google.rs, graph_calendar.rs, caldav.rs, connect.rs, db/calendar.rs and the
CARRY-FORWARD from S1 (midnight windows, prune, change_marker) first.
Spec:
- Functions ≤ 60 lines, commands ≤ 25.
- A calendar error is always stored in the status and sent as calendar-status, never only
  eprintln! (plan §4.7).
- Hidden calendars are refreshed too.
- No AppState field is added.
Tests first:
- calendar::sync (Source::Google against a fake server with an injectable base, and
  Source::CalDav against the S14 fake):
  - an_unchanged_marker_leaves_the_calendar_untouched
  - a_refresh_replaces_the_window_and_stores_the_marker
  - instances_that_ended_before_the_window_are_pruned
  - a_failed_fetch_keeps_the_cache_and_the_old_marker
  - an_expired_token_is_renewed_once
  - a_lost_grant_sets_reconnect
  - cached_events_are_listed_without_a_network (list_events after a failed round)
  - a_calendar_failure_leaves_the_mail_task_alone (state.wakers, state.retries and state.tokens
    unchanged after a failed round)
- calendar::task:
  - the_retry_waits_match_the_mail_loop
- events.rs: the new names appear in events.txt (contract test).
Rules: R-engine, R-contract, R-security, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::sync -q` → ok, ≥ 8 tests.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::task -q` → ok.
- `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q` → ok;
  `git diff calendar/main -- src-tauri/tests/contract/events.txt | grep -c '^+[a-z]'` → `2`.
- `pnpm gen:types:check` → exit 0.
- `git diff calendar/main --stat -- src-tauri/src/sync_loop.rs src-tauri/src/graph.rs src-tauri/src/signin.rs src-tauri/src/commands/accounts.rs` → empty.
- `node scripts/check-engine.mjs` → exit 0.
- Full verify → exit 0.

**Done when:** the Verify is green.

### S15B — Writes go to the provider, then the cache
**Goal:**
- `create_event`, `update_event`, `delete_event` (S10) and `respond_to_event` (S9) call the
  provider through `calendar/write.rs`. Then that calendar's window is refreshed at once, and
  `calendar-changed` is sent.
- For an account whose Calendar is switched on:
  - a read-only calendar is refused;
  - CalDAV guests need `can_invite`;
  - offline, a write fails with "You're offline. Nothing was changed.", and nothing is queued
    (plan §4.7).
- For an account with no `calendar_accounts` row, S9's and S10's documented behaviour stays as it
  was, so their tests stay true.
- A new `db::event_target(id) -> (account_id, source, Target, read_only, can_invite)`.

**Depends on:** S15, S12B, S13B, S14B (and S9, S10, the commands it completes).
**Deploy delta:** none.
**Hotspots:** `commands/calendar.rs`, `calendar/mod.rs`, `db/mod.rs`.
**Edits:** `src-tauri/src/calendar/write.rs` (new), `calendar/mod.rs` (one line),
`src-tauri/src/commands/calendar.rs` (the four command bodies call write; ≤ 25 lines each),
`src-tauri/src/db/calendar.rs` (`event_target`), `db/mod.rs`.

```
Read S9's and S10's commands and their doc comments (the "S15 sends it" contract), sync.rs and
task.rs (S15), and the three providers' write functions first. Replace the doc comments' contract
lines with the final behaviour. Do not edit any existing test: confirm S9's and S10's tests still
pass unchanged.
Tests first, in calendar::write:
- a_write_goes_to_the_provider_then_refreshes_that_calendar
- a_read_only_calendar_is_refused_before_any_request
- caldav_guests_need_a_scheduling_server
- offline_writes_fail_and_queue_nothing
- an_rsvp_on_a_connected_account_reaches_the_provider_first
- an_account_without_calendar_keeps_the_documented_behaviour
Rules: R-engine, R-contract, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar -q` → ok. This includes every
  earlier calendar test, unchanged.
- `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q` → ok; `git diff calendar/main -- src-tauri/tests/contract/` → empty (no contract change).
- `node scripts/check-engine.mjs` → exit 0.
- Full verify → exit 0.

**Done when:** the Verify is green.

### S16 — The interface for connecting, status and live updates
**Goal:**
- **`CalendarApi` gains:**
  - `calendarStatus()`;
  - `connectCalendar(accountId, server | null, requestId)`, cancelled with the existing
    `oauthCancelSignIn`;
  - `disconnectCalendar(accountId)`;
  - `refreshCalendars(accountId | null)`;
  - `onCalendarChanged` and `onCalendarStatus`.
  They are implemented in `tauri.ts` (`subscribe("calendar-changed" | "calendar-status")`) and in
  the sample backend.
- If `CalendarApi` is still in `api.ts` (246 of 250 lines), move it first to
  `src/backend/calendarApi.ts`, imported by `api.ts`.
- **Settings → Accounts:** each account gets a "Calendar" switch.
  - Google and Outlook: switching it on says "Your browser opens to allow calendar access",
    then shows "Waiting for the browser…" with Cancel.
  - IMAP and POP3: an optional "Calendar server" field and the hint "iCloud, Fastmail and others
    need an app password: use it as this account's password."
  - Switching it off asks first: "Remove this account's calendars from HankoMail? Nothing changes
    on the server."
- **Calendar empty state** (no account connected): "Connect calendar" for each account.
- **`CalendarNav`'s sync status:** the last sync time, the error, and "Reconnect calendar" when
  `reconnect` is set. The toolbar's Refresh and the error banner's Retry call
  `refreshCalendars`.
- The store re-reads calendars and the visible range on `calendar-changed`.

**Depends on:** S15, S10.
**Deploy delta:** none.
**Hotspots:** `src/backend/api.ts`, `tauri.ts`, `sample/index.ts`, `src/app/screens.ts`.
**Edits:**
- `src/backend/{api,tauri}.ts`, `src/backend/calendarApi.ts` (if moved),
  `src/backend/sample/calendar.ts`
- `src/state/calendar.ts`
- `src/features/settings/{AccountList,Accounts}.tsx`, `src/features/settings/CalendarSwitch.tsx`
  (new)
- `src/features/calendar/{CalendarNav,CalendarEmpty,CalendarToolbar}.tsx`
- `src/app/screens.ts` (`calendar-empty`, `calendar-reconnect`, `settings-calendar-connect`)
- `tests/ui/calendar-connect.spec.ts` (new)

```
Read AGENTS.md "Interface rules", src/backend/{api,tauri}.ts, sample/calendar.ts, the account
sign-in dialog (how oauthSignIn and oauthCancelSignIn are used, and the request id),
src/features/settings/{Accounts,AccountList}.tsx, S5–S10's calendar files, and
src/patterns/{Banner,EmptyState} first. No Figma frame exists for these states: reuse the Settings
row, Switch and Banner patterns so they look like the app's own.
Tests first, in tests/ui/calendar-connect.spec.ts (both tz projects):
- switching Calendar on for a Gmail account waits for the browser and then shows it connected
- cancelling the browser wait leaves Calendar off
- an IMAP account offers an optional server address and the app-password hint
- switching Calendar off asks first and removes that account's calendars from the sidebar
- a lost grant shows Reconnect calendar in the sidebar and in Settings
- the calendar's empty state offers Connect calendar for each account
- Refresh in the toolbar asks for new events
- a calendar-changed event refreshes the open week
Rules: R-layers, R-backend, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `pnpm typecheck && pnpm test` → exit 0.
- `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0 (`api.ts` ≤ 250 lines).
- `HANKOMAIL_UI_PORT=$UI_PORT npx playwright test tests/ui/calendar-connect.spec.ts --trace off`
  → all passed in both projects.
- `HANKOMAIL_UI_PORT=$UI_PORT npx playwright test --trace off` → the full UI suite is green.
- Reviewer screenshots of `?screen=calendar-empty`, `?screen=calendar-reconnect` and
  `?screen=settings-calendar-connect`, in light and dark.

**Done when:** the Verify is green and the screenshots are recorded.

### S17 — Desktop reminders
**Goal:**
- `calendar/reminders.rs` (pure) picks the reminders that are due from the cache:
  - timed events: start − `reminder_minutes`;
  - all-day events: local midnight of `start_date` (chrono `Local`) − minutes.
- Rules:
  - at most once per instance per run, keyed `(calendar_id, instance_key, start)`, so a moved
    event reminds again;
  - none for declined or cancelled events, hidden calendars, or accounts with reminders off;
  - one missed while the app was closed or asleep (more than 60 s late) is dropped.
- A single reminder task in `calendar/task.rs` sleeps until the next one is due (at most 15
  minutes) and also wakes on `calendar-changed`.
- The notice goes through a new `Events::calendar_reminder` (`events.rs`, where the notification
  plugin already lives):
  - the title is the event's, or "Event" when `notify_details` is off;
  - the body is "Starts in N minutes", plus " · video call" when the event has a link.
  `notify_details` is read through a new `settings.rs` reader. No new setting key: the on/off
  switch is the `reminders` column (S11B).
- New command `set_calendar_reminders(account_id, on)`.
- Settings → Notifications gains a "Calendar reminders" card with one switch per account whose
  Calendar is on.

**Depends on:** S15, S11B.
**Deploy delta:** none.
**Hotspots:** `commands/calendar.rs`, `events.rs`, `calendar/mod.rs`, `lib.rs`, `commands.txt`,
`generated.ts`, `api.ts`, `tauri.ts`, `sample/calendar.ts`.
**Edits:**
- `src-tauri/src/calendar/reminders.rs` (new), `calendar/task.rs` (the reminder task),
  `calendar/mod.rs` (a line, and `Runtime.reminders_wake: Notify`)
- `src-tauri/src/events.rs` (one method), `src-tauri/src/settings.rs` (a `notify_details_on`
  reader; key and constant already exist), `src-tauri/src/db/calendar_accounts.rs`
  (`set_calendar_reminders`), `src-tauri/src/app.rs` (spawn the reminder task)
- `src-tauri/src/commands/calendar.rs`, `lib.rs`, `tests/contract/commands.txt` (+1),
  `generated.ts`
- `src/backend/{calendarApi or api,tauri}.ts`, `src/backend/sample/calendar.ts`,
  `src/state/calendar.ts`, `src/features/settings/Notifications.tsx`
- `tests/ui/calendar-reminders.spec.ts` (new)

```
Read calendar-plan.md §4.11, events.rs (new_mail's notification), settings.rs (readers and the
settings tests — READ ONLY; do not add a key), task.rs (S15) and Notifications.tsx first.
Tests first:
- calendar::reminders (injected now):
  - a_reminder_fires_once_per_instance
  - a_moved_event_reminds_again_at_its_new_time
  - none_for_declined_or_cancelled_events
  - none_when_switched_off_for_the_account
  - none_for_hidden_calendars
  - all_day_reminders_count_from_local_midnight
  - missed_reminders_are_dropped
  - details_off_hides_the_title
- tests/ui/calendar-reminders.spec.ts:
  - each connected account has a reminders switch that calls setCalendarReminders
  - an account without Calendar has none
Rules: R-engine, R-contract, R-layers, R-backend, R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib calendar::reminders -q` → ok, ≥ 8 tests.
- `cargo test --manifest-path src-tauri/Cargo.toml --lib settings -q` → ok, existing tests
  unchanged.
- `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q` → ok;
  `git diff calendar/main -- src-tauri/tests/contract/settings.txt` → empty.
- `pnpm gen:types:check`, `pnpm typecheck && pnpm test`,
  `node scripts/check-ui.mjs && node scripts/unused-exports.mjs` → exit 0.
- `HANKOMAIL_UI_PORT=$UI_PORT npx playwright test tests/ui/calendar-reminders.spec.ts --trace off`
  → passed.
- `node scripts/check-engine.mjs` → exit 0.

**Done when:** the Verify is green, with a `Decision:` line on notification action buttons
(dropped in v1).

---

# Phase 4 — Docs and privacy (wording "go": the adviser, per R-1)

### S18 — Privacy pages, website, setup docs and notices — STOP for the wording "go"
**Goal:**
- **PRIVACY.md**, "Every network request" table: three rows, each "only for accounts where you
  switched Calendar on":
  - "Google Calendar": Google (`www.googleapis.com/calendar/v3`);
  - "Outlook calendars": Microsoft Graph (`/me/calendars`, `/me/calendarView`);
  - "Your calendar server (CalDAV)": the server your mail domain names, or the one you typed.
- **Google section:**
  - replace "It requests no access to your contacts, calendar, …" (`PRIVACY.md:35`) with the two
    calendar scopes, named in full, and what they read and write;
  - add calendar uses (show, create, edit, answer, remind) and storage;
  - switching Calendar off, or a later mail re-sign-in, keeps or drops the grant at Google as
    stated; how to withdraw it.
- **Microsoft section** (`PRIVACY.md:87`):
  - name `IMAP.AccessAsUser.All`, `SMTP.Send` and `Calendars.ReadWrite`;
  - "Graph is used only for categories" becomes "for categories and, if you switch Calendar on,
    calendars".
- **"Where your data lives"** gains calendars and events. "Calendar data never goes to the model
  server" is added to the AI section.
- **The same in `docs/privacy.html`** (lines 71-72, 88, 90, 108), a calendar section in
  `docs/index.html`, `docs/oauth-setup.md` (Calendar API, both scopes, `Calendars.ReadWrite`, and
  the verification note at 101-104 and 120-122) and the README.
- **AGENTS.md** gains the two sentences of plan §8: calendar data never goes to the AI model
  server, and `HANKOMAIL_TEST_CALDAV` for the CalDAV tests.
- **docs/development.md** gains Radicale.
- **Remove S11's `#[ignore]`** (Deferred removals). Every `allowed-hosts.txt` comment that names
  "S18 row" names a row that now exists.

The driver STOPS before merging and shows the rendered wording diff for the "go".
**Depends on:** S11, S11B, S14, S15B, S16, S17.
**Deploy delta:** manual(publish the website from `docs/`; point the Google verification form and
the consent screen's privacy link at the updated page).
**Hotspots:** `PRIVACY.md`, `docs/privacy.html`, `scripts/allowed-hosts.txt`.
**Edits:** `PRIVACY.md`, `docs/{privacy,index}.html`, `docs/oauth-setup.md`,
`docs/development.md`, `README.md`, `AGENTS.md`, `src-tauri/src/oauth/calendar.rs` (remove the
`#[ignore]` line only), `scripts/allowed-hosts.txt` (comments only).
THIRD-PARTY-NOTICES.md is unchanged, because quick-xml 0.42.0 is already listed.

```
Read PRIVACY.md, docs/privacy.html, docs/index.html, docs/oauth-setup.md, the S11 test and
scripts/allowed-hosts.txt first. Keep the pages' plain, short wording; the Google section must
still satisfy the Limited Use statement. Name exactly the scopes in config.rs — no more, no fewer.
Do not change any code other than the one #[ignore] line.
Rules: R-security (every connection listed), R-tests, R-style. Run the Verify block.
```

**Verify:**
- `cargo test --manifest-path src-tauri/Cargo.toml --lib oauth -q` → ok, 0 ignored.
- `grep -c 'un-ignored by S18' src-tauri/src/oauth/calendar.rs` → `0`.
- `scripts/check-hosts.sh` → exit 0.
- `grep -c 'calendar' PRIVACY.md` → ≥ 1, and the reviewer confirms that each `allowed-hosts.txt`
  comment row exists in PRIVACY.md's table and that `PRIVACY.md:35` no longer denies calendar
  access.
- `scripts/check.sh` → `check: ok`.
- The written wording "go" (adviser per R-1) is in the log.

**Done when:** the Verify is green, the "go" is recorded, and the website delta is in
`DEPLOY_DELTAS.md`.

# Phase 5 — Live validation (HUMAN sign-off)

### S19 — Live accounts checklist — STOP; no code
**Goal:** with real accounts the human owns:
- a Google account, after S11's console delta (as a test user until verification);
- an Outlook account, both personal and work or school if available;
- Fastmail or iCloud over CalDAV, with an app password;
- a self-hosted Radicale.

Run the checklist on each, and record the result per line in `calendar-plan.md`:
- connect; the consent screen names only the calendar permissions; mail keeps syncing during and
  after;
- connecting to the wrong account in the browser is refused, and mail is unaffected;
- calendars and holidays are shown; holiday calendars are read-only;
- create, edit and delete, both "this event" and "series";
- invite a second address and see the invitation arrive;
- RSVP from the second address and see it reflected;
- RSVP here and see the organizer get it;
- a CalDAV server without scheduling disables guests with its note;
- offline reading after quitting and restarting without a network;
- a reminder notification, with notify_details on and off;
- "Reconnect calendar" after withdrawing access at the provider;
- a Google mail re-sign-in drops the calendar grant (risk k), and Reconnect restores it;
- disconnect removes the calendars here and changes nothing on the server;
- removing the account deletes its calendar data and cancels the Google token;
- the mail of each account is unaffected;
- mail keeps syncing during a calendar 401 or Reconnect state.

The [Inferred] items are confirmed or changed, each as a `Decision:` line:
- Google 304;
- Graph calendar groups, all-day UTC and IANA zones, and delete notifications;
- Radicale and the second server's `expand`.

**Depends on:** all.
**Deploy delta:** manual(submit the Google verification update; the release decision).
**Verify:** every checklist line is recorded with its result and every [Inferred] item is resolved.
There is a written go/no-go. Then the human opens the PR from `calendar/main` to `main`.

---

## Notes on "standalone and verifiable"

- P1 and P2 never touch the network or the mail path. Each is verified by unit tests, the contract
  snapshots and Playwright against the sample backend.
- Engine commands added before their provider exists (S9, S10) return a clear error that is
  documented as their contract until S15. This is not a stub: the Verify asserts the error.
- If a Verify fails, stop and fix it in that step. Never stack the next step on red.
