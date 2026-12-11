# Contributing to HankoMail

Thanks for helping. Bug reports, fixes, translations and ideas are all welcome.

## Before you start

- **Bugs:** open an issue with what you did, what you expected and what happened. Settings → About shows the version.
- **Security problems:** do not open a public issue. See [SECURITY.md](SECURITY.md).
- **Larger changes:** open an issue first so we can agree on the approach before you spend time on it.

## Build and run

You need Node.js 22 or later with pnpm, Rust 1.77 or later, and Tauri's Linux libraries:

```bash
sudo apt install -y rustc cargo libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev pkg-config
```

```bash
pnpm install
```

```bash
pnpm tauri dev
```

`pnpm dev` runs the interface alone in a browser on sample mail, which is the quickest way to work on screens.

## Tests

```bash
scripts/check.sh
```

The interface's whole check: typecheck, unit tests, the layout rules, unused exports and the UI tests (every screen of the design in Chromium, against its Figma frame in light and dark, then behaviour, keyboard and accessibility). The UI tests need Playwright's Chromium (`pnpm exec playwright install chromium`).

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

The end-to-end tests talk to a local mail server. Start it with `sh tests/mail-server.sh` (needs Docker), then:

```bash
HANKOMAIL_TEST_IMAP=127.0.0.1:3143 HANKOMAIL_TEST_SMTP=127.0.0.1:3025 cargo test --manifest-path src-tauri/Cargo.toml
```

A change to the engine needs a test. A change to a screen needs a before and after screenshot in the pull request; `node scripts/screenshots.mjs` (with `pnpm dev` running) retakes the README's pictures from the design screens.

## How the code is organised

- `src-tauri/src/`: the engine in Rust. `commands/` holds the thin commands the interface calls (one file per domain, listed in `lib.rs`); `sync.rs`, `imap.rs`, `smtp.rs` talk to mail servers; `db/` is all the SQL, one file per concern; `events.rs`, `settings.rs` and `state.rs` are the only ways to send an event, read a setting and reach the database; `parse.rs` reads and cleans mail. `docs/engine-architecture.md` says where new code goes.
- `src/`: the interface in React and TypeScript, in layers that import only downwards: `design/` (tokens) ← `ui/` (controls) ← `patterns/` (parts made of controls) ← `features/` (screens) ← `app/` (the window). Features read and change state only through `state/` (one store, one slice per concern), and `state/` is the only user of `backend/`, the one place that calls the engine. `lib/` holds pure helpers and imports nothing of ours. `node scripts/check-ui.mjs` enforces this, and that colours, type and borders live in `ui/` and `patterns/`, drawn from the tokens.
- Building a screen from the design: find its Figma node in `docs/plans/redesign-plan.md` and use the component named there; a new look belongs in `src/ui/` first, shown in the gallery (`pnpm dev`, then `?screen=gallery`). Register the screen in `src/app/screens.ts` and the visual tests compare it with the frame.
- The interface never touches the network or the database. It calls engine commands and listens for events.

## Style

- Small, direct code over clever code. Comments say why, not what.
- Wording in the app: sentence case, plain words, no exclamation marks.
- Run `cargo fmt` and keep `pnpm typecheck` clean.

## Sign your work

HankoMail is licensed under GPL-3.0-or-later, and contributions are accepted under the same licence. Add a sign-off line to each commit to confirm you wrote the change or have the right to submit it (the [Developer Certificate of Origin](https://developercertificate.org)):

```bash
git commit -s -m "Fix the unread count in All inboxes"
```

## Name and logo

The code is free to use and change. The name "HankoMail" and its logo are not; see [TRADEMARKS.md](TRADEMARKS.md).
