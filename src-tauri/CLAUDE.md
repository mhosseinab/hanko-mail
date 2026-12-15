# Engine (`src-tauri/`)

## Commands

- Tests: `cargo test --manifest-path src-tauri/Cargo.toml`
- Contract: `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q`
- Generated types: `pnpm gen:types:check`
- Bench: `cargo bench --manifest-path src-tauri/Cargo.toml --bench engine`

## Boundary

- The command names in `generate_handler!`, their arguments and results, are the interface's
  contract: a change shows in `tests/contract/commands.txt` and `src/backend/generated.ts`.
- Event names and payloads, setting keys and stored values, and the schema (`migrations/`) are
  stored or shared: change them on purpose only.
- Every security rule holds: sanitising, image blocking, link checks, masking.

## Where things are

Commands in `commands/<domain>.rs` plus one line in the handler list in `lib.rs` and in
`tests/contract/commands.txt`; queries in the `db/` file for the concern; events as a method on
`Events` in `events.rs`; settings as a reader in `settings.rs`. `calendar/` holds the calendar
providers' clients, one file each (`google.rs`, `graph_calendar.rs`, `caldav.rs`); a refresh is
`calendar/sync.rs`, and the task per account that runs it is `calendar/task.rs`.

## Rules

- Events are sent only through `events.rs`.
- The database is reached only through `state.rs` (and `db/` itself).
- Requests to a chat model go only through `ai/agent.rs`, the only file that knows Rig.
- Settings are read only through `settings.rs`; summary rows only through `db/rows.rs`.
- A command body is at most 25 lines: inputs, one call, report the change.
- No file over 400 lines before its tests; no function over 60 lines.
- `tauri` only in `lib.rs`, `app.rs`, `events.rs`, `state.rs`, `commands/`, `ai/commands.rs`,
  `autostart.rs`, `outbox.rs`, `sync_loop.rs`, `calendar/task.rs`.
- `lib.rs` at most 150 lines (module list, handler list, `run()`).
- `db/` and `ai/` re-export what callers use; everything else private.
- No trait, generic or macro with one user; no new dependency without a reason.

Every engine change comes with a Rust test; existing test bodies are not edited.
