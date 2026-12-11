# Engine (`src-tauri/`)

The root CLAUDE.md and `src/` belong to the redesign. This file is for engine work, in
particular the engine refactor (`docs/plans/engine-refactor-*.md`, `docs/loop-contract.md`).

## Commands

- Bootstrap a fresh checkout or worktree: `scripts/engine-init.sh`
- Fast check: `scripts/engine-check.sh fast` (fmt, build, tests, contract, types, rules)
- Full check: `scripts/engine-check.sh full` (fast, clippy at the S0 ceiling, `pnpm typecheck`)
- Rules and ratchets: `scripts/engine-rules.sh` (`--detail` lists the offenders)
- Contract: `cargo test --manifest-path src-tauri/Cargo.toml --test contract -q`
- Generated types: `pnpm gen:types:check`
- Bench: `cargo bench --manifest-path src-tauri/Cargo.toml --bench engine`
- cargo runs serialised: `AGENT_CHECK_LOCK=/tmp/hankomail-cargo.lock scripts/agent-check.sh <label> <cmd>`

## Boundary (does not change)

- The command names in `generate_handler!`, their arguments and results.
- `src/backend/generated.ts` regenerates byte for byte.
- Event names and payloads; setting keys and stored values; the schema (`migrations/`).
- Behaviour, including every security rule (sanitising, image blocking, link checks, masking).
- `src/`, `stats/`, `website/`, CI workflows.

## Where things are

`docs/engine-architecture.md` has the module table, who may call whom, and where a new command,
query, setting or event goes. In short: commands in `commands/<domain>.rs` plus one line in the
handler list in `lib.rs` and in `tests/contract/commands.txt`; queries in the `db/` file for the
concern; events as a method on `Events` in `events.rs`; settings as a reader in `settings.rs`.

## Rules (each checked by `scripts/engine-rules.sh`; ceilings only fall)

- Events are sent only through `events.rs`.
- The database is reached only through `state.rs` (and `db/` itself).
- Settings are read only through `settings.rs`; summary rows only through `db/rows.rs`.
- A command body is at most 25 lines: inputs, one call, report the change.
- No file over 400 lines before its tests; no function over 60 lines.
- `tauri` only in `lib.rs`, `app.rs`, `events.rs`, `state.rs`, `commands/`, `ai/commands.rs`,
  `autostart.rs`, `outbox.rs`, `sync_loop.rs`.
- `lib.rs` at most 150 lines (module list, handler list, `run()`).
- Ceilings sit at the present counts, not always at 0: `baselines.json` lists each remaining
  case with its reason. A step may only lower a ceiling.
- `db/` and `ai/` re-export what callers use today; everything else private.
- No trait, generic or macro with one user; `[dependencies]` unchanged.

Every engine change comes with a Rust test; existing test bodies are not edited.
