# Privacy

HankoMail keeps your mail on your computer. The mail app has no HankoMail account and no HankoMail server that sees your mail.

## Every network request the app makes

| Request | When | To whom |
|---|---|---|
| Reading and sending mail | Always, for the accounts you add | Your own mail servers (IMAP or POP3, and SMTP) |
| Reading the files attached to older mail | Only if you switch it on: older mail is then downloaded again in the background, for the dates you set, so that search finds the text of its files; at most 500 MB a day for each account | Your own mail servers |
| Google sign-in | When you choose "Sign in with Google", when an access token needs renewal, and when you remove that account, to cancel its access | Google |
| Microsoft sign-in | When you choose "Sign in with Microsoft" and when an access token needs renewal | Microsoft |
| Remote images in a message | Only when you click "Show images", or for senders you chose to always allow | The server named in the message |
| Unsubscribe | Only when you confirm "Unsubscribe" on a mailing | The sender's unsubscribe address |
| Opening a link | When you click one | Your browser opens it |
| Looking for a new version | A few times a day, unless switched off | GitHub (this project's releases) |
| Installing an update | Only when you click "Install and restart" (AppImage, Windows, macOS) | GitHub (this project's releases) |
| A summary, a draft, a rewrite or an answer from a model | Only if you entered a model server in **Settings → AI**, and only when you ask for one | The model server you entered |
| Downloading a model for search by meaning | Only when you choose a model under **Settings → AI → Search by meaning** and click "Download" | Hugging Face (`huggingface.co` and its download servers under `hf.co`) |
| Search by meaning through a server | Only if you chose a server for it instead of a model on your computer, and agreed to what it is sent; from then on in the background, and with each question that is answered or listed from your mail. The "Test" button sends one made-up sentence | The server you entered for it |

Nothing else. No usage counting, no analytics library, no crash reporter.

**Looking for a new version** downloads one small public file, `latest.json`, that says which version is the newest. The request carries nothing about you or your computer: no identifier, not even the version you have. Switch it off with **Settings → About HankoMail → Check automatically**. An update the app installs itself must carry a signature made with the HankoMail update key, or it is refused.

## Google user data

This section describes how the HankoMail app accesses, uses, stores and shares Google user data when you add a Gmail account with "Sign in with Google". HankoMail is a mail program that runs on your own computer. It is an open-source project, and its source code is public at [github.com/mhosseinab/hanko-mail](https://github.com/mhosseinab/hanko-mail).

### What Google user data HankoMail accesses

With your permission, HankoMail asks Google for the Gmail scope `https://mail.google.com/`, and no other scope. Through it the app accesses:

- your Gmail messages: senders, recipients, subjects, dates, text and attachments
- your Gmail folders and labels, and whether a message is read, starred, a draft or deleted

It requests no access to your profile, contacts, calendar, Drive files or photo library.

### How HankoMail uses Google user data

HankoMail uses this data only to work as your mail program:

- to download your mail to your computer and show it to you
- to search your mail, on your computer
- to send the messages you write, and to save your drafts
- to apply the changes you make: mark as read, star, move, archive, delete
- to protect you while you read: removing tracking pixels, warning about suspected phishing, and showing whether a sender was confirmed

All of this happens on your computer, the reading of attached files included, with one exception that is off unless you switch it on: the AI features described under "The optional AI features" below. HankoMail does not use Google user data for advertising, for profiling, for market research or for any purpose other than these features.

### How Google user data is shared, transferred or disclosed

HankoMail does not share, transfer, sell or disclose Google user data to anyone, with one exception that you set up and start yourself: when you have switched the AI features on and ask for a summary, a draft or an answer, the text of the messages concerned is sent to the model server you entered; and when you have chosen a server for search by meaning and agreed to what it is sent, the text of your mail is sent to that server.

- Your mail travels directly between Google's servers and your computer. There is no HankoMail server in between, and the developer of HankoMail has no access to your mail, your address or your sign-in.
- No Google user data is included in the check for a new version, described above.
- Data leaves your computer only when you ask for it yourself, or through the server for search by meaning if you chose one: when you send a message, it goes to Google's mail server for delivery; when you click "Show images", your computer loads the pictures from the servers the message names; when you confirm "Unsubscribe", a request goes to the mailing's sender; when you have switched the AI features on and ask for a summary, a draft or an answer, the text of the messages concerned goes to the model server you entered, with names, email addresses, phone numbers, bank and card numbers replaced by placeholders. A server for search by meaning receives the text of your mail in the background, masked in the same way, from the moment you agree until you switch it off.
- No person other than you reads your mail.

### How Google user data is stored and protected

- Your mail is stored only on your computer, in a database encrypted with SQLCipher (AES-256). The key of that database is kept in your system's password store (the Secret Service keyring on Linux, the Keychain on macOS, the Credential Manager on Windows).
- Google refresh tokens are kept in the same system password store, never in HankoMail's own files. Access tokens and the identity response are kept in memory.
- Connections to Google use TLS encryption. HankoMail never sees your Google password: you enter it in your browser, on Google's own page.
- Attachments you open are written to a temporary folder readable by you only, which is emptied after 30 minutes and when HankoMail quits.

### How long Google user data is kept, and how to delete it

- Your mail stays in the database on your computer for as long as the account is added to HankoMail, so that you can read and search it without a connection.
- To delete it, remove the account in Settings → Accounts. This deletes the local copy of the account's mail and its sign-in token from your computer, and asks Google to cancel the token so that it stops working.
- You can also withdraw HankoMail's access at any time in your Google account, under [Third-party apps and services](https://myaccount.google.com/connections).
- Before you uninstall HankoMail, remove your accounts in Settings → Accounts, so that their sign-in tokens are deleted and cancelled as described above.
- Uninstalling HankoMail and deleting its data folder removes the mail it stored. On Linux the folder is `~/.local/share/org.hankomail.app/`. The sign-in tokens of accounts you did not remove, and the key of the database, are not in that folder: they stay in your system's password store under the name "HankoMail". Delete those entries there (Passwords and Keys on Linux, Keychain Access on macOS, Credential Manager on Windows), or withdraw HankoMail's access in your Google account as described above.
- Because the developer never receives your data, there is nothing held elsewhere to delete. For questions about your data, open an issue at [github.com/mhosseinab/hanko-mail/issues](https://github.com/mhosseinab/hanko-mail/issues).

### Limited Use

HankoMail's use and transfer of information received from Google APIs to any other app adheres to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.

HankoMail does not use Google user data, or data obtained through Google Workspace APIs, to develop, improve or train artificial intelligence or machine learning models, and does not transfer it to anyone for that purpose. The optional AI features send text to the model server you chose only to produce the result you asked for. What that server keeps, and whether its provider uses it for training, is governed by your own agreement with that provider; HankoMail has no part in it.

### Changes

If the way HankoMail uses Google user data changes, this page is updated first, and the app asks for your consent again before using the data in a new way. The AI features are such a change: they stay off until you read what they send and switch them on, in Settings, AI. Last updated: 12 December 2026.

## Microsoft account data

When you add an Outlook account, you sign in with Microsoft in your browser. HankoMail requests delegated IMAP and SMTP access, Microsoft Graph `Mail.ReadWrite` and `MailboxSettings.Read` for categories, `offline_access` to renew access, and `openid email profile` to check the signed-in account. It receives identity claims such as the account's email address or username, to sign in to the mailbox under the name Microsoft's mail server knows it by and to notice a sign-in to a different account. Access to the mailbox is checked separately over IMAP before the account is saved. Microsoft Graph is used only for categories: HankoMail reads your category names and which messages carry them, and sets the categories you choose on a message, found by its Message-ID. It does not fetch a profile picture. It is handled in the same way as described above for Google: the mail goes directly between Microsoft's servers and your computer, it is stored only in the encrypted database on your computer, refresh tokens are kept in your system's password store while access tokens stay in memory, and nothing is shared with anyone or used for advertising or for training AI models. Removing the account in HankoMail deletes its mail and token from your computer. You can withdraw access in your Microsoft account, under apps and services with access.

## The optional AI features

HankoMail can summarise a conversation, draft a reply or a new mail from a short note, rewrite text you select, and answer a question from your mail. These features are off. They work only after you switch them on in **Settings → AI**, and enter a model server that speaks the OpenAI API, with your own key. HankoMail offers no model and no AI service of its own.

- **Nothing is sent on its own,** except to a server you chose for search by meaning, see below. A request goes out only when you click "Summarise", press "Write" or "Change", or press Enter on a question. Before it goes, the app shows you the exact text, unless you switched that off.
- **To whom.** Only the server you entered. The key is kept in your system's password store. Plain `http://` is accepted only for a server on your own computer.
- **What is held back, always.** Mail from senders, domains, folders or accounts on your never-send list; mail with a sign-in code or a password reset; encrypted mail; mail that carries a warning.
- **What is cut or masked, always.** Quoted earlier messages and signatures are cut, and so is the part of every link after its question mark, where mailings put the codes that say who clicked. Names, email addresses, phone numbers, bank account and card numbers are replaced by placeholders such as `[NAME_1]` and put back into the answer on your computer. This is done on your computer without a model: addresses and numbers are found by their shape, and names are those of the people you have exchanged mail with. A name nobody wrote to you under is not found, and nothing hides what a message is about.
- **What is sent.** For a summary or a reply: the last messages of that conversation. For a new mail: your note and the recipients' names. For a rewrite: the selected text. For a question about all your mail: first the question, with your earlier questions in the same chat but never the answers to them, so the model can say what to search for. The search, and any list or count it leads to, is then done on your computer and sends no mail. Only when the answer has to be read from the mail itself do messages go to the model, with the question and those earlier questions: the six that match best. If you switched off the preview of requests, the app reads further without asking: when those six do not hold the answer, the next best follow, six at a time, up to 30 messages in all; when the question asks for amounts, every message that matches is read, up to 100. You can switch this off under **Settings → AI → What may be sent**, **Read more mail without asking**. For a question about the open conversation: six messages of that conversation and no other mail, with the same questions. When more messages match than were read, you can have all of them read. The app then first tells you how many messages would go, in how many requests and to which server, and sends them only when you agree; what is held back or masked stays so. What the model finds in them is then sent back to it with the question, to word the answer; when a lot is found, that takes a few further requests, which shorten it first. What the memory holds about a person goes along when that person is in the conversation, and what it holds about you goes along with every reply and new mail written for you. The memory is a list of short notes kept encrypted on your computer and nowhere else. A note is added when the model, in the same answer as a draft, names something lasting that your instruction revealed, such as "signs off with first name"; in the same way it can drop a note your instruction shows to be no longer true. You see each change, can undo it, and can switch this off under Settings, AI, Memory.
- **Attached files.** The text of attached PDF, Word, Excel, OpenDocument spreadsheet, CSV, HTML and text files is read on your computer, in a separate process with limits on its time and memory, and kept in the encrypted database, so that search finds it. It is never sent to a model server unless you switch on **Let the AI read attached files**, which is off. When it is on, only the passages that match your question go along, or the whole text of a document you ask for, as far as a request has room (about 12,000 characters), from mail that is not held back, masked like the mail itself and shown in the text you see before it goes.
- **Search by meaning.** It finds mail that says the same thing in other words, for questions about your mail. It is off, and needs a model that you choose. A model on your computer is downloaded once, after you are shown its size; the request says nothing about you, the file is checked before it is used, and your mail is not sent anywhere. What the model makes of your mail, lists of numbers, stays in the encrypted database. If you choose a server instead, it receives the text of all the mail that is searched, in the background, and the questions you ask. Before that you are shown which server it is, how many messages it would receive and about how much text, and nothing goes before you agree; another address asks again. What is held back above is not sent, and what is masked above is masked. The text of attached files goes to it only if you also agreed to that. You can switch it off, or remove it with everything it stored on your computer. What the server keeps is governed by your agreement with its provider.
- **What you can check.** **Settings → AI → What may be sent** lists every request of the last 30 days with the exact text that was sent. What goes to a server for search by meaning is listed as one line a day, with the number of passages and without their text. The list stays on your computer.

## Never collected

Email addresses, names, subjects, mail text, attachments, contacts, folder names, mail server names, IP addresses.

## Where your data lives

- Mail, the text of attached files, search index, drafts, settings: an encrypted database in `~/.local/share/org.hankomail.app/`.
- Passwords, Google and Microsoft tokens and the database key: the system keyring.
- Attachments you open: a temporary folder, emptied after 30 minutes and when HankoMail quits.

Removing an account in Settings deletes its local mail and its saved password. Nothing changes on the server.
