# Changelog

## 0.12.2

- An account that stopped syncing says why in Settings, and can sign in again from there.
- The Linux AppImage can be updated with AppImageUpdate.

## 0.12.1

- HankoMail starts on Linux without a system keyring. It used to quit before showing a window; now it opens, keeps nothing after you quit, and says how to keep your mail (start GNOME Keyring or KWallet). If it cannot start for another reason, the window says why.
- Ctrl+R (⌘R on a Mac) checks for new mail. Reply is now R, Reply all Shift+R or A, and F also forwards. New shortcuts: Ctrl+, for Settings, Ctrl+J for Ask Hanko, Ctrl+1 and Ctrl+2 for mail and the calendar, B to snooze, Ctrl+Shift+V to move to a folder, and # to delete.
- Maximising Ask Hanko gives it the room of the reading pane on smaller screens too; the message list keeps its width.

## 0.12.0

- Not junk: in Junk, the More menu can move a message back to the Inbox. Its sender is unblocked, and Outlook is told the message is not junk.
- In-app updates: HankoMail shows when an update is available and saves your drafts before restarting.
- Ask Hanko keeps its progress across restarts and shows each stage of long questions.
- Sync is more reliable: deleted, moved and sent mail no longer comes back or doubles, drafts and queued sends survive interruptions, and failed sign-ins retry.
- Fixes: focused mail stays visible in All inboxes, snoozed pins stay hidden, and locally saved drafts open offline.

## 0.11.0

- Today plans your day: it fits work sessions into the free time between meetings, picks up drafts you left, tracks replies you are waiting for and tasks that are blocked, and keeps meeting notes with their event. It works without AI; with AI on, it can suggest priorities that cite their mail, and an optional daily briefing. Today now shows at once and loads mail and meetings in the background.
- Ask Hanko can check what your subscriptions cost, and match invoices, receipts and payments in financial reports. An invoice that matches more than one payment stays out of the totals, and a skipped document says why. Scanned invoices are read only with your approval, and their figures are confirmed before they count.
- Today and search work before AI is set up, and Ask Hanko offers help connecting a model server.
- A translated message can be translated again, into the same language or another one.
- Mail stays responsive during a sync, and mail that is already on this computer is not downloaded again.

## 0.10.0

- Today: one page with what needs you. Your move lists mail from people that nobody has answered yet, Their move lists your reminders, and every deadline and meeting is there; a meeting opens in the calendar.
- Screener: people who write to you for the first time wait in the Screener, with their address and a warning when the sender may be forged; choose Allow, Block or Decide later.
- Other is sorted into Newsletters and Notifications. A sender's mail is one row with a count that opens into its messages, and Mark all read, Archive all and Delete all act on all of it. Newsletters and Notifications can also have views of their own, under All inboxes; Settings, Mail can switch the sorting off, and each section of the Other tab can be closed.
- Notifications: choose what you are notified about, and mark priority senders, whose mail always shows in Focused. Clicking a new-mail notification opens that message, on Linux, macOS and Windows.
- New ways to keep track: set mail aside without picking a time, set a deadline on a message, and have HankoMail remind you if nobody replies. Templates can have fill-ins.
- Send to: post a message to a web address you added in Settings; the preview shows exactly what goes, and where.
- AI: suggested replies are written as mail from a person arrives. A message can be translated into another language, keeping its formatting; right-to-left languages read right to left. With Thinking set to "Only when planning", a translation is faster.
- Archiving or moving several messages now asks first and says how many it affects, as Delete does. Archive on a Gmail account moves mail to All Mail.
- Accounts can sign in with a username that is not the email address, for incoming and outgoing mail.
- Mail rows keep their top line on one line, with shorter dates for older mail, and a short list goes on loading older mail until it is full.
- Fixes: a first sync that was cut short finishes at the next start without treating old mail as new; Send to places are kept after a restart; Undo send also removes the message's reply reminder.

## 0.9.5

- AI: save several model servers, each with its own key, and switch between them in AI & privacy or right in Ask Hanko, without typing the key again. Each one keeps its own Thinking choice. Requests go only to the one in use.
- Ask Hanko works with models that refuse tools while thinking, such as OpenAI's reasoning models, and with servers that ask for their Responses endpoint.

## 0.9.4

- Ask Hanko: the answer comes in the language of your question, shows as it is written along with what Hanko is doing, and its sources open their message; "Draft reply from this" works again. A new Thinking setting in AI & privacy makes answers faster, and sums over many messages, such as what you paid in a month, need far fewer steps.
- Accounts: when the network is down, an account says "Not syncing" instead of asking you to sign in again.
- Privacy: "Hide images from the internet" can now be switched off, to load images in all mail. Mail in Junk and from senders that may be forged still asks first.

## 0.9.3

- Outlook: when Microsoft does not say which address you signed in with, as can happen after a passkey sign-in, HankoMail asks for your Outlook address instead of stopping.
- Linux: if the program that reads attached files crashes, it leaves no copy of its memory, and so of the file, with the system's crash reporter.

## 0.9.2

- Pictures a sender puts inside the mail itself, such as a logo, now show; before, only their alt text did. They need no network request. Mail that lost such a picture is downloaded again once.

## 0.9.1

- Mail shows the calendar's next events in a slim bar over the list; click one to open it in Calendar. The bar takes at most half the window, and is hidden when nothing is coming up.
- A + beside them, and on the Calendar tab, makes a new event without leaving your mail.

## 0.9.0

- Calendar: your Google, Outlook and CalDAV calendars beside your mail, in day, week, month and agenda views. It is off until you switch it on for an account in Settings, Accounts.
- Create, change, delete and answer events. Click an empty spot in the week or month to make an event at that time.
- The new event dialog shows the day beside it, notes an overlap, and lets you drag the event to another time.
- An event shows its meeting link and guests; answer Yes, Maybe or No, or reply to the organiser.
- Reminders before an event starts, with a switch per account in Settings, Notifications.
- Events are kept in the same encrypted database as your mail, and calendar data never goes to an AI model.

## 0.8.2

- Opening or saving a file from the viewer uses the copy that is already there; before, the whole message was downloaded again.
- Opening an attached file after a quiet period no longer waits up to two minutes on a connection to the mail server that has died: HankoMail notices within seconds and connects again.
- "Open in another app" is now called "Open in Default App".

## 0.8.1

- In the dark theme, mail shown on a white sheet has space around it; before, its text touched the edges.

## 0.8.0

- Attached files open when clicked. PDF, Word, Excel and web page files open inside HankoMail, read by a separate process that the system cuts off from your files and the network. Scripts in them do not run and remote pictures stay hidden.
- Save is in the viewer too, and so is "Open in another app" for the file types that are safe to hand over; a web page can only be saved.
- A reply written by the AI can look facts up in your mail, if you switch that on; it is off. The AI can only read, your never-send list still holds, and you see the reply before it is sent.
- With the preview of AI requests on, pressing Enter on an instruction no longer closes the review window at once.

## 0.7.1

- Earlier messages of a conversation open when clicked, with their whole text and attached files. Each shows its own warnings, and its images stay hidden until you ask for them.
- A warning on a message no longer switches AI off for it: "Use AI anyway" lets a summary or a reply go, for that message until the app is closed. Your never-send list, sign-in codes and encrypted mail are still always held back.

## 0.7.0

- Ask Hanko answers from the whole mailbox instead of six messages: your model searches, counts, adds up and opens mail with tools that run on your computer, and the answer names the messages it came from.
- Answers are formatted, with lists and tables. A figure that was not found in the mail is marked, and "Keep going" carries on a question that ran out of requests.
- With the preview on, each request of a question is shown before it goes; you can send it, stop, or allow the rest of that question.
- Search finds the text in attached PDF, Word, Excel, OpenDocument spreadsheet, CSV, HTML and text files. It is read on your computer. The files of older mail can be downloaded for this too, between dates you choose.
- The AI can read attached files for your questions, if you switch that on; it is off.
- Names written in Persian, Hebrew, Chinese and other scripts without capital letters are hidden from the AI server too; before, they were sent as they are.
- Work in the background is shown with how far it is, and no longer holds up the app.
- Security update of the library that sends mail.

## 0.6.1

- Sending works through a server whose own certificate you trusted, such as Proton Mail Bridge; before, it kept ending in a certificate error.
- The question whether to trust a certificate says if it is for incoming or outgoing mail, and shows a certificate used for both once.
- The message list no longer mixes up its day headings when sorted by sender, subject, size or flag.

## 0.6.0

- The mail list's header is as in Outlook: Focused and Other tabs, then Jump to, Filter (unread, flagged, to me, has files) and Sort (date, from, subject, size, flag; oldest or newest on top).
- The … menu above the list tells how many messages are unread and when mail was last checked.
- A message read under a filter stays in the list until another message is opened, also after the filter is removed.
- The sidebar has Favorites for the views across all accounts, and each account opens to its own Inbox, Junk, Drafts, Sent, Trash, Archive and folders, with unread counts.
- A selected message's quick actions take the place of its time instead of covering it.

## 0.5.0

- The composer's tools are as in Gmail: a formatting bar (font, size, bold, italic, underline, colour, alignment, lists, indent, quote, remove formatting), a link pop-over, an emoji picker with search, photos in the text, a signature menu, and more options with plain text mode, spell check and print.
- Help me write can be hidden and shown; press / in an empty message to open it, with back and forward steps beside it.
- Text runs right to left or left to right on its own, paragraph by paragraph, also in the mail that is sent.
- AI & privacy has a History tab: every request of the last 30 days by day, filtered by what was sent or held back and by kind, and a sent request opens to show exactly what left this computer.

## 0.4.0

- POP3 accounts: mail is downloaded over TLS and kept here; deleting here can also delete it on the server, if you choose.
- A server with its own certificate can be trusted when adding an account, after a warning that shows its fingerprint.
- Adding an account is calmer: each server is its address and port, with IMAP or POP3 and TLS or STARTTLS as one quiet line under it, and the window can be moved and closed.
- Drop-down menus look and work like the app's other menus, also inside dialogs.
- Error banners show an alert icon.

## 0.3.1

- Gmail accounts can be added with an app password, from a link under the providers.
- Windows and signed Mac release builds work again.

## 0.3.0

- Categories sync with Gmail as labels and with Outlook through Microsoft Graph.
- Accounts are named after the person, and the From row shows the name recipients will see.
- Opening another message starts the reading pane at its top.
- The composer's other changes open beside the chevron that opens them.
- Startup stays quick as the mailbox grows.
- Menus and pop-ups no longer draw stray scrollbars.
- Windows builds are packaged for the Microsoft Store; Mac builds are signed and notarized.

## 0.2.1

- The reading pane has a quieter header, with the sender's details one click away.
- Images from the internet stay hidden until you show them; trackers stay blocked either way.
- Always show images from a sender your mail server confirmed, Microsoft accounts included.
- Mail keeps its own layout and spacing while trackers are removed.
- The app opens on All inboxes.
- Menus and pop-ups close when you click elsewhere.
