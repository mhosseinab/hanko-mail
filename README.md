<p align="center">
  <img src="docs/cover.png" alt="HankoMail: mail that stays yours. A private, open-source email client that writes with you, built with Rust and React.">
</p>

# HankoMail

**Bring your own AI to your mail.** Plug in any model, one running on your computer
or a hosted service with your own API key, and HankoMail writes replies from a few
words, rewrites the text you select and sums up long conversations. No middleman,
no markup, no AI subscription: you pay only the provider you chose, or nothing at
all with a local model.

| Server address                                                                                | Model                                         | API key                                                    |
| --------------------------------------------------------------------------------------------- | --------------------------------------------- | ---------------------------------------------------------- |
| Ollama, LM Studio, llama.cpp, vLLM, OpenAI, OpenRouter, Groq, or any OpenAI-compatible server | Any model that server offers; switch any time | Only if the server needs one; kept in your system keychain |

Free and open source, for [Linux, Windows and macOS](https://hankomail.app/download/).
Gmail, Outlook and any IMAP account in one inbox, mail kept encrypted on your own
computer, search that reaches back years, and protection against trackers and
phishing built in. It is built with **Rust** and **React**: a 14 MB download that
starts in about half a second.

**If you like it, please star it.** It is the simplest way to help the project
get found.

| Light                                            | Dark                                                |
| ------------------------------------------------ | --------------------------------------------------- |
| ![The inbox with a message open](docs/inbox.png) | ![The inbox in the dark theme](docs/inbox-dark.png) |

## Bring your own AI

<img src="docs/features/ai.jpg" width="720" alt="A reply being written: a suggested shorter rewrite with Use draft, Try again and Discard.">

|               |                                                                                               |
| ------------- | --------------------------------------------------------------------------------------------- |
| **Write**     | Type a few words, such as "yes, Thursday works", and get a full reply or a new mail.          |
| **Rewrite**   | Select a sentence and say what to change. The change is shown in the mail before you keep it. |
| **Summarise** | A long conversation becomes a few lines, with what is asked of you.                           |

It is built to send as little as possible:

- **Only when you ask**, and you can read the exact text before it goes.
- **Personal details are masked** on your computer: names, addresses, phone and card numbers.
- **Your model, your key:** requests go only to the server you enter, such as Ollama on your computer or a hosted service you pay yourself.
- **Some mail is never sent:** sign-in codes, encrypted mail, and anything on your never-send list.

The AI is optional and off until you switch it on. Connect any server that speaks
the OpenAI API, with your own key, or a model on your computer such as Ollama.
HankoMail sells no AI service and has no server in between.
More on [hankomail.app/ai](https://hankomail.app/ai/).

## Why HankoMail

- **Free.** The mail app has no price, no account with us and no ads.
- **Open source.** GPL-3.0-or-later. Every line is public: read it, build it, fork it.
- **Built because I could not find an email client for Linux that I liked.** I wanted
  something modern, fast and private, so I wrote it.
- **Private.** Mail is stored encrypted on your computer. Trackers are removed
  and suspicious mail is flagged before you click.

## Install

HankoMail runs on Linux, Windows and macOS. The same
steps, with copy buttons, are on the [download page](https://hankomail.app/download/).

### Linux

The apt and dnf repositories deliver updates through your normal system
updates, and HankoMail tells you when a new version is out.

**Debian, Ubuntu and derivatives**

```bash
curl -fsSL https://packages.hankomail.app/key.gpg | sudo tee /usr/share/keyrings/hankomail.gpg > /dev/null
```

```bash
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/hankomail.gpg] https://packages.hankomail.app/apt stable main" | sudo tee /etc/apt/sources.list.d/hankomail.list
```

```bash
sudo apt update && sudo apt install hankomail
```

**Fedora and other dnf systems**

```bash
sudo curl -fsSL -o /etc/yum.repos.d/hankomail.repo https://packages.hankomail.app/rpm/hankomail.repo
```

```bash
sudo dnf install hankomail
```

**AppImage:** download [HankoMail-linux-x86_64.AppImage](https://packages.hankomail.app/latest/HankoMail-linux-x86_64.AppImage), make it executable and run it. It updates itself from inside the app.

**Arch Linux and Manjaro:** [hankomail-bin](https://aur.archlinux.org/packages/hankomail-bin) on the AUR, for example `yay -S hankomail-bin`. It is maintained by the community, not by this project.

The repositories are signed with the HankoMail key, fingerprint
`8991 7136 148C 9676 F3A5 1B21 4B8A FB6E 4238 18E0`.

### Windows

For 64-bit Windows 10 and 11. Tested on Windows 11.

1. Download [HankoMail-windows-x64-setup.exe](https://packages.hankomail.app/latest/HankoMail-windows-x64-setup.exe) and run it.
2. The installer is not signed with a certificate yet, so Windows may show
   "Windows protected your PC": choose **More info**, then **Run anyway**.
3. Follow the installer. It installs for your user only and needs no
   administrator rights.

HankoMail tells you when a new version is out and installs it for you.

### macOS

For all Macs, Apple silicon and Intel, with macOS 11 or later. Tested on
macOS 14 with an Intel processor; not yet tried on Apple silicon.

1. Download [HankoMail-macos-universal.dmg](https://packages.hankomail.app/latest/HankoMail-macos-universal.dmg), open it and drag HankoMail into Applications.
2. Open HankoMail. The app is not signed with an Apple certificate yet, so
   macOS refuses the first time ("cannot be opened because Apple cannot check
   it for malicious software"). Click **OK**.
3. Open Terminal, run this once, and open HankoMail again:

```bash
xattr -cr /Applications/HankoMail.app
```

HankoMail tells you when a new version is out and installs it for you.

Checksums of the Windows and macOS files:
[SHA256SUMS](https://packages.hankomail.app/latest/SHA256SUMS).

### Build from source

On Linux you need Node.js 22 or later with pnpm, Rust 1.77 or later, and Tauri's Linux libraries:

```bash
sudo apt install -y rustc cargo libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev pkg-config
```

```bash
pnpm install
```

```bash
pnpm tauri build --bundles deb
```

The package lands in `src-tauri/target/release/bundle/deb/`. To add the app to
your menu without installing the package, run `sh scripts/install-launcher.sh`.

## Uninstall

Removing the package takes away the program, its menu entry and its icons:

```bash
sudo apt remove hankomail
```

```bash
sudo dnf remove hankomail
```

Like other Linux apps, this leaves your own data in place, so that a reinstall
finds your accounts and mail again. To remove everything, quit HankoMail first
(tray icon → Quit), then delete these three things.

| What                                                                        | Where                                          | Remove it with                                |
| --------------------------------------------------------------------------- | ---------------------------------------------- | --------------------------------------------- |
| Downloaded mail, search index, drafts and settings (the encrypted database) | `~/.local/share/org.hankomail.app/`            | `rm -rf ~/.local/share/org.hankomail.app`     |
| The start-at-login entry                                                    | `~/.config/autostart/hankomail.desktop`        | `rm -f ~/.config/autostart/hankomail.desktop` |
| Account passwords and the database key                                      | The system keyring, under the name "HankoMail" | `secret-tool clear service HankoMail`         |

`secret-tool` is in the package `libsecret-tools` (Debian, Ubuntu) or
`libsecret` (Fedora). Without it, open "Passwords and Keys", search for
"HankoMail" and delete the entries.

This deletes only the copy on this computer: your mail stays on your mail
servers. The database cannot be read without the key from the keyring, so once
the keyring entries are gone a leftover database file is unreadable anyway.

If you ran `scripts/install-launcher.sh` from a source checkout, undo it with
`sh scripts/install-launcher.sh remove`.

## Adding your mail

- **Gmail:** choose Google, enter your address, and select **Sign in with Google**.
  Your browser opens Google's sign-in and consent page. An app password remains
  available as an optional fallback for accounts that support it.
- **Outlook, Hotmail, Live and Microsoft 365:** choose Outlook, enter your address,
  and select **Sign in with Microsoft** to continue in your browser.
- **Any other account:** enter your address and password; the server names are
  guessed from the address and can be corrected.

Both providers use OAuth 2.0 authorization code with PKCE. Refresh tokens and
passwords stay in the system keyring; access tokens stay in memory.

Browser sign-in needs this build's provider registrations. If a provider is not
configured, the dialog points to **Settings → Accounts → Sign-in setup**, where
you can enter your own desktop client. Maintainers can include clients at build
time so users do not need to configure anything. See
[Google and Microsoft sign-in setup](docs/oauth-setup.md) for registrations,
build variables, consent requirements and testing.

## Features

<table>
<tr>
<td width="46%"><img src="docs/features/ai.jpg" alt="A suggested shorter rewrite of a reply, with Use draft, Try again and Discard."></td>
<td>

**Writes with you**

"Write for me" turns a few words into a reply or a new mail. Select text to have it rewritten, and see the change before you keep it. "Summarise" puts a long conversation into a few lines. Optional, with a model of your own, and every request is listed with the exact text that was sent.

</td>
</tr>
<tr>
<td width="46%"><img src="docs/features/accounts.png" alt="The sidebar with All inboxes and three accounts"></td>
<td>

**All your accounts, one inbox**

Gmail and any IMAP account side by side. "All inboxes" shows every account's mail together; star the folders you use most to keep them at the top.

</td>
</tr>
<tr>
<td width="46%"><img src="docs/features/search.png" alt="A question typed in search: an answer from the mail with its sources, and the matching messages below"></td>
<td>

**Search that reaches back years**

Every message is indexed on your computer, however old. Narrow by account, attachment or date, or type `from:`, `subject:`, `has:attachment`, `before:2024-01-31`. Text that is not downloaded yet can be searched on the server.

</td>
</tr>
<tr>
<td width="46%"><img src="docs/features/phishing.png" alt="A message with a warning listing three reasons it is suspicious"></td>
<td>

**Warns you before you click**

A message is flagged when your mail server could not confirm the sender, when the name claims to be a company the address does not belong to, when a link shows one site but leads to another, or when an address imitates a known one with look-alike letters. One click blocks the sender.

</td>
</tr>
<tr>
<td width="46%"><img src="docs/features/trackers.png" alt="A mailing with trackers removed and an Unsubscribe button"></td>
<td>

**Removes trackers, offers unsubscribe**

Hidden images that report when you open a message are removed, and tracking codes are stripped from links. Pictures from the internet load only when you ask. Mailings get an Unsubscribe button that sends the request for you.

</td>
</tr>
<tr>
<td width="46%"><img src="docs/features/writing.png" alt="The composer with a message being written"></td>
<td>

**Write with less friction**

Rich text, signatures (with a picture if you like), attachments, send later, and a few seconds to undo a send. Drafts are saved as you type and kept on the server. A quick reply box sits under every message.

</td>
</tr>
<tr>
<td width="46%"><img src="docs/features/organise.png" alt="The Move to picker with the folders of two accounts and the labels"></td>
<td>

**Keep on top of it**

Archive, delete and snooze are one click. Move by menu or by dragging onto a folder, mark with colours, pin, flag, set rules for new mail, and undo any of it.

</td>
</tr>
<tr>
<td width="46%"><img src="docs/features/privacy.png" alt="Settings, AI privacy: what is never sent to a model"></td>
<td>

**Private, and you can check**

Mail is stored in an encrypted database; passwords stay in the system keyring. Every protection has a switch, and the two requests HankoMail makes for itself, the daily usage count and the check for a new version, can both be switched off.

</td>
</tr>
<tr>
<td width="46%"><img src="docs/features/../welcome.png" alt="Adding an email account: Google, Microsoft or any other"></td>
<td>

**Set up in a minute**

Choose Google or Microsoft and finish in your browser, or any other provider by IMAP and SMTP, with the servers filled in from the address. Light and dark themes, Inter or your system's font, four text sizes, and a tray icon that keeps new-mail notifications coming.

</td>
</tr>
</table>

## Fast

Measured on this project's own benchmarks, on an encrypted mailbox of 200,000
messages (Intel Core Ultra 7 155H laptop, Ubuntu 26.04):

|                                                   |                                                |
| ------------------------------------------------- | ---------------------------------------------- |
| Start the app until the inbox is on screen        | **0.6 s**                                      |
| Open a folder                                     | **0.1 ms**                                     |
| Open a message                                    | **0.05 ms**                                    |
| Search for a word found in a few hundred messages | **30 ms**                                      |
| Search for a word found in most of the mailbox    | 185 ms                                         |
| Sync from a local server                          | 2,750 headers and 540 message texts per second |
| Processor use while idle in the tray              | 0.2% of one core                               |
| Memory with the inbox open                        | 288 MB, mostly the system web view             |
| Download                                          | 14 MB                                          |

Folder and message times are the database work in the Rust engine; drawing
them on screen comes on top. Start-up, memory and idle use were measured on a
50,000-message mailbox.

Method, all numbers and how to rerun them: [docs/benchmarks.md](docs/benchmarks.md).

## Privacy

HankoMail has no server of its own that sees your mail. It talks to your mail
servers, and to nobody else unless you ask (showing remote images, signing in
with Google, unsubscribing).

The AI features are off until you switch them on. Then the text you ask about,
and only that, goes to the model you chose, with personal details masked first:
to the server you entered, and nowhere else.

Two requests go to the project itself, and both can be switched off:

- **Anonymous usage count**, only if you choose it. Once a day the app sends
  one request so the project can count how many people use it. It carries the
  app version, the kind of package and system, and nothing that identifies you;
  the server keeps only totals. It is off until you switch on "Count this
  installation" in Settings → Storage & sync; nothing is sent before that.
- **Looking for a new version**, on unless switched off. A few times a day the app downloads one small
  public file from `packages.hankomail.app` that names the newest version. The
  request carries nothing about you or your computer, not even the version you
  have. Switch it off with "Check automatically" in Settings → About HankoMail.

Every request the app makes is listed in [PRIVACY.md](PRIVACY.md).

## Built with

| Part                                                                 | What it does                                             | Why                                                                      |
| -------------------------------------------------------------------- | -------------------------------------------------------- | ------------------------------------------------------------------------ |
| **Rust**                                                             | The engine: sync, parsing, search, sending, encryption   | Memory-safe and fast, with no pauses for garbage collection              |
| **Tauri 2**                                                          | The window, using the system's WebKitGTK                 | No bundled browser engine, so the download is about 14 MB                |
| **SQLite + SQLCipher + FTS5**                                        | Local storage, encrypted, with full-text search          | One file, no database server, search that stays quick on large mailboxes |
| **tokio, async-imap, lettre, mail-parser, ammonia, rustls, keyring** | Mail protocols, parsing, HTML cleaning, TLS, credentials | Small, focused Rust libraries                                            |
| **React 19, TypeScript, Vite, Tailwind CSS 4, zustand, TipTap**      | The interface                                            | Quick to build and change                                                |

## How it works

The interface never touches the network or the database. It calls commands in
the Rust engine and listens for events; everything it shows is read from the
local database, which is why lists and messages appear at once.

For each account a background task keeps that database in step with the server:

1. Send the changes you made (moves, flags, drafts), queued if you were offline.
2. Fetch the folder list, then every folder's headers and flags, inbox first.
3. Download the text of the newest messages straight away, the rest in the background.
4. Wait for the server to announce new mail (IMAP IDLE), which arrives within a second or two.

Mail HTML is sanitised in Rust, then shown in a sandboxed frame with scripts off
and network access blocked until you choose "Show images".

```
src/                 interface (React, TypeScript), in layers that import only downwards
  design/            the design tokens (colours, type, radii) from Figma
  ui/                the controls: buttons, fields, menus, rows, the mail frame's pieces
  patterns/          parts built from controls: list header, toolbar, empty states, pickers
  features/          the screens: folders, list, reading, composer, Ask Hanko, search, settings, set-up
  app/               the window: shell, panes, keyboard, the design screens for the tests
  state/             the store, one slice per concern; the only users of backend/
  backend/           the only place that calls the engine; sample mail for `pnpm dev`
  lib/               pure helpers, imported by any layer, importing none
src-tauri/src/       engine (Rust); docs/engine-architecture.md says where code goes
  commands/          the commands the interface calls, one file per domain
  sync.rs imap.rs    keeping the local database in step with the server
  db/                all the SQL, one file per concern
  parse.rs           reading and cleaning mail
  smtp.rs oauth/     sending, Google and Microsoft sign-in
stats/               the usage counter (Cloudflare Worker)
website/             hankomail.app (Astro)
```

## Tests

```bash
scripts/check.sh
```

The interface's whole check, stopping at the first failure: typecheck, unit
tests, the layout rules (`node scripts/check-ui.mjs`), unused exports and the UI
tests. The UI tests open every screen of the design in Chromium and compare it
with the Figma frame in light and dark (geometry, styles and pixels), then check
behaviour, keyboard use and accessibility (`pnpm test:ui`).

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

The end-to-end tests run against a local Dovecot mail server (needs Docker):

```bash
sh tests/mail-server.sh
```

```bash
HANKOMAIL_TEST_IMAP=127.0.0.1:3143 HANKOMAIL_TEST_SMTP=127.0.0.1:3025 cargo test --manifest-path src-tauri/Cargo.toml
```

`pnpm dev` runs the interface in a browser on sample mail, with no mail server
and no desktop app. `node scripts/screenshots.mjs` takes every picture in this
README from it, including the cover.

## Contributing

Bug reports, fixes and ideas are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md)
for how to build, test and send a change, and [SECURITY.md](SECURITY.md) for
reporting a vulnerability privately.

## Known limits

- Windows and macOS are newer than Linux and less tested: Windows was tried on
  Windows 11, macOS on an Intel Mac only. Their installers are not signed with
  a certificate yet, so both systems warn on first start.
- Google browser sign-in requires a configured Desktop app client. Public
  distribution with Gmail access may require Google's restricted-scope
  verification; a development client can be tested with its listed test users.
  Adding client credentials does not grant provider approval. See
  [sign-in setup](docs/oauth-setup.md).
- Outlook sign-in is new. A work or school account may answer "needs admin
  approval": the organisation's administrator has to allow HankoMail once, or you
  enter a client ID from your own organisation in Settings, Accounts. Some
  organisations switch off sending over SMTP, which HankoMail uses.
- Categories, pins and snoozes are stored on this computer, not on the server.
- Server-side search understands plain ASCII words only.
- HTML mail is always shown on a white background, also in the dark theme.
- Blocking a sender moves their mail when HankoMail syncs, so it only works while the app runs.
- No Flatpak yet.

## Licence

[GPL-3.0-or-later](LICENSE). The name "HankoMail" and the logo are not covered by either licence;
see [TRADEMARKS.md](TRADEMARKS.md). Third-party components are listed in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
