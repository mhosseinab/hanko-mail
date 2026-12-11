<p align="center">
  <img src="design/hankomail-logo.png" width="96" height="96" alt="HankoMail logo">
</p>

<h1 align="center">HankoMail</h1>

<p align="center">
  A fast, private desktop email client. Bring your own AI, or none.<br>
  Linux · Windows · macOS · <a href="https://github.com/mhosseinab/hanko-mail/releases/latest"><b>Download</b></a>
</p>

<p align="center">
  <img src="design/figma/inbox.png" alt="HankoMail main window: folders, message list, open conversation">
</p>

- **All your mail in one place.** Gmail, Outlook and any IMAP or POP3 account, with a unified inbox.
- **Stays on your machine.** Encrypted local database, passwords in the system keyring, no HankoMail server.
- **Blocks tracking and flags phishing.** Tracking pixels and link trackers are stripped; spoofed senders and misleading links get a warning.
- **Fast.** 16 MB installer, opens in under half a second, searches 200,000 messages in milliseconds.
- **Optional AI with any model you choose.** Ollama, LM Studio, OpenAI, OpenRouter, or any OpenAI-compatible endpoint. Off by default.
- **Free and open source.** GPL-3.0-or-later.

## Install

| Platform | Get it |
| --- | --- |
| Debian / Ubuntu | apt repository ([setup](docs/install.md#linux)) |
| Fedora | `.rpm` from the [release](https://github.com/mhosseinab/hanko-mail/releases/latest) |
| Any Linux | [AppImage](https://github.com/mhosseinab/hanko-mail/releases/latest/download/HankoMail-linux-x86_64.AppImage) |
| Arch | AUR: `hankomail-bin` |
| Windows 10/11 | [Installer](https://github.com/mhosseinab/hanko-mail/releases/latest/download/HankoMail-windows-x64-setup.exe) |
| macOS 11+ | [DMG](https://github.com/mhosseinab/hanko-mail/releases/latest/download/HankoMail-macos-universal.dmg) |

The Windows and macOS builds are unsigned, so the first launch shows a warning. [docs/install.md](docs/install.md) explains how to get past it, and also covers uninstalling.

## AI, if you want it

Point it at a model you run or pay for yourself. It can draft replies from a few words, rewrite a selection, and summarise long threads.

Before anything is sent, names, addresses, phone numbers and card numbers are replaced with placeholders, and you can see the exact request. One-time codes, encrypted mail and anything on your never-send list are never sent. Requests go only to the endpoint you set.

<p align="center">
  <img src="design/figma/rewrite.png" width="720" alt="Composer showing an AI-suggested rewrite">
</p>

## Privacy

HankoMail connects to your mail providers and to nothing else, with two exceptions: things you trigger yourself (loading remote images, signing in, unsubscribing) and an update check (a few times a day) that fetches a public `latest.json` and sends nothing about you. You can turn the update check off in Settings → About. The full list of connections is in [PRIVACY.md](PRIVACY.md).

## Known limitations

- Gmail sign-in needs an OAuth client compiled into the build or entered in Settings. Some work or school Outlook tenants need admin approval. See [docs/oauth-setup.md](docs/oauth-setup.md).
- Categories sync as labels with Gmail and as categories with Outlook; on other IMAP servers and POP3 accounts they stay local. Pins and snoozes always stay local: no provider exposes them.
- POP3 accounts download the inbox only, over TLS; mail stays on the server unless you choose to delete it there when you delete it here.
- Server-side search only handles ASCII terms.
- HTML mail always renders on a white background, even in dark mode.
- Blocked senders are only filtered while HankoMail is running.

## Development

```bash
pnpm install && pnpm dev     # UI in a browser with sample mail
scripts/check.sh             # front-end checks
```

Building, testing and architecture notes: [docs/development.md](docs/development.md). Changes: [CHANGELOG.md](CHANGELOG.md).

## License

[GPL-3.0-or-later](LICENSE). Third-party notices: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). Inspired by [openwren](https://github.com/VinceGHER/openwren).
