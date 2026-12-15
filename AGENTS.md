# HankoMail

A desktop mail client: a Tauri 2 app with a Rust engine (`src-tauri/`) and a React, TypeScript and
Tailwind interface (`src/`). [docs/development.md](docs/development.md) has the build setup and the
architecture. Read [src-tauri/CLAUDE.md](src-tauri/CLAUDE.md) before changing the engine.

## Commands

| Command | What it does |
| --- | --- |
| `pnpm dev` | The interface in a browser on port 1420, with sample mail; no engine needed |
| `scripts/check.sh` | Typecheck, generated types, unit tests, layout rules, unused exports, UI tests |
| `pnpm build` | Typecheck and production build of the interface |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Engine tests |
| `pnpm gen:types` | Rewrites `src/backend/generated.ts` after an engine type changes |
| `npx playwright test tests/ui/list.spec.ts -g "name"` | One UI test |
| `HANKOMAIL_UI_PORT=<n> npx playwright test …` | UI tests on their own port (parallel worktrees) |

CI runs `scripts/check.sh`, `pnpm build` and the engine tests. Run the ones your change touches
before calling it done.

- Engine tests that need a mail server skip themselves unless `HANKOMAIL_TEST_IMAP` and
  `HANKOMAIL_TEST_SMTP` are set (see docs/development.md). A pass without them does not cover real
  sign-in, sync or sending.
- The CalDAV tests skip themselves unless `HANKOMAIL_TEST_CALDAV` is set (a local Radicale, see
  docs/development.md).
- Playwright reuses whatever answers on port 1420. If UI tests fail with `ERR_CONNECTION_REFUSED`, or
  the run hangs at the end, start `pnpm dev` separately and run them again.

## Interface rules

`node scripts/check-ui.mjs` enforces these:

- Layers import only what they are allowed to:

  | Layer | May import |
  | --- | --- |
  | `design` | nothing |
  | `ui` | `design` |
  | `patterns` | `design`, `ui` |
  | `features` | `design`, `ui`, `patterns`, `state`, `lib` |
  | `state` | `backend`, `lib` |
  | `backend` | `lib` |
  | `lib` | no other layer |
  | `app` | all of them |

- Features and `app` use layout classes only. Colour, type and border classes belong in `src/ui` and
  `src/patterns`.
- Raw `<button>`, `<input>`, `<select>`, `<textarea>` and `<a>` appear only in `src/ui`.
- `src/ui` components take typed props, never `className`.
- Colours are tokens from `src/design/tokens.css`; icons come from `src/ui/Icon.tsx`.
- Only `src/backend/tauri.ts` calls Tauri.
- A file is at most 250 lines.

A backend change has to work in both `src/backend/tauri.ts` and the sample backend in
`src/backend/sample/`, which `pnpm dev` and the UI tests use.

## Security and privacy

- Never weaken certificate checks, HTML sanitising, remote image blocking, link checks or the masking
  of AI requests. Remote images are hidden by default; only the user's own "Hide images from the
  internet" switch turns that off, and Junk and senders whose checks failed stay hidden. A password is sent only after the server's certificate is accepted.
- Calendar data never goes to the AI model server.
- The app connects only to what [PRIVACY.md](PRIVACY.md) lists. A new connection needs the user's
  agreement and an entry there.
- Never log or print passwords, tokens or mail content. Use made-up data in tests.

## Working here

- Write a failing test first, for a fix as for a feature. Add new tests; do not edit or weaken existing
  ones to make them pass.
- Make the smallest change that does the job, in the style of the code around it. Do not run
  `cargo fmt`, or reformat code you are not changing.
- Do not edit `src/backend/generated.ts` by hand.
- Mail content must look as it does in Gmail.
- Third-party credits go in `THIRD-PARTY-NOTICES.md`, not in the app.
- Others may be working in the same tree. Stage files by name, and leave changes that are not yours.
- Commit, push and release only when asked. A commit message says what changed for the user, in plain
  words; `CHANGELOG.md` is updated at release.
