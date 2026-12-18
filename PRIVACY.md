# Privacy

HankoMail keeps your mail on your computer. The mail app has no HankoMail account and no HankoMail server that sees your mail.

## Every network request the app makes

| Request | When | To whom |
|---|---|---|
| Reading and sending mail | Always, for the accounts you add | Your own mail servers (IMAP or POP3, and SMTP) |
| Reading the files attached to older mail | Only if you switch it on: older mail is then downloaded again in the background, for the dates you set, so that search finds the text of its files; at most 500 MB a day for each account | Your own mail servers |
| Google sign-in | When you choose "Sign in with Google" or switch Calendar on for a Google account, when an access token needs renewal, and when you remove that account, to cancel its access | Google |
| Microsoft sign-in | When you choose "Sign in with Microsoft" or switch Calendar on for an Outlook account, and when an access token needs renewal | Microsoft |
| Google Calendar | Only for accounts where you switched Calendar on: to keep their calendars up to date while HankoMail runs, and when you create, change, delete or answer an event | Google (`www.googleapis.com/calendar/v3`) |
| Outlook calendars | Only for accounts where you switched Calendar on: to keep their calendars up to date while HankoMail runs, and when you create, change, delete or answer an event | Microsoft Graph (`/me/calendars`, `/me/calendarView`, `/me/calendarGroups`, `/me/events`) |
| Your calendar server (CalDAV) | Only for accounts where you switched Calendar on: when you switch it on, to keep their calendars up to date while HankoMail runs, and when you create, change, delete or answer an event | The server your mail domain names, or the one you typed |
| Remote images in a message | Only when you click "Show images", for senders you chose to always allow, or in every message once you switch off "Hide images from the internet" (never in Junk or from a sender whose checks failed) | The server named in the message |
| Unsubscribe | Only when you confirm "Unsubscribe" on a mailing | The sender's unsubscribe address |
| Send to | Only when you pick a place from a message's menu and press Send, after seeing exactly what goes: the subject, the sender and the date, and the text only if you switch it on | The https address you added under **Settings → Mail → Send to** |
| Opening a link | When you click one | Your browser opens it |
| Looking for a new version | A few times a day, unless switched off | GitHub (this project's releases) |
| Installing an update | Only when you click "Install and restart" (AppImage, Windows, macOS) | GitHub (this project's releases) |
| A summary, a translation, a draft, a rewrite, an answer, a scan you approve or a suggested reply from a model | Only if you entered a model server in **Settings → AI**: when you ask for one, and, only if you switch on Suggested replies, in the background as new mail arrives, while the preview of requests is off | The model server you entered; if you saved several, only the one in use |

Nothing else. No usage counting, no analytics library, no crash reporter.

**Looking for a new version** downloads one small public file, `latest.json`, that says which version is the newest. The request carries nothing about you or your computer: no identifier, not even the version you have. Switch it off with **Settings → About HankoMail → Check automatically**. An update the app installs itself must carry a signature made with the HankoMail update key, or it is refused.

**Calendar** is off for every account until you switch it on in Settings → Accounts. For a mail account with a password, unless you typed a server, HankoMail first asks your mail domain at `/.well-known/caldav` where its calendar server is, without your password. It sends the account's password only to that server or to the one you typed, and only after the server's certificate is accepted. Reminders are made on your computer from the calendars it has stored: they make no request.

## Google user data

This section describes how the HankoMail app accesses, uses, stores and shares Google user data when you add a Gmail account with "Sign in with Google", and when you switch Calendar on for it. HankoMail is a mail program that runs on your own computer. It is an open-source project, and its source code is public at [github.com/mhosseinab/hanko-mail](https://github.com/mhosseinab/hanko-mail).

### What Google user data HankoMail accesses

With your permission, HankoMail asks Google for the Gmail scope `https://mail.google.com/` and for the sign-in scopes `openid`, `email` and `profile`. Only if you switch Calendar on for the account, it asks, with a separate permission screen, for the calendar scopes `https://www.googleapis.com/auth/calendar.events` (see, create, change and delete the events on your calendars) and `https://www.googleapis.com/auth/calendar.calendarlist.readonly` (see the list of your calendars). It asks for no other scope. Through them the app accesses:

- your Gmail messages: senders, recipients, subjects, dates, text and attachments
- your Gmail folders and labels, and whether a message is read, starred, a draft or deleted
- your Google account's email address and name, so that you do not have to type them and so that the app notices a sign-in to a different account than the one you chose
- only if you switched Calendar on: the list of your calendars, with their names and colours, and their events: titles, times, places, descriptions, guests and their answers, video call links and reminders

The app reads no other part of your Google profile: it does not use your profile picture. It requests no access to your contacts, Drive files or photo library.

### How HankoMail uses Google user data

HankoMail uses this data only to work as your mail program and, if you switch it on, your calendar:

- to download your mail to your computer and show it to you
- to search your mail, on your computer
- to send the messages you write, and to save your drafts
- to apply the changes you make: mark as read, star, move, archive, delete
- to fill in your address and name when you add the account, and to check that you signed in to that account
- to protect you while you read: removing tracking pixels, warning about suspected phishing, and showing whether a sender was confirmed
- to show your calendars and events, to create, change and delete the events you choose and answer invitations, and to remind you before an event with a notice from your system

All of this happens on your computer, the reading of attached files included, with two exceptions that are off unless you set them up: the AI features described under "The optional AI features" below, and Send to, which sends a message you choose to an https address you added. HankoMail does not use Google user data for advertising, for profiling, for market research or for any purpose other than these features.

### How Google user data is shared, transferred or disclosed

HankoMail does not share, transfer, sell or disclose Google user data to anyone, with two exceptions that you set up yourself. When you have switched the AI features on, the text of the messages concerned is sent to the model server you entered when you ask for a summary, a translation, a draft or an answer, and, only if you switch on Suggested replies, in the background as new mail arrives, while the preview of requests is off; a suggested reply is never sent as mail. For financial reports you can also choose to send unmasked page images to that server after reviewing each document. When you press Send in Send to, the subject, the sender and the date of the message you chose, and its text only if you include it, are sent to the https address you added.

- Your mail travels directly between Google's servers and your computer. There is no HankoMail server in between, and the developer of HankoMail has no access to your mail, your address or your sign-in.
- No Google user data is included in the check for a new version, described above.
- Data leaves your computer only when you ask for it yourself, apart from suggested replies if you switch them on: when you send a message, it goes to Google's mail server for delivery; when you click "Show images" (or have switched off "Hide images from the internet"), your computer loads the pictures from the servers the message names; when you confirm "Unsubscribe", a request goes to the mailing's sender; when you create, change, delete or answer an event, it goes to Google Calendar, and Google tells the event's guests; when you have switched the AI features on and ask for a summary, a translation, a draft or an answer, the text of the messages concerned goes to the model server you entered, with names, email addresses, phone numbers, bank and card numbers replaced by placeholders; if you switched on Suggested replies, new mail from a person goes there in the same masked form as it arrives, while the preview of requests is off; when you press Send in Send to, the subject, the sender and the date of the message, and its text if you include it, go to the https address you added.
- No person other than you reads your mail or your calendars.

### How Google user data is stored and protected

- Your mail, and your calendars and events if you switched Calendar on, are stored only on your computer, in a database encrypted with SQLCipher (AES-256). The key of that database is kept in your system's password store (the Secret Service keyring on Linux, the Keychain on macOS, the Credential Manager on Windows).
- Google refresh tokens are kept in the same system password store, never in HankoMail's own files. Calendar access is part of the same token: Google gives an app one grant for each account. Access tokens and the identity response are kept in memory.
- Connections to Google use TLS encryption. HankoMail never sees your Google password: you enter it in your browser, on Google's own page.
- An attached file you look at in HankoMail is kept in memory only, and forgotten when you close it. Attachments you open in another app are written to a temporary folder readable by you only, which is emptied after 30 minutes and when HankoMail quits.

### How long Google user data is kept, and how to delete it

- Your mail stays in the database on your computer for as long as the account is added to HankoMail, so that you can read and search it without a connection. Calendars and events stay there while Calendar is on for the account.
- Switching Calendar off deletes that account's calendars and events from your computer. Nothing changes in Google Calendar, and the calendar access you gave stays with the account's sign-in, which mail also uses. If you sign in to the mail account again later, the new sign-in covers mail only, and the calendar asks you to reconnect.
- To delete it, remove the account in Settings → Accounts. This deletes the local copy of the account's mail, calendars and events and its sign-in token from your computer, and asks Google to cancel the token so that it stops working, for mail and calendar alike.
- You can also withdraw HankoMail's access at any time in your Google account, under [Third-party apps and services](https://myaccount.google.com/connections). This ends its mail and calendar access together.
- Before you uninstall HankoMail, remove your accounts in Settings → Accounts, so that their sign-in tokens are deleted and cancelled as described above.
- Uninstalling HankoMail and deleting its data folder removes the mail and calendars it stored. On Linux the folder is `~/.local/share/org.hankomail.app/`. The sign-in tokens of accounts you did not remove, and the key of the database, are not in that folder: they stay in your system's password store under the name "HankoMail". Delete those entries there (Passwords and Keys on Linux, Keychain Access on macOS, Credential Manager on Windows), or withdraw HankoMail's access in your Google account as described above.
- Because the developer never receives your data, there is nothing held elsewhere to delete. For questions about your data, open an issue at [github.com/mhosseinab/hanko-mail/issues](https://github.com/mhosseinab/hanko-mail/issues).

### Limited Use

HankoMail's use and transfer of information received from Google APIs to any other app adheres to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.

HankoMail does not use Google user data, or data obtained through Google Workspace APIs, to develop, improve or train artificial intelligence or machine learning models, and does not transfer it to anyone for that purpose. The optional AI features send text to the model server you chose only to produce the result you asked for, or the suggested replies you switched on. What that server keeps, and whether its provider uses it for training, is governed by your own agreement with that provider; HankoMail has no part in it.

### Changes

If the way HankoMail uses Google user data changes, this page is updated first, and the app asks for your consent again before using the data in a new way. The AI features are such a change: they stay off until you read what they send and switch them on, in Settings, AI. The calendar is another: it stays off until you switch it on for an account and give Google its own permission. Last updated: 17 December 2026.

## Microsoft account data

When you add an Outlook account, you sign in with Microsoft in your browser. HankoMail requests delegated IMAP and SMTP access (`IMAP.AccessAsUser.All` and `SMTP.Send`), Microsoft Graph `Mail.ReadWrite` and `MailboxSettings.Read` for categories, `offline_access` to renew access, and `openid email profile` to check the signed-in account. It receives identity claims such as the account's email address or username, to sign in to the mailbox under the name Microsoft's mail server knows it by and to notice a sign-in to a different account. Access to the mailbox is checked separately over IMAP before the account is saved. Only if you switch Calendar on for the account, HankoMail asks, with a separate permission screen, for Microsoft Graph `Calendars.ReadWrite`. Microsoft Graph is used only for categories, for searching your mail on the server and, if you switch Calendar on, calendars: HankoMail reads your category names and which messages carry them, and sets the categories you choose on a message, found by its Message-ID; when you mark a message in Junk as not junk, it reports that message to Microsoft as not junk, found by its Message-ID, so Microsoft's filter learns from it; when a server search has letters outside plain English, which Microsoft's mail server cannot search for, it sends the words to Microsoft's search and receives only the Message-IDs of the messages found; it reads your calendars and their events, and creates, changes, deletes and answers the events you choose; Microsoft tells the event's guests, as Google does. Its calendar access token is kept in memory only. Switching Calendar off deletes that account's calendars and events from your computer; the permission stays with Microsoft until you withdraw it. It does not fetch a profile picture. It is handled in the same way as described above for Google: the mail goes directly between Microsoft's servers and your computer, it is stored only in the encrypted database on your computer, refresh tokens are kept in your system's password store while access tokens stay in memory, and nothing is shared with anyone or used for advertising or for training AI models. Removing the account in HankoMail deletes its mail, calendars, events and token from your computer. You can withdraw access in your Microsoft account, under apps and services with access.

## The optional AI features

HankoMail can summarise a conversation, draft a reply or a new mail from a short note, rewrite text you select, translate a message into a language you choose, and answer a question from your mail. These features are off. They work only after you switch them on in **Settings → AI**, and enter a model server that speaks the OpenAI API, with your own key. You can save several model servers, each with its own key in your system's password store; requests go only to the one in use, and the others are not contacted. HankoMail offers no model and no AI service of its own.

- **Sent when you ask, with one exception.** A request goes out when you click "Summarise" or "Translate", press "Write" or "Change", or press Enter on a question. Before it goes, the app shows you the exact text, unless you switched that off. The one exception is Suggested replies, if you switch them on: see below.
- **To whom.** Only the server you entered. The key is kept in your system's password store. Plain `http://` is accepted only for a server on your own computer.
- **What is held back, always.** Mail from senders, domains, folders or accounts on your never-send list; mail with a sign-in code or a password reset; encrypted mail.
- **What is held back unless you say otherwise.** Mail that carries a warning. For a summary, a translation or a reply you can choose **Use AI anyway** for that one message, which lasts until you close the app. A question never looks into mail whose sender check failed.
- **What is cut or masked in text.** Quoted earlier messages and signatures are cut, and so is the part of every link after its question mark, where mailings put the codes that say who clicked. Names, email addresses, phone numbers, bank account and card numbers are replaced by placeholders such as `[NAME_1]` and put back into the answer on your computer. This is done on your computer without a model: addresses and numbers are found by their shape, and names are those of the people you have exchanged mail with. A name nobody wrote to you under is not found, and nothing hides what a message is about.
- **What is sent.** For a summary or a reply: the last messages of that conversation. For a new mail: your note and the recipients' names. For a rewrite: the selected text. For a translation: the open message, up to its first 12,000 characters, and the name of the language you chose. When the message is written in HTML, its text goes with the names of its tags, such as paragraph, bold or link, so that the translation keeps its formatting; what is written inside the tags, such as link addresses, pictures and styles, stays on your computer and is put back by the app. An address written in the text you read goes with the text, as in any translation. Under **Settings → AI** you can choose **Translate as plain text** to send the words alone. For a question: the question, with your earlier questions in the same chat and the numbers the app gives the messages they were answered from, but never the answers. The model then says what it wants to look up, and the app does that on your computer: it searches, counts and adds up, opens a message or a part of an attached file, or goes through many messages one after another. What it finds is sent back to the model, so that it can look further or answer: lists with senders, dates, subjects and pieces of the messages' text, figures, and the text of the messages it opened or went through. This takes at most 12 rounds per attempt. Going through many messages adds a request for every 12 of them or fewer, up to 600 messages at a time. Mail that is held back cannot be seen by the model in any of this, and the text is masked before it goes. While the preview of requests is on, the app stops before each of these requests and shows you its text; you can send it, stop, or allow the rest of that question. For a question about the open conversation, only the messages of that conversation can be looked up. A reply is written without looking anything up, unless you switch on **Look up facts for a reply**, which is off. When it is on, the model can also search all your mail and open messages while it writes a reply, under the same rules: at most 12 rounds, never mail that is held back, masked, and each request shown first while the preview is on. Its instructions say that only your note decides what is looked up, but a model can be misled by the mail it reads, so read such a reply before you send it. When an older message is not yet complete on your computer, the app can search your own mail server for words the model names, and download what is found; this goes to your mail server and nowhere else. What the memory holds about a person goes along when that person is in the conversation, and what it holds about you goes along with every reply and new mail written for you. The memory is a list of short notes kept encrypted on your computer and nowhere else. A note is added when the model, in the same answer as a draft, names something lasting that your instruction revealed, such as "signs off with first name"; in the same way it can drop a note your instruction shows to be no longer true. You see each change, can undo it, and can switch this off under Settings, AI, Memory.
- **Resuming Ask Hanko.** As a question runs, HankoMail saves completed work in the encrypted mail database on your computer. This includes the question, its mail scope, masking details, excerpts needed for unfinished work, and facts already collected. It keeps up to four unfinished questions. Saved work expires after seven days and is cleaned up when HankoMail next checks for paused questions. The app can retry temporary failures, shorten earlier results or send smaller batches to the same model. Closing the panel lets work continue. After an app restart, sending waits until you choose Resume. The app rechecks mail access and can include a short masked record of previous work. If preview is on, you review requests again. Approvals, credentials and page images are never saved with progress. Completing a question, stopping, starting over or discarding it removes its checkpoint. Clearing chat or removing an account clears saved questions. The separate request history described below still applies.
- **Attached files.** The text of attached PDF, Word, Excel, OpenDocument spreadsheet, CSV, HTML and text files is read on your computer, in a separate process with limits on its time and memory, and kept in the encrypted database, so that search finds it. It is never sent to a model server unless you switch on **Let the AI read attached files**, which is off. When it is on, the model can search that text and open parts of a file for your question, or for a reply that looks facts up, from mail that is not held back. What it opens is masked like the mail itself and shown in the text you see before it goes. The names of attached files are part of the mail and are not covered by this switch.
- **Scanned invoices and receipts.** For financial reports with attachment access on, you can test your model with an image of random digits. If it reads them, you can review and send up to five image-only PDFs as page images to the same server. Images are unmasked and may show personal or banking details. Each document requires separate approval even with request previews off or the rest of the question approved. Nothing runs in the background. Skip any document or check and confirm the figures before they can count. History keeps the request text without the images.
- **Suggested replies.** Off unless you choose them under **Settings → AI**, and only while the preview of requests is off. When this is on, new mail from a person (or only from a priority sender, as you choose) is sent to *your* AI endpoint as it arrives, without asking you each time; there is no new host. At most 20 requests go in an hour, only for mail younger than a day, and never for Junk, Trash, screened mail, bulk mail or mail from you. It is the same request as a reply written from a note, under the same rules: held-back mail, one-time codes, encrypted mail and mail whose sender checks failed are never sent, everything is masked, and each request is listed in AI history as "Reply suggestion". The suggestion is kept on this computer only, never as a draft on your mail server, and goes nowhere unless you use it.
- **Calendar data never goes to the model server.** No calendar, event or reminder is part of any request.
- **What you can check.** **Settings → AI → What may be sent** lists every request of the last 30 days with the exact text that was sent. The list stays on your computer.

## Never collected

Email addresses, names, subjects, mail text, attachments, contacts, calendars and events, folder names, mail server names, IP addresses.

## Where your data lives

- Mail, the text of attached files, search index, drafts, settings, and the calendars and events of accounts where you switched Calendar on: an encrypted database in `~/.local/share/org.hankomail.app/`.
- Passwords, Google and Microsoft tokens and the database key: the system keyring.
- An attached file you look at in HankoMail: in memory only, until you close it.
- Attachments you open in another app: a temporary folder, emptied after 30 minutes and when HankoMail quits.

Removing an account in Settings deletes its local mail, calendars and events, and its saved password. Switching Calendar off deletes only that account's calendars and events. Nothing changes on the server.
