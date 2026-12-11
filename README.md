<p align="center">
  <img src="design/hankomail-logo.png" width="96" height="96" alt="HankoMail logo: a round seal with an envelope flap inside">
</p>

<h1 align="center">HankoMail</h1>

<p align="center">
  <b>A desktop email client where the AI is one you pick and pay for directly, or run locally at zero cost.</b><br>
  Linux · Windows · macOS · GPL-3.0-or-later · <a href="https://github.com/mhosseinab/hanko-mail/releases/latest">Download</a>
</p>

<p align="center">
  <img src="design/figma/inbox.png" alt="HankoMail's main window: folders on the left, the message list in the middle, an open conversation on the right">
</p>

HankoMail gathers Gmail, Outlook and IMAP mailboxes into a single unified view.
Messages live in an encrypted store on your machine, years of history stay
searchable, and tracking pixels plus phishing attempts get caught automatically.
Underneath sits a Rust core with a React front end; the installer weighs roughly
14 MB and the window appears in around half a second.

Enjoying it? A GitHub star helps other people discover the project.

| Light theme | Dark theme |
| --- | --- |
| ![Reading pane showing a long newsletter, light theme](design/figma/newsletter.png) | ![Identical newsletter view, dark theme](design/figma/newsletter-dark.png) |

## Contents

- [AI on your terms](#ai-on-your-terms)
- [Reasons to choose it](#reasons-to-choose-it)
- [Installation](#installation)
- [Removal](#removal)
- [Connecting mailboxes](#connecting-mailboxes)
- [Feature tour](#feature-tour)
- [Speed](#speed)
- [Data handling](#data-handling)
- [Technology](#technology)
- [Architecture](#architecture)
- [Testing](#testing)
- [Getting involved](#getting-involved)
- [Current limitations](#current-limitations)
- [Licensing](#licensing)

## AI on your terms

Point HankoMail at whichever language model suits you. Nobody sits between you
and that model, nothing gets resold at a premium, and there is nothing to
subscribe to: costs are whatever your chosen provider bills, which is nil when
the model runs locally.

| Setting | Accepted values |
| --- | --- |
| Endpoint | Ollama, LM Studio, llama.cpp, vLLM, OpenAI, OpenRouter, Groq, plus anything else exposing an OpenAI-style API |
| Model | Whatever that endpoint serves; change whenever you like |
| Key | Needed solely when the endpoint demands one; held inside the operating system's keychain |

<p align="center">
  <img src="design/figma/rewrite.png" width="720" alt="Composer with a proposed shorter wording and three buttons: Use draft, Try again, Discard">
</p>

Three jobs are covered:

- **Drafting.** Jot a hint like "yes, Thursday works" and receive a complete answer or a brand-new message.
- **Rewording.** Highlight a passage, describe the edit, then preview the result inside your draft prior to accepting.
- **Condensing.** Lengthy threads shrink into several lines, including whatever action is expected from you.

Outgoing data is kept minimal by design:

- Nothing leaves unless you trigger it, and the precise payload is viewable beforehand.
- Names, postal and email addresses, telephone numbers and payment-card digits get swapped for placeholders locally.
- Traffic travels exclusively to the endpoint you typed in, whether that is Ollama next to you or a paid host billed to you.
- Certain messages stay home regardless: login codes, encrypted content, and everything matching your never-send list.

All of this is opt-in and disabled by default. HankoMail offers no AI product of
its own and operates no relay.

## Reasons to choose it

- **Costs nothing.** No fee, no sign-up with this project, no advertising.
- **Source is public.** Licensed GPL-3.0-or-later, so anyone may inspect, compile or fork the whole codebase.
- **Born from frustration.** Its author failed to locate a likeable Linux mail program, something contemporary, quick and discreet, and therefore created one.
- **Discreet by default.** Storage is encrypted locally, trackers get stripped, and dubious messages carry a warning ahead of any click.

## Installation

Packages exist for Linux, Windows and macOS. Identical instructions, complete
with copy buttons, appear on the [releases page](https://github.com/mhosseinab/hanko-mail/releases/latest).

### Linux

**Debian, Ubuntu, relatives.** Register the apt source a single time; afterwards
upgrades come through regular system updates.

```bash
curl -fsSL https://github.com/mhosseinab/hanko-mail/releases/latest/download/hankomail.gpg | sudo tee /usr/share/keyrings/hankomail.gpg > /dev/null
```

```bash
echo "deb [signed-by=/usr/share/keyrings/hankomail.gpg] https://github.com/mhosseinab/hanko-mail/releases/latest/download/ ./" | sudo tee /etc/apt/sources.list.d/hankomail.list
```

```bash
sudo apt update && sudo apt install hankomail
```

That source is simply the most recent GitHub release, hence older builds are
unavailable through it.

**Fedora plus fellow dnf distributions.** Grab `hankomail-<version>-1.x86_64.rpm`, then:

```bash
sudo dnf install ./hankomail-*.x86_64.rpm
```

Upgrading an rpm setup means fetching the newer package and installing again;
the application announces each fresh release.

**AppImage.** Fetch [HankoMail-linux-x86_64.AppImage](https://github.com/mhosseinab/hanko-mail/releases/latest/download/HankoMail-linux-x86_64.AppImage), mark the file executable, launch. Self-updating is built in.

**Arch Linux, Manjaro.** Use the AUR package [hankomail-bin](https://aur.archlinux.org/packages/hankomail-bin), e.g. `yay -S hankomail-bin`. Volunteers maintain that package; this repository does not.

### Windows

Targets 64-bit Windows 10 or 11; verified against Windows 11.

1. Fetch [HankoMail-windows-x64-setup.exe](https://github.com/mhosseinab/hanko-mail/releases/latest/download/HankoMail-windows-x64-setup.exe), then launch the file.
2. Because no code-signing certificate is attached so far, SmartScreen might say "Windows protected your PC". Pick **More info** followed by **Run anyway**.
3. Complete the wizard. Setup is per-user and never requests administrator privileges.

Later releases are announced in-app and applied automatically.

### macOS

Covers every Mac, Intel or Apple silicon, running macOS 11 onward. Verified
under macOS 14 using Intel hardware; Apple silicon remains untested.

1. Fetch [HankoMail-macos-universal.dmg](https://github.com/mhosseinab/hanko-mail/releases/latest/download/HankoMail-macos-universal.dmg), mount the image, move HankoMail to Applications.
2. Launch. Lacking an Apple signature for now, Gatekeeper blocks that initial start ("cannot be opened because Apple cannot check it for malicious software"). Press **OK**.
3. In Terminal, execute the command below a single time, then relaunch:

```bash
xattr -cr /Applications/HankoMail.app
```

Later releases are announced in-app and applied automatically.

Hashes covering all downloads: [SHA256SUMS](https://github.com/mhosseinab/hanko-mail/releases/latest/download/SHA256SUMS).

### Compiling yourself

Linux prerequisites: Node.js 22+ alongside pnpm, Rust 1.77+, and the libraries Tauri depends upon.

```bash
sudo apt install -y rustc cargo libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev pkg-config
```

```bash
pnpm install
```

```bash
pnpm tauri build --bundles deb
```

Output appears under `src-tauri/target/release/bundle/deb/`. Prefer a menu
shortcut without a package install? Execute `sh scripts/install-launcher.sh`.

## Removal

Uninstalling through the package manager deletes the binary, the launcher entry
and all icons:

```bash
sudo apt remove hankomail
```

```bash
sudo dnf remove hankomail
```

As usual under Linux, personal data survives so a later reinstall picks up where
things stopped. For a full wipe, exit HankoMail beforehand (tray icon → Quit),
then clear three locations:

| Item | Location | Command |
| --- | --- | --- |
| Encrypted database: fetched messages, search index, drafts, preferences | `~/.local/share/org.hankomail.app/` | `rm -rf ~/.local/share/org.hankomail.app` |
| Autostart entry | `~/.config/autostart/hankomail.desktop` | `rm -f ~/.config/autostart/hankomail.desktop` |
| Mailbox passwords plus the database key | System keyring, labelled "HankoMail" | `secret-tool clear service HankoMail` |

`secret-tool` ships within `libsecret-tools` (Debian, Ubuntu) or `libsecret`
(Fedora). Lacking it, launch "Passwords and Keys", look up "HankoMail", erase
what turns up.

Only the local copy disappears; everything held by your providers remains
untouched. Since decrypting the database requires the keyring's key, erasing
those keyring items renders any stray database file useless.

Used `scripts/install-launcher.sh` out of a git checkout? Reverse that via
`sh scripts/install-launcher.sh remove`.

## Connecting mailboxes

- **Gmail.** Pick Google, type the address, press **Sign in with Google**. A browser tab shows Google's login plus consent screens. Where supported, app passwords continue working as a backup route.
- **Outlook, Hotmail, Live, Microsoft 365.** Pick Outlook, type the address, press **Sign in with Microsoft**, finish inside the browser.
- **Everything else.** Supply address and password; host names are inferred automatically yet stay editable.

Google and Microsoft logins rely on the OAuth 2.0 authorization-code flow with
PKCE. Passwords and refresh tokens rest inside the system keyring, whereas
access tokens exist purely in RAM.

Browser-based login depends on provider registrations baked into a given build.
Should one be absent, the dialog directs you toward **Settings → Accounts →
Sign-in setup** for entering a desktop client of your own. Maintainers may embed
clients during compilation, sparing end users any configuration. Registration
steps, build variables, consent rules and test procedures are covered in the
[Google and Microsoft sign-in guide](docs/oauth-setup.md).

## Feature tour

<table>
<tr>
<td width="46%"><img src="design/figma/rewrite.png" alt="Draft reply next to a tighter AI proposal offering Use draft, Try again, Discard"></td>
<td>

### A co-writer on call

"Write for me" expands a handful of keywords into an answer or a fresh message. Highlighted passages can be reworded, with a preview shown ahead of acceptance, while "Summarise" compresses sprawling threads. Entirely optional, powered by whichever model you supply, and each call gets logged together with its exact payload.

</td>
</tr>
<tr>
<td width="46%"><img src="design/figma/inbox.png" alt="Sidebar listing All inboxes above several accounts"></td>
<td>

### Every mailbox together

Gmail sits beside arbitrary IMAP providers. "All inboxes" merges everything into a combined stream, and starring favourite folders pins those first.

</td>
</tr>
<tr>
<td width="46%"><img src="design/figma/search.png" alt="Search field holding a question, an answer citing its sources, matching mail underneath"></td>
<td>

### Deep search

A local index covers each message regardless of age. Filter per account, attachment or date, or enter operators like `from:`, `subject:`, `has:attachment`, `before:2024-01-31`. Bodies still awaiting download remain reachable via server-side lookup.

</td>
</tr>
<tr>
<td width="46%"><img src="design/figma/warnings.png" alt="Opened message topped by an alert giving three grounds for suspicion"></td>
<td>

### Phishing alerts

Flags go up if your provider was unable to verify who sent something, if a display name impersonates a brand unrelated to its address, if link text points somewhere different from its real destination, or if look-alike characters mimic a familiar address. Blocking a sender takes a single click.

</td>
</tr>
<tr>
<td width="46%"><img src="design/figma/newsletter.png" alt="Newsletter displayed without trackers beside an Unsubscribe button"></td>
<td>

### Tracker removal, easy opt-out

Invisible pixels signalling an open get deleted, and tracking parameters vanish from URLs. Remote pictures stay unloaded until requested. Bulk mail gains an Unsubscribe button which files the request on your behalf.

</td>
</tr>
<tr>
<td width="46%"><img src="design/figma/compose.png" alt="Compose window mid-message"></td>
<td>

### Smooth composing

Formatted text, signatures (optionally containing an image), file attachments, scheduled delivery, plus a brief undo window after hitting send. Drafts auto-save while typing and sync to the server. Beneath each message waits a compact quick-reply field.

</td>
</tr>
<tr>
<td width="46%"><img src="design/figma/move.png" alt="Move-to dialog listing folders from two accounts along with labels"></td>
<td>

### Stay organised

Archiving, deleting and snoozing each take a single click. Relocate mail through a menu or via drag-and-drop onto folders, apply colour marks, pin, flag, define rules for incoming items, and reverse whichever step you regret.

</td>
</tr>
<tr>
<td width="46%"><img src="design/figma/settings-ai-privacy.png" alt="AI privacy settings listing content withheld from models"></td>
<td>

### Verifiable privacy

Messages sit inside an encrypted database, credentials inside the system keyring. Each safeguard has its own toggle, and the single call HankoMail places for its own sake, a check for newer releases, is likewise switchable.

</td>
</tr>
<tr>
<td width="46%"><img src="design/figma/setup.png" alt="Account wizard offering Google, Microsoft or other providers"></td>
<td>

### Ready within sixty seconds

Select Google or Microsoft and complete login through a browser, or go with another provider over IMAP and SMTP, where host details are derived automatically. Extras: light and dark appearance, Inter or the system typeface, four font sizes, and a tray icon ensuring new-mail alerts keep arriving.

</td>
</tr>
</table>

## Speed

Figures below stem from the repository's own benchmark suite, executed against
an encrypted mailbox holding 200,000 messages (laptop: Intel Core Ultra 7 155H,
Ubuntu 26.04).

| Operation | Result |
| --- | --- |
| Launch until inbox visible | **0.6 s** |
| Opening a folder | **0.1 ms** |
| Opening a message | **0.05 ms** |
| Searching a term matching several hundred messages | **30 ms** |
| Searching a term matching nearly everything | 185 ms |
| Syncing against a local server | 2,750 headers plus 540 message bodies per second |
| CPU load idling in tray | 0.2% of a single core |
| RAM with inbox open | 288 MB, largely the system web view |
| Installer size | 14 MB |

Folder and message timings reflect database effort within the Rust core;
rendering adds extra. Launch time, RAM and idle load were taken using a
50,000-message mailbox.

Methodology, complete figures and reproduction steps: [docs/benchmarks.md](docs/benchmarks.md).

## Data handling

No HankoMail-run server ever views your messages. Connections go to your mail
providers and, beyond those, solely where you initiate something: loading remote
pictures, Google login, unsubscribing.

AI stays dormant until enabled. Once active, exclusively the passage you query
gets transmitted, after personal details have been masked, toward the endpoint
you specified and no further.

A single call reaches this project, and you may disable it:

- **Update check**, enabled unless turned off. Several times daily the client
  retrieves a tiny public file, `latest.json`, out of the GitHub releases here,
  naming the current version. That call reveals nothing regarding you or your
  hardware, including which version is installed. Disable it through "Check
  automatically" under Settings → About HankoMail.

A complete inventory of network calls lives in [PRIVACY.md](PRIVACY.md).

## Technology

| Component | Role | Rationale |
| --- | --- | --- |
| **Rust** | Core: syncing, parsing, searching, sending, encrypting | Memory safety and speed, free of garbage-collector stalls |
| **Tauri 2** | Window layer, backed by the system WebKitGTK | Skips shipping a browser engine, keeping downloads near 14 MB |
| **SQLite + SQLCipher + FTS5** | Encrypted on-disk storage including full-text search | Single file, zero database daemon, lookups remaining snappy at scale |
| **tokio, async-imap, lettre, mail-parser, ammonia, rustls, keyring** | Protocols, parsing, HTML sanitising, TLS, secrets | Compact, purpose-built crates |
| **React 19, TypeScript, Vite, Tailwind CSS 4, zustand, TipTap** | User interface | Rapid iteration |

## Architecture

Neither networking nor database access happens inside the UI. Instead it invokes
commands exposed by the Rust core and subscribes to events; whatever appears on
screen comes out of local storage, explaining why lists and messages render
instantly.

Per account, a background worker keeps local storage aligned with the server:

1. Push pending edits (moves, flags, drafts), which queue up while offline.
2. Pull the folder tree, followed by headers and flags per folder, starting at the inbox.
3. Fetch bodies for recent messages immediately and older ones afterwards.
4. Idle until the server signals fresh mail (IMAP IDLE), typically inside one or two seconds.

HTML mail gets sanitised by Rust and rendered within a sandboxed frame, with
scripting disabled and network requests denied until "Show images" is pressed.

```
src/                 UI (React, TypeScript); layers import strictly downward
  design/            design tokens (colour, typography, radii) taken out of Figma
  ui/                controls: buttons, fields, menus, rows, mail-frame pieces
  patterns/          compositions of controls: list header, toolbar, empty states, pickers
  features/          screens: folders, list, reading, composer, Ask Hanko, search, settings, set-up
  app/               window: shell, panes, keyboard handling, design screens used by tests
  state/             store, a slice per concern; sole consumer of backend/
  backend/           sole caller of the core; sample mail for `pnpm dev`
  lib/               pure helpers, importable anywhere, importing nothing
src-tauri/src/       core (Rust); docs/engine-architecture.md explains code placement
  commands/          commands invoked by the UI, a file per domain
  sync.rs imap.rs    aligning local storage with the server
  db/                every SQL statement, a file per concern
  parse.rs           reading and sanitising mail
  smtp.rs oauth/     sending; Google and Microsoft login
```

## Testing

```bash
scripts/check.sh
```

Runs the full front-end gate and halts upon the first failure: type checking,
unit tests, layout rules (`node scripts/check-ui.mjs`), unused-export detection,
then UI tests. Those UI tests load each design screen inside Chromium and
compare it against its Figma frame under both themes (geometry, styling,
pixels) before verifying behaviour, keyboard operation and accessibility
(`pnpm test:ui`).

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

End-to-end coverage targets a local Dovecot instance (Docker required):

```bash
sh tests/mail-server.sh
```

```bash
HANKOMAIL_TEST_IMAP=127.0.0.1:3143 HANKOMAIL_TEST_SMTP=127.0.0.1:3025 cargo test --manifest-path src-tauri/Cargo.toml
```

`pnpm dev` serves the UI inside a browser using sample mail, needing neither a
mail server nor the desktop shell. `node scripts/screenshots.mjs` captures
application screenshots, cover included, out of that sample data.

## Getting involved

Issues, patches and suggestions are appreciated. [CONTRIBUTING.md](CONTRIBUTING.md)
describes building, testing and submitting changes; [SECURITY.md](SECURITY.md)
explains confidential vulnerability disclosure.

## Current limitations

- Windows and macOS support arrived later than Linux and has seen less testing: Windows 11 only, and macOS solely on Intel. Neither installer carries a certificate so far, hence both platforms complain at first launch.
- Google browser login needs a configured Desktop app client. Distributing publicly with Gmail access could require passing Google's restricted-scope verification; development clients function for their registered test users. Supplying client credentials alone confers no provider approval. Details: [sign-in guide](docs/oauth-setup.md).
- Outlook login is recent. Work or school tenants might respond "needs admin approval"; either an administrator authorises HankoMail a single time, or you supply your organisation's client ID under Settings, Accounts. Certain organisations disable SMTP submission, upon which HankoMail relies.
- Categories, pins and snoozes remain local instead of syncing to the server.
- Server-side search handles plain ASCII terms exclusively.
- HTML mail always renders over white, dark theme included.
- Blocked senders get filtered during sync, meaning blocking functions solely while HankoMail is running.
- Flatpak packaging is absent so far.

## Licensing

Code: [GPL-3.0-or-later](LICENSE). The "HankoMail" name and logo fall outside
that grant, as [TRADEMARKS.md](TRADEMARKS.md) explains. Bundled third-party
components appear in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
