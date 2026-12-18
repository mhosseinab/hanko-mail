# Development

## Build

Needs Node.js 22+ with pnpm, Rust at least as new as the `rust-version` in `src-tauri/Cargo.toml`, and Tauri's system libraries. On Debian/Ubuntu:

```bash
sudo apt install -y rustc cargo libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev pkg-config
```

```bash
pnpm install
pnpm tauri build --bundles deb    # output: src-tauri/target/release/bundle/deb/
```

`pnpm dev` runs the UI in a browser with sample mail — no mail server or desktop shell needed.
`sh scripts/install-launcher.sh` adds a menu entry without installing a package.

Google/Microsoft sign-in needs OAuth clients: see [oauth-setup.md](oauth-setup.md).

## Codex Cloud on Debian 13

Use `bash scripts/cloud-init.sh` as the setup command from the repository root. The default Codex
image provides Node 22+, pnpm, the C/C++ toolchain, Perl, OpenSSL, curl and APT. The first run
needs access to the configured Debian mirrors, Rust, crates.io and npm. Allow several minutes
and about 10 GB of free space for the toolchain, dependencies, builds and tests.

The script downloads Debian packages into the checkout without sudo, installs the Rust version
from Cargo.toml, restores both lockfiles, builds a debug executable with the frontend embedded
and starts it on a virtual display. Success requires the app's `hankomail-ready-ms` signal after
the first message list renders. Later runs reuse the tools in `.cloud/` and Cargo's target directory.
Nothing needs to be sourced in subsequent shells.

```bash
scripts/cloud-init.sh setup             # dependencies only
scripts/cloud-init.sh build             # rebuild after edits
scripts/cloud-init.sh smoke             # start, wait for the UI, then exit
scripts/cloud-init.sh run               # use DISPLAY if set, otherwise Xvfb
scripts/cloud-init.sh exec pnpm dev     # browser UI with sample mail
scripts/cloud-init.sh exec pnpm test    # frontend unit tests
scripts/cloud-init.sh test --lib        # Rust library tests
scripts/cloud-init.sh test              # full native suite
```

Each desktop launch uses a disposable home and private keyring. Its data is removed on exit.
Use test accounts only. WebKit's helper paths are mapped with PRoot when installed locally.
The debug build uses unoptimized dependencies to fit the cloud worker. Release settings are unchanged.

## Test

```bash
scripts/check.sh                                     # typecheck, unit, layout rules, unused exports, UI tests
cargo test --manifest-path src-tauri/Cargo.toml      # Rust core
```

End-to-end against a local Dovecot (Docker):

```bash
sh tests/mail-server.sh
HANKOMAIL_TEST_IMAP=127.0.0.1:3143 HANKOMAIL_TEST_SMTP=127.0.0.1:3025 cargo test --manifest-path src-tauri/Cargo.toml
```

CalDAV against a local Radicale, which `tests/caldav-server.sh` installs at a pinned version into
its own Python virtual environment and starts on 127.0.0.1:5232 with a made-up user. Without
`HANKOMAIL_TEST_CALDAV` the CalDAV tests skip themselves.

```bash
sh tests/caldav-server.sh
HANKOMAIL_TEST_CALDAV=127.0.0.1:5232 cargo test --manifest-path src-tauri/Cargo.toml --test caldav_sync
```

UI tests reuse whatever answers on port 1420. To run them in several worktrees at once, give each
its own port: with `HANKOMAIL_UI_PORT` set, `pnpm dev` and Playwright use that port, and Playwright
starts its own dev server there (`--strictPort`) instead of reusing one.

```bash
scripts/calendar-init.sh    # installs dependencies; prints this worktree's port and engine status
HANKOMAIL_UI_PORT=<n> npx playwright test tests/ui/shell.spec.ts
```

`scripts/calendar-init.sh` is idempotent. It runs `pnpm install --frozen-lockfile`, picks a port
from 20000 to 29999 from the worktree's path, skipping one another worktree keeps or that is in use,
and keeps it in the worktree's git directory. It prints `export` lines for `HANKOMAIL_UI_PORT` and
`CARGO_TARGET_DIR`, the main checkout's `src-tauri/target`, shared by every worktree
(`eval "$(scripts/calendar-init.sh | grep '^export ')"` sets both), and
installs the engine's system libraries where `apt-get` runs without a prompt; otherwise it prints
`engine: NOT RUN`. `scripts/check.sh` also runs `scripts/check-engine.mjs` (the engine's size limits
in `src-tauri/CLAUDE.md`, over `scripts/engine-limits-baseline.txt`) and `scripts/check-hosts.sh`
(every `https://` host in the engine must be in `scripts/allowed-hosts.txt`, each tied to a
[PRIVACY.md](../PRIVACY.md) row).

`scripts/bench.sh` runs the benchmarks; `node scripts/screenshots.mjs` regenerates screenshots from sample data.

## How it fits together

The UI never touches the network or the database. It calls commands in the Rust core and listens for events; everything on screen comes from the local store.

One background worker per account: push queued local changes → pull folders, headers and flags (inbox first) → fetch bodies, newest first → IMAP IDLE until new mail. A POP3 account instead downloads new inbox mail each round, and deletes on the server only what you deleted here, if you chose that.

HTML mail is sanitised in Rust and shown in a sandboxed frame with scripts off and remote requests blocked until you click "Show images".

Attached files are read, web pages cleaned and PDF pages drawn in a process of their own (`extract/`), which HankoMail starts for one file and ends after it. The window gets only text, cleaned HTML and pictures. That process limits itself before it looks at the file (`extract/limit.rs`); on Windows it also starts in a container (`extract/container.rs`):

| System | Limits |
| --- | --- |
| Linux | Memory, time, no files, no connections, no new processes; Landlock and a list of allowed system calls hold it to that |
| macOS | Memory, time, no files, no connections, no new processes; `sandbox_init` with a profile that denies everything holds it to that |
| Windows | Memory, time, no new processes; an AppContainer without capabilities keeps it from the user's files and the network. It can still read system folders and HankoMail's own program. Without a container no file is read |

```
src/                 UI (React, TypeScript); layers import strictly downward
  design/            design tokens from Figma
  ui/                controls
  patterns/          compositions of controls
  features/          screens: folders, list, reading, composer, Ask Hanko, search, settings, set-up
  app/               shell, panes, keyboard handling
  state/             store slices; the only consumer of backend/
  backend/           the only caller of the core; sample mail for `pnpm dev`
  lib/               pure helpers, import nothing
src-tauri/src/       Rust core
  commands/          commands the UI calls, one file per domain
  ai/                Ask Hanko, model requests, read-only mail tools and saved questions
  sync.rs imap.rs    server sync
  pop3.rs pop3_sync.rs  POP3 download
  db/                all SQL, one file per concern
  parse.rs           parsing and sanitising
  smtp.rs oauth/     sending; Google and Microsoft sign-in
  calendar/          calendars: Google, Microsoft Graph and CalDAV clients, the sync task, reminders
```

Stack: Rust, Tauri 2 (system WebView), SQLite + SQLCipher + FTS5, tokio, async-imap, lettre, mail-parser, ammonia, rustls, keyring; React 19, TypeScript, Vite, Tailwind 4, zustand, TipTap.

## Checking Ask Hanko

The [architecture map](ARCHITECTURE.md#ask-hanko) follows a question through the engine.
The [public walkthrough](how-ai-works.html#ask) explains what the person asking sees.
Run these checks from the repository root with synthetic mail and a local test model.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --lib ai::restart_tests
cargo test --manifest-path src-tauri/Cargo.toml --lib ai::tools::recurring::coverage_tests
npx playwright test tests/ui/ask-progress.spec.ts tests/ui/ask-resume.spec.ts
```

For a recovery regression, compare the last **saved** count with the first resumed batch.
An interrupted request may repeat. Completed batches should stay complete. For a partial
subscription report, check search coverage and unresolved price choices separately.
The regression tests include a cancellation notice without a price.
