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
- **S11–S19 are stubs.** Their inputs depend on code that S1–S4 create. Before the first of them
  is dispatched, the driver runs the **P3 expansion gate**: a fresh planner rewrites each stub
  into a full step against the code on `calendar/main`. The human reads the diff, and it is
  committed as `plan: expand P3`.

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
  - src-tauri/src/commands/calendar.rs     # S4, S9, S10, S11, S15 — engine and interface lanes both touch it
  - src-tauri/src/calendar/mod.rs         # S12, S13, S14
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
P3  (engine lane, stubs) {S1,S4}→S11 ; {S1,S11}→S12 ; {S1,S11}→S13 ; {S1,S2}→S14
                         {S12,S13,S14,S10}→S15 ; {S15,S10}→S16 ; S15→S17
P4  {S11,S14,S16}→S18  (HUMAN sign-off on wording)
P5  all→S19            (HUMAN sign-off: live accounts)
```

Parallel batches:
- S1, S2 and S3 run together.
- After S4, the interface lane (S5…S10) runs beside the engine lane (S11…S15).
- S12, S13 and S14 run together. Their files are disjoint except `calendar/mod.rs`: the first of
  them to merge creates it with the shared remote-row conversion, and the others add their `mod`
  line at rebase. It is on the hotspot list, so their merges are serialized. The P3 expansion
  states this in each of the three prompts.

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
- `tests/ui/calendar-shell.spec.ts` (new)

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
- Day view's header summary, e.g. "5 events · 3 hours 30 minutes busy".

Clicking empty time does nothing yet (S10). Clicking a block selects it, with the selected style
of frame 35.
**Depends on:** S6.
**Deploy delta:** none.
**Edits:**
- `src/features/calendar/{WeekView,DayView,TimeGrid,AllDayRow,NowLine}.tsx` (new),
  `src/features/calendar/CalendarView.tsx`
- `src/patterns/EventBlock.tsx` (new)
- `src/app/screens.ts`, `tests/ui/calendar-week-day.spec.ts` (new)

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
- `src/state/calendar.ts`, `src/backend/api.ts`, `src/backend/sample/calendar.ts`,
  `src/backend/tauri.ts`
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

# Phase 3 — Providers (STUBS — expand at the P3 expansion gate, after S4 passes)

Every P3 stub names its Verify's source. The expanded step must have exact commands, as above.
Fakes are local HTTP servers in test code serving recorded-shape JSON or XML with made-up data,
like the existing token tests in `oauth/mod.rs`.

### S11 — Calendar consent and scopes (STUB) — high blast radius: plan reviewed by the adviser
**Goal:**
- `connect_calendar(account_id)` runs the separate consent of plan §4.2 for Google and Microsoft,
  stores `AccountSettings.calendar = true`, and gets a calendar access token for each.
- `disconnect_calendar` clears the flag and deletes the account's calendar rows. It does not
  revoke the Google token, because mail uses it too.
- CalDAV accounts only set the flag after discovery succeeds (discovery is S14; here it is an
  error "CalDAV comes in S14" behind the same command). On expansion, this becomes a dependency
  on S14.
- New constants `GOOGLE_CALENDAR_SCOPE` and `MICROSOFT_CALENDAR_SCOPE` are pinned by new tests,
  after their names are checked against the current Google and Microsoft documentation.
- A test reads `PRIVACY.md` and `docs/privacy.html` and fails unless every scope constant in
  `config.rs` is named in both. It is expected to fail until S18, so it is added `#[ignore]`d with
  the reason "un-ignored by S18". The tripwire is `grep -c 'ignore = "un-ignored by S18"'` = 1.
**Depends on:** S1, S4 (S4 creates `commands/calendar.rs`).
**Deploy delta:**
- manual(Google Cloud: enable the Calendar API; add both scopes to the OAuth consent screen;
  update the verification submission from PR mhosseinab/hanko-mail#4);
- manual(Microsoft Entra: add the delegated `Calendars.ReadWrite` permission to the app
  registration).
**Edits (expected):**
- `oauth/config.rs` (new constants and a calendar consent config), `oauth/flow.rs`,
  `oauth/tokens.rs` (a new `calendar_token`), `oauth/mod.rs` (new tests only, appended)
- `sessions.rs`, `state.rs` (calendar token cache), `model.rs` (`AccountSettings.calendar`)
- `commands/calendar.rs`, `lib.rs`, `tests/contract/commands.txt`, `generated.ts`
**Verify source:**
- `cargo test --lib oauth` → the existing tests are unchanged and green, and the new ones are
  green;
- "Mail scope tests untouched" → `0`;
- the contract test;
- `security-reviewer`.

### S12 — Google Calendar client (STUB)
**Goal:** `calendar/google.rs` lists calendars (calendarList, holidays included, read-only when
`accessRole` is reader), reads instances in the window (`singleEvents=true`, paged), and
creates, patches and deletes events (`sendUpdates=all`, recurrence from the presets, series edits
through `recurringEventId`). It also does RSVP by patching the user's attendee, and maps colours to
the 6 tokens by hue. It creates `calendar/mod.rs` with the shared remote-row conversion into S1's
rows. Descriptions are kept as HTML, marked `description_is_html`.
**Depends on:** S1, S11.
**Deploy delta:** none.
**Edits (expected):** `src-tauri/src/calendar/{mod,google}.rs`, `lib.rs` (one `mod` line),
`scripts/allowed-hosts.txt` (`www.googleapis.com`, with the S18 row noted).
**Verify source:** `cargo test --lib calendar::google` against a local fake covering paging, a
410 for an expired page token, a 403 for a missing scope that maps to "Reconnect calendar", and a
hostile description stored as-is (sanitised only at display); `check-hosts`.

### S13 — Microsoft Graph calendar client (STUB)
**Goal:** `calendar/graph.rs` covers:
- `/me/calendars`, including the calendars of calendar groups;
- `/me/calendarView` over the window, with `Prefer: outlook.timezone="UTC"` and paging through
  `@odata.nextLink`;
- create, update and delete; "this" or "series" through `seriesMasterId`;
- `accept`, `tentativelyAccept` and `decline` for RSVP;
- whether IANA zone names are accepted on write. The result is recorded as a `Decision:`.
**Depends on:** S1, S11.
**Deploy delta:** none.
**Edits (expected):** `src-tauri/src/calendar/graph.rs`, `calendar/mod.rs` (one line, hotspot).
**Verify source:** `cargo test --lib calendar::graph` against a fake.

### S14 — CalDAV client (STUB)
**Goal:**
- `calendar/caldav.rs` and `calendar/dav_xml.rs`, with `quick-xml` as a direct dependency, do:
  - discovery: `/.well-known/caldav` on the address's domain, then `current-user-principal`, then
    `calendar-home-set`, or the URL the user typed;
  - PROPFIND for calendars (displayname, calendar-color, getctag, sync-token,
    `supported-calendar-component-set`, `current-user-privilege-set` for read-only, and schedule
    support);
  - REPORT `calendar-query` with `<C:expand>` over the window;
  - PUT and DELETE with `If-Match`; RSVP by PUT of the user's ATTENDEE PARTSTAT.
- TLS goes through `certificate.rs`. The password is sent only after the certificate is accepted.
  A redirect is followed only on the same host. Basic auth works over HTTPS only.
- `tests/caldav-server.sh` starts Radicale for the engine tests.
- CI installs Radicale and sets `HANKOMAIL_TEST_CALDAV`.
**Depends on:** S1, S2.
**Deploy delta:** codified(`.github/workflows/ci.yml`: install Radicale, start
`tests/caldav-server.sh`, set `HANKOMAIL_TEST_CALDAV`).
**Edits (expected):** `src-tauri/src/calendar/{caldav,dav_xml}.rs`, `calendar/mod.rs` (one
line), `Cargo.toml`/`Cargo.lock`, `tests/caldav-server.sh`, `src-tauri/tests/caldav_sync.rs`,
`.github/workflows/ci.yml`, `THIRD-PARTY-NOTICES.md` (`quick-xml`).
**Verify source:**
- `cargo test --lib calendar::caldav` with XML fixtures;
- `HANKOMAIL_TEST_CALDAV=127.0.0.1:<port> cargo test --test caldav_sync` against Radicale: create,
  list, edit, delete, a server without `expand` reported as unsupported, and a certificate refused
  before any `Authorization` header is sent.

### S15 — Calendar task, writes and status (STUB)
**Goal:**
- `calendar_loop.rs` starts a task per account with `calendar: true`, from `app.rs` and after
  `connect_calendar`. It does the full window refresh of plan §4.7 and skips calendars by change
  marker, using the mail loop's backoff.
- The write commands of S9 and S10 now call the provider, then refresh that calendar.
- `refresh_calendars` starts a refresh now, from the toolbar's "Refresh" item and from "Retry".
- `calendar_status` returns, per account, the last sync time and the error. A lost grant gives
  "Reconnect calendar".
- The events `calendar-changed` and `calendar-status` are added through `events.rs` and pinned in
  `events.txt`.
- Mail sync is untouched: an integration test shows that a calendar error does not delay the next
  mail poll.
**Depends on:** S12, S13, S14, S10 (S10 last edited `commands/calendar.rs`).
**Deploy delta:** none.
**Edits (expected):** `src-tauri/src/calendar_loop.rs`, `calendar/mod.rs`, `commands/calendar.rs`,
`events.rs`, `app.rs`, `state.rs`, `lib.rs`, `tests/contract/events.txt`, `generated.ts`,
`src-tauri/CLAUDE.md` (where things are; `tauri` allowed in `calendar_loop.rs`).
**Verify source:** the contract test; `cargo test --lib calendar_loop`; the full engine suite.

### S16 — The Tauri backend for calendar writes, events and the connect flow in Settings (STUB)
**Goal:**
- `tauri.ts` subscribes to `calendar-changed` and `calendar-status`; the store refreshes.
- Settings → Accounts shows a "Calendar" switch per account. For CalDAV it has an optional server
  address and an "app password" hint.
- The calendar's empty state (no account connected) offers "Connect calendar" for each account.
- The sync status in `CalendarNav` shows errors and "Reconnect calendar".
- The sample backend mirrors all of this.
**Depends on:** S15, S10.
**Deploy delta:** none.
**Edits (expected):** `src/backend/{tauri,api}.ts`, `src/backend/sample/calendar.ts`,
`src/state/calendar.ts`, `src/features/settings/{Accounts,AccountList}.tsx`,
`src/features/calendar/{CalendarNav,CalendarEmpty}.tsx`, `tests/ui/calendar-connect.spec.ts`.
**Verify source:** a Playwright spec for connect, disconnect, error and reconnect against the
sample backend; check-ui; typecheck.

### S17 — Desktop reminders (STUB)
**Goal:** `reminders.rs` schedules the next reminder from the cache and posts through
`tauri-plugin-notification`: the title, the time, and "Join" when there is a video link. Each
instance is notified at most once. The schedule is rebuilt on `calendar-changed`. Notifications
respect the existing notification settings, and a calendar-specific switch is added under
Settings → Notifications.
**Depends on:** S15.
**Deploy delta:** none.
**Edits (expected):** `src-tauri/src/reminders.rs`, `app.rs`, `settings.rs`,
`tests/contract/settings.txt`, `src/features/settings/*Notifications*`, `state/settings.ts`.
**Verify source:** `cargo test --lib reminders`, with an injected clock: once per instance, none
for declined events, none when switched off; the contract test.

---

# Phase 4 — Docs and privacy (HUMAN sign-off on wording)

### S18 — Privacy pages, website, setup docs and notices (STUB) — STOP for the wording "go"
**Goal:**
- **PRIVACY.md:** network-table rows for Google Calendar, Microsoft Graph calendars and the
  user's CalDAV server, each "only for accounts where you switched Calendar on". The scopes are
  named. The Graph "used only for categories" sentence (line 87) is changed to cover calendars.
  "Where your data lives" gains calendars. "Calendar data never goes to the model server" is
  added.
- **`docs/privacy.html`, `docs/index.html`** (a calendar section), **`docs/oauth-setup.md`**
  (Calendar API and scopes), **`THIRD-PARTY-NOTICES.md`** and the **README** are updated to match.
- S11's consistency test is un-ignored, and `scripts/check-hosts.sh` is green against
  PRIVACY.md.

The driver STOPS before merging and shows the human the rendered wording diff.
**Depends on:** S11, S14, S16.
**Deploy delta:** manual(publish the updated website; the Google verification form points to the
new privacy page).
**Verify source:** S11's test un-ignored and green; `check-hosts`; a link check of the site pages;
the human's written "go" in the log.

# Phase 5 — Live validation (HUMAN sign-off)

### S19 — Live accounts checklist (STUB) — STOP; no code
**Goal:** with real accounts the human owns:
- a Google account, with Calendar connected after the verification update (or as a test user);
- an Outlook account;
- Fastmail or iCloud over CalDAV, with an app password;
- a self-hosted Radicale.

Run the checklist on each:
- connect;
- calendars and holidays shown;
- create, edit and delete (this event and the series);
- invite a second address and see the invitation arrive;
- RSVP from the second address and see it reflected;
- offline reading;
- a reminder notification;
- disconnect;
- account removal deletes the calendar data;
- the mail of each account is unaffected.

Record the results and a go/no-go in `calendar-plan.md`. Then the human opens the PR from
`calendar/main` to `main`.
**Depends on:** all.
**Deploy delta:** none.
**Verify:** every checklist line recorded with its result; a written go/no-go.

---

## Notes on "standalone and verifiable"

- P1 and P2 never touch the network or the mail path. Each is verified by unit tests, the contract
  snapshots and Playwright against the sample backend.
- Engine commands added before their provider exists (S9, S10) return a clear error that is
  documented as their contract until S15. This is not a stub: the Verify asserts the error.
- If a Verify fails, stop and fix it in that step. Never stack the next step on red.
