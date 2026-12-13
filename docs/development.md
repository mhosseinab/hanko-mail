# Development

## Build

Needs Node.js 22+ with pnpm, Rust 1.77+, and Tauri's system libraries. On Debian/Ubuntu:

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
  sync.rs imap.rs    server sync
  pop3.rs pop3_sync.rs  POP3 download
  db/                all SQL, one file per concern
  parse.rs           parsing and sanitising
  smtp.rs oauth/     sending; Google and Microsoft sign-in
```

Stack: Rust, Tauri 2 (system WebView), SQLite + SQLCipher + FTS5, tokio, async-imap, lettre, mail-parser, ammonia, rustls, keyring; React 19, TypeScript, Vite, Tailwind 4, zustand, TipTap.
