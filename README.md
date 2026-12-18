<p align="center">
  <img src="design/hankomail-logo.png" width="96" height="96" alt="HankoMail logo">
</p>

<h1 align="center">HankoMail</h1>

<p align="center">
  A fast, private desktop email client. Bring your own AI, or none.<br>
  Linux · Windows · macOS · <a href="https://github.com/mhosseinab/hanko-mail/releases/latest"><b>Download</b></a> · <a href="https://apps.microsoft.com/detail/9n8nfhf1g42v">Microsoft Store</a>
</p>

<p align="center">
  <img src="design/figma/inbox.png" alt="HankoMail main window: folders, message list, open conversation">
</p>

- **All your mail in one place.** Gmail, Outlook and any IMAP or POP3 account, with a unified inbox.
- **Your calendars beside your mail, if you want them.** Google, Outlook and CalDAV calendars, with reminders. Off until you switch it on for an account.
- **Stays on your machine.** Encrypted local database, passwords in the system keyring, no HankoMail server.
- **Blocks tracking and flags phishing.** Tracking pixels and link trackers are stripped; spoofed senders and misleading links get a warning.
- **Opens attached files in a sandbox.** A separate, locked-down process reads PDF, Word, Excel and web pages. The window only ever gets pictures and cleaned text.
- **Fast.** 24 MB installer, opens in under half a second, searches 200,000 messages in milliseconds.
- **Optional AI with any model you choose.** Ollama, LM Studio, OpenAI, OpenRouter, or any OpenAI-compatible endpoint. Off by default.
- **Free and open source.** GPL-3.0-or-later.

## Install

**Debian / Ubuntu**: add the apt repository, and updates arrive with your system updates.

```bash
curl -fsSL https://github.com/mhosseinab/hanko-mail/releases/latest/download/hankomail.gpg | sudo tee /usr/share/keyrings/hankomail.gpg > /dev/null
echo "deb [signed-by=/usr/share/keyrings/hankomail.gpg] https://github.com/mhosseinab/hanko-mail/releases/latest/download/ ./" | sudo tee /etc/apt/sources.list.d/hankomail.list
sudo apt update && sudo apt install hankomail
```

**Windows 10/11**: get it from the [Microsoft Store](https://apps.microsoft.com/detail/9n8nfhf1g42v), with no SmartScreen warning.

Everything else is on the [latest release](https://github.com/mhosseinab/hanko-mail/releases/latest):

| Platform | File |
| --- | --- |
| Debian / Ubuntu, without apt | `hankomail_<version>_amd64.deb`, on Arm `_arm64.deb` |
| Fedora | `hankomail-<version>-1.x86_64.rpm`, on Arm `.aarch64.rpm` |
| Any Linux | `hankomail_<version>_amd64.AppImage`, on Arm `_aarch64.AppImage` |
| Arch | AUR: [`hankomail-bin`](https://aur.archlinux.org/packages/hankomail-bin) |
| Windows 10/11, without the Store | `HankoMail_<version>_x64-setup.exe`, on Arm `_arm64-setup.exe` |
| macOS 11+ | `HankoMail_<version>_universal.dmg` |

The macOS app is signed. The Windows installer from the release is not yet, so SmartScreen shows a warning on first run; the Store version has none. [docs/install.md](docs/install.md) explains how to get past it, and also covers uninstalling.

## AI, if you want it

Point it at a model you run or pay for yourself. It can draft replies from a few words, rewrite a selection, summarise long threads, and translate a message into your language with its formatting kept.

Before sending text, HankoMail replaces known names, email addresses, phone numbers and card numbers with placeholders. You can review each request. One-time codes, encrypted mail and anything on your never-send list stay out. Requests go only to the endpoint you set. Scanned pages need separate approval because images can show unmasked details.

<p align="center">
  <img src="design/figma/rewrite.png" width="720" alt="Composer showing an AI-suggested rewrite">
</p>

## Ask Hanko

Choose **This conversation** for a follow-up about the open thread, or **All allowed mail** to search across accounts. Try “How much do I pay for subscriptions each month?” Open the numbered sources to check the receipts behind the answer.

Follow **Find → Read → Check → Answer** in the panel. **Run in background** lets you get back to your inbox while HankoMail stays open. If a request fails or the app closes, choose **Resume** to continue from the last saved batch. **Stop** discards that progress.

<p align="center">
  <img src="docs/assets/ask-hanko.svg" width="900" alt="Ask Hanko finds allowed mail, reads masked batches with your model, checks the evidence locally and saves progress between batches.">
</p>

### How the numbers are checked

The model groups receipts by plan and selects prices found in the mail. HankoMail checks the amounts, looks for later cancellations and adds up confirmed charges on your computer. Each currency has its own subtotal. Annual plans show a monthly equivalent separately. A notice without a price can cancel a plan but cannot add a charge.

<p align="center">
  <img src="docs/assets/ai-subscriptions.svg" width="900" alt="Example with an €8 monthly plan, a €60 annual plan shown separately as €5 per month, a cancellation and an unresolved receipt.">
</p>

For the dedicated reports, ask in English with **All allowed mail** selected. For example, try “Show income, expenses and stated tax for Q3 2026 by payment date.” Ask for **invoice date** to include bills when issued. Check any items marked for review before using the totals. Reports reflect the mail available to HankoMail.

[How Ask Hanko works](https://mhosseinab.github.io/hanko-mail/how-ai-works.html#ask) · [What gets saved](PRIVACY.md#the-optional-ai-features) · [Engine and recovery design](docs/ARCHITECTURE.md#ask-hanko)

## Calendar, beside your mail

Switch Calendar on for an account and its Google, Outlook or CalDAV calendars open next to your mail, in day, week, month and agenda views. It is off until you switch it on.

<p align="center">
  <img src="design/figma/calendar-week.png" width="720" alt="Week view with events from a work and a personal calendar side by side">
</p>

- **Make an event in one click.** Click an empty spot in the week or month and a new event opens at that time.
- **See the day while you plan.** The new event dialog shows the day beside it, notes any overlap, and lets you drag the event to a new time.
- **Answer without leaving the calendar.** An event shows its time, meeting link and guests. Answer Yes, Maybe or No, or reply to the organiser.
- **Reminders on your computer.** Events are stored in the same encrypted database as your mail, and calendar data never goes to an AI model.

<p align="center">
  <img src="design/figma/calendar-new-event.png" width="720" alt="New event dialog with the day's other events beside it and an overlap note">
</p>

## Attached files, opened in a sandbox

An attached PDF is a stranger's file. Click one and HankoMail opens it itself, without trusting it: a process of its own draws each page and hands back a picture. Scripts in the file never run and its links lead nowhere. The viewer writes nothing to disk, and forgets the file when you close it.

Other files open the same way. A Word file or a sheet shows its text and tables, not its exact layout, and macros never run. A web page is cleaned and shown in the same locked frame as your mail: no scripts and no remote requests.

<p align="center">
  <img src="docs/assets/pdf-sandbox.svg" width="900" alt="An attached PDF goes to a separate, locked-down process that draws a page and hands back a picture; its way to your files, the internet and other programs is closed">
</p>

| System | What holds the process |
| --- | --- |
| Linux | The kernel (Landlock and seccomp) refuses it every file, every connection and every other program |
| macOS | The kernel (Seatbelt) refuses it every file, every connection and every other program |
| Windows | An AppContainer without any permission: it cannot reach your files or the network, and can start no other program |

Prefer your own app? "Open in Default App" and "Save" are in the viewer. A web page can only be saved.

## Privacy

HankoMail connects to your mail providers (and their calendar servers, or the one you typed, for accounts where you switch Calendar on) and to nothing else, with two exceptions: things you trigger yourself (loading remote images, signing in, unsubscribing, using your configured AI model) and an update check (a few times a day) that fetches a public `latest.json` and sends nothing about you. You can turn the update check off in Settings → About. Calendar data never goes to the AI model server. The full list of connections is in [PRIVACY.md](PRIVACY.md).

## Known limitations

- **Signing in to Gmail needs an OAuth client.** Official builds include one. If you build HankoMail yourself, add your own in Settings. At some workplaces and schools, an administrator has to approve HankoMail before you can sign in with Outlook. [docs/oauth-setup.md](docs/oauth-setup.md) explains both.
- **Some things you organise stay on this computer.** Categories reach Gmail as labels and Outlook as categories, but not other IMAP servers or POP3 accounts. Pins and snoozes never leave the app, because no provider has a place for them.
- **POP3 accounts see only the inbox.** They connect over TLS only. A message you delete here stays on the server unless you turned on deleting it there too.
- **HTML mail keeps a white background in dark mode.** Mail is shown as its sender designed it.
- **Priority senders, templates, reminders, deadlines and Send to places stay on this computer.** Like pins and snoozes, no provider has a place for them, so other devices don't see them.
- **The Screener works only while HankoMail runs.** Mail from a first-time sender is held back when HankoMail syncs it; on the web and on other devices it shows in the inbox as usual.
- **Only HankoMail knows who you blocked.** The list lives in the app and is applied when it syncs new mail, so until then, mail from a blocked sender still shows in your inbox on the web and on other devices.

## Development

```bash
pnpm install && pnpm dev     # UI in a browser with sample mail
scripts/check.sh             # front-end checks
```

Building, testing and architecture notes: [docs/development.md](docs/development.md). Changes: [CHANGELOG.md](CHANGELOG.md).

## License

[GPL-3.0-or-later](LICENSE). Third-party notices: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md). Inspired by [openwren](https://github.com/VinceGHER/openwren).
