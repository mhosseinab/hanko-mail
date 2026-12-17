# Plan: Spark features that need no server

Scope: the features Spark has and HankoMail does not, limited to what works on one computer with no
HankoMail server. Spark for Teams (shared inbox, comments, shared drafts, assigning, share links,
delegation) and read receipts are out: both need a server, and read receipts are the tracking that
HankoMail strips from mail.

Like pins and snoozes today, everything below stays on this computer. It does not reach the phone
or another computer, and the README's "Known limitations" says so for each feature as it ships.

## What was checked and is already there

| Spark | HankoMail today | Where |
| --- | --- | --- |
| Smart Notifications (people only) | With Focused on, only Focused mail is announced | `src-tauri/src/arrivals.rs` `note()` |
| Smart Inbox | Focused / Other, per-sender "always Focused / Other" | `arrivals.rs`, `db::set_sender_focus` |
| Snooze, Pin, Send Later, Undo send | Yes | `db/messages.rs`, `outbox.rs`, `SnoozeMenu.tsx` |
| Unified inbox | Yes, with Favorites views | `db/messages.rs` `in_folder()` |
| Mark as Done | Archive; a reply arrives back in the Inbox | `mailActions.ts` |
| AI summaries, drafts, ask your inbox | Yes | `ai/`, `features/ask` |
| Search by meaning | Built and **deliberately taken out** before release (commit 979477d, migration `0008_remove_meaning.sql`); Ask Hanko covers the need | Not planned |

## Rules that shape every item

- Test first: a Rust test for each engine change, plus a Playwright test in `tests/ui/` against the
  sample backend. Existing tests are not edited.
- Each item is one PR with its own migration, numbered when it is written (the next free number
  is `0012`).
- A backend change goes into both `src/backend/tauri.ts` and `src/backend/sample/`.
- Size limits that are already reached: `src-tauri/src/model.rs` (609 lines before tests, in the
  baseline), `src/state/compose.ts` (250), `src/backend/api.ts` (245), `src/state/mail.ts` (242).
  New types and state go in **new files**. They are not squeezed into these.
- New commands: `commands/<domain>.rs` with a body of 25 lines at most, plus one line in `lib.rs` and in
  `tests/contract/commands.txt`, then `pnpm gen:types`.
- Lists of addresses or domains are stored as settings JSON, as `blocked_senders` is. They are
  matched with the same "address or @domain" logic (`blocked.rs`). That logic moves into one shared
  matcher once a second list uses it.
- Run `scripts/check.sh`, `pnpm build` and the engine tests before each PR.

## Order

| # | Feature | Size | Migration | Depends on |
| --- | --- | --- | --- | --- |
| 1 | Notification choice (clean-up of what exists) | S | No | — |
| 2 | Priority senders | S | No | 1 |
| 3 | Set Aside | S | No | — |
| 4 | Templates | M | Yes | — |
| 5 | Follow-up reminders | M | Yes | — |
| 6 | Deadlines | M | Yes | — |
| 7 | Newsletters and Notifications split | M | Yes | — |
| 8 | Group by sender | M | No | 7 helps |
| 9 | Gatekeeper | M–L | Yes | 2 |
| 10 | Today page | M | No | 2, 3, 5, 6 |
| 11 | Auto-Drafts | M–L | Yes | 2 |
| 12 | "Send to…" webhook | M | No | Needs your agreement (new connection) |
| 13 | Agent access (local MCP) | L | No | Needs your decision |
| — | Meeting transcription | XL | — | Not recommended |

## Figma mapping

File: [HankoMail — Mail, thoughtfully redesigned](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k).
Links open the node. The designs are on page **05 · Planned · no server**, one section per item,
each with a design note. Dev Mode annotations on the frames carry the behaviour details.

### Base screens

The designs start from page **01 · Desktop · as built (Dec 2026)**. That page was rebuilt from the
running interface (`pnpm dev`, sample mail, `main` at a4a08de), not from the older 01 · Desktop
page, which no longer matches the app. Its colours are bound to the `HankoMail · Color` tokens,
its text to the `HankoMail/*` text styles and its icons to `Icon/*` components.

| Frame | Node | Shows |
| --- | --- | --- |
| 01 / Inbox · Focused, conversation summary | [234:17108](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=234-17108) | New logo, Up next, Focused/Other, summary card, attachment card, Windows controls |
| 01a / Inbox · Summarize with AI button, message menu open | [235:17236](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=235-17236) | Sparkle beside the date, the reader's "…" menu |
| 03 / Compose · reply | [239:17478](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=239-17478) | Composer, Help me write bar, toolbar, Send ▾ |
| 14 / Settings · Mail | [238:17429](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=238-17429) | Inbox, Privacy, Sending, Name cards |
| 17 / Settings · Notifications | [237:17384](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=237-17384) | New mail, Calendar reminders, In the background |

### Items

| # | Section | Frames | Where it lands in code |
| --- | --- | --- | --- |
| 1 | [1 · Notification choice](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=240-18911) | [1a Settings · Notify me about](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=240-18912) | `features/settings/Notifications.tsx` (select row and its menu) |
| 2 | [2 · Priority senders](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=241-17172) | [2a Inbox, message menu](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=241-17173) · [2b Dialog](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=241-17521) | Row (`ui/MailRow.tsx`): user-star before the name. `features/actions/MessageActions.tsx`, `RowMenu.tsx`: menu item. `features/folders/FolderNav.tsx`: Priority view. `features/settings/ManageList.tsx`: dialog |
| 3 | [3 · Set Aside](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=242-17342) | [3a Snoozed, snooze menu](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=242-17343) | `features/actions/SnoozeMenu.tsx`: "Set aside" item. `features/mail-list/rows.ts`: "Set aside" group, box in the time slot |
| 4 | [4 · Templates](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=243-17518) | [4a Compose, templates menu](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=243-17519) · [4b Fill-ins still empty](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=243-17909) | `features/compose/ComposerActions.tsx`: button and menu. `ui/RichEditor.tsx`: fill-in mark. A new `state/templates.ts` |
| 5 | [5 · Follow-up reminders](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=244-17735) | [5a Send menu](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=244-17736) · [5b Follow up view](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=244-18034) | `ComposerActions.tsx`: Send ▾ menu and reminder chip. `features/reading/Notices.tsx`: "No reply" bar. `FolderNav.tsx`: Follow up view |
| 6 | [6 · Deadlines](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=245-18083) | [6a Inbox, Due by menu](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=245-18084) | Row: due chip in the time slot (a pattern in `src/patterns`). `MessageActions.tsx`: "Set a deadline" submenu. `Notices.tsx`: deadline bar. `FolderNav.tsx`: Due view |
| 7 + 8 | [7 + 8 · Newsletters & Notifications, Group by sender](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=246-18292) | [7a Other, grouped](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=246-18293) | `features/mail-list/rows.ts`, `VirtualRows.tsx`: group headings and sender rows with a stack-2 count. Reading pane: sender group view |
| 9 | [9 · Gatekeeper](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=247-18423) | [9a Screener](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=247-18424) · [9b Inbox bar](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=247-18830) | A new `features/screener/`. `FolderNav.tsx`: Screener view. `features/mail-list`: waiting bar |
| 10 | [10 · Today](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=248-18540) | [10a Today](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=248-18541) | A new `features/today/`: postmark stamp, day line, Your move / Their move, quiet pile. `app/screens.ts`, `app/keymap.ts` (`G` then `T`) |
| 11 | [11 · Auto-Drafts](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=249-18633) | [11a Suggested reply](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=249-18634) · [11b Setting](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=249-19000) | `features/reading/`: card built from `features/ai/AnswerCard.tsx`. Row marker. `features/settings/ai/`: setting card |
| 12 | [12 · Send to…](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=249-19052) | [12a Send to submenu](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=249-19053) · [12b Preview dialog](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=249-19346) | `MessageActions.tsx`: submenu. A new dialog in `features/reading/`. Settings page for the places |
| 13 | [13 · Agent access](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=250-18968) | [13a Settings card](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=250-18969) · [13b Permission dialog](https://www.figma.com/design/bsfg3qgFBQND8NlUaHwe8k/?node-id=250-19014) | `features/settings/ai/`: card. A new dialog for the first connection |

### Icons

The new `Icon/*` components are on **03 · Components**: Tabler outline, 20 px, 1.6 stroke, bound to
`color/text/secondary`, like the existing 64. Add each to `src/ui/Icon.tsx` with the same key
when its item is built. `src/ui/Icon.tsx` is the only importer of Tabler.

| `Icon.tsx` key | Tabler import | Figma component | Used by |
| --- | --- | --- | --- |
| `user-star` | `IconUserStar` | 230:17147 | 1, 2 (before the name, menu, Priority view), 10 |
| `bell-ringing` | `IconBellRinging` | 230:17156 | 1, 5, 10 |
| `box` | `IconBox` | 230:17162 | 3, 10 |
| `hourglass` | `IconHourglass` | 230:17168 | 6, 10 |
| `calendar-due` | `IconCalendarDue` | 230:17175 | 6 (Due view) |
| `template` | `IconTemplate` | 230:17182 | 4 |
| `forms` | `IconForms` | 230:17190 | 4 (fill-ins) |
| `mail-question` | `IconMailQuestion` | 230:17196 | 5, 10 |
| `message-reply` | `IconMessageReply` | 230:17201 | 5, 10 |
| `stack-2` | `IconStack2` | 230:17206 | 8 (sender count) |
| `stack-3` | `IconStack3` | 250:19223 | 10 (quiet pile) |
| `news` | `IconNews` | 230:17212 | 7, 10 |
| `receipt` | `IconReceipt` | 230:17215 | 7, 10 |
| `door-enter` | `IconDoorEnter` | 230:17221 | 9 |
| `user-check` | `IconUserCheck` | 230:17226 | 9 |
| `ban` | `IconBan` | 230:17230 | 9 |
| `eye-off` | `IconEyeOff` | 230:17262 | 9 |
| `sun` | `IconSun` | 230:17234 | 10 (sidebar) |
| `sunrise` / `moon` | `IconSunrise` / `IconMoon` | 250:19209 / 250:19212 | 10 (day line ends) |
| `chess-knight` | `IconChessKnight` | 250:19204 | 10 (Your move / Their move) |
| `writing` | `IconWriting` | 230:17239 | 11 |
| `webhook` | `IconWebhook` | 230:17244 | 12 |
| `plug-connected` | `IconPlugConnected` | 230:17252 | 13 |
| `terminal-2` | `IconTerminal2` | 230:17257 | 13 |

`arrow-down`, `arrows-sort` and `refresh` (231:17147, 231:17151, 231:17155) were already in
`Icon.tsx` but missing from Figma, and were added. `star-filled` (230:17150) and `mailbox`
(250:19217) were drawn but are unused, so they can be deleted.

---

## 1. Notification choice

**Why:** the behaviour already exists but is hidden: notifications follow the Focused switch in
Settings · Mail, and the Notifications page doesn't say so.

**User sees:** Settings · Notifications gets "Notify me about: All new mail / Focused mail only /
Priority senders only" (the last option arrives with item 2).

**Engine**
- New setting `notify_for` with the values `all`, `focused` and `priority`. If it is missing, it
  follows today's behaviour: `focused` when `focused_inbox` is on, otherwise `all`. Users don't
  notice the change.
- Add a reader in `settings.rs`. `arrivals::inbox_filters` reads it, and `NewHeaders::note` decides
  with it instead of `header.focused || !self.focused_inbox`.

**UI:** a `Select` row in `src/features/settings/Notifications.tsx` (76 lines). Its text explains
that muting an account still wins.

**Tests:** a Rust test in `arrivals.rs` for each value. The test in `tests/ui/settings*.spec.ts`
checks that the choice is saved.

**Risk:** none. The default keeps today's behaviour.

## 2. Priority senders (VIP)

**User sees**
- "Mark as priority sender" in the row menu and the reader's … menu.
- The priority icon (Tabler user-star, the same glyph as the menu item) before that sender's name
  in every list.
- "Priority" in the list's Filter menu, and as a Favorites view.
- Their mail is always Focused and is always announced, unless the account is muted.
- Settings · Mail · "Priority senders…" manages the list with `ManageList`.

**Engine**
- Setting `priority_senders`: a JSON list of addresses or `@domain`, the same format as
  `blocked_senders`.
- `arrivals.rs`: `inbox_filters` loads the list. `with_focus_override` forces `focused = true`, and
  `note()` announces regardless of `notify_for`.
- List filter: `listing_where` gains `?6 = 'priority'`, using
  `EXISTS (SELECT 1 FROM settings s, json_each(s.value) j WHERE s.key = 'priority_senders' AND (lower(m.from_address) = j.value OR lower(m.from_address) LIKE '%' || j.value))`.
  This needs no column and no migration.
- Optional view constant `ALL_PRIORITY = -8`, next to `ALL_SNOOZED`.

**UI**
- `RowMenu.tsx` and `MessageActions.tsx` get the menu item.
- `HeaderTools.tsx` gets the filter option, and `FolderNav.tsx` the view.
- The icon is matched in the interface against the setting, so `MessageSummary` and `model.rs`
  don't change.

**Sample backend:** the same filter in `sample/mail.ts`, with one sample sender marked as priority
in `data.ts`.

**Tests:** a Rust test that mail from a priority sender in Other is announced and made Focused,
and one for the SQL filter. A UI test: mark the sender, see the icon before the name, filter to Priority.

## 3. Set Aside

**Why:** Spark's "handle it later, with no time". HankoMail can reuse snooze, so nothing new needs
storing.

**User sees:** "Set aside" (key `E`, which is free) in the row and reader menus, and at the bottom
of the Snooze menu. The mail leaves the list. The Snoozed view shows a "Set aside" group with no
time, and "Back to inbox" brings a message back.

**Engine:** set aside means `snoozed_until = SET_ASIDE`, a constant far in the future (for
example `253402300799`, the year 9999). `wake_snoozed` never reaches it. Nothing else changes, and
there is no migration.

**UI**
- `SnoozeMenu.tsx` gets the extra item.
- `rows.ts` labels the group "Set aside" instead of a date when `snoozedUntil === SET_ASIDE`.
- The constant lives in `src/lib`.

**Tests:** a Rust test that `wake_snoozed` never wakes it. A UI test: set aside, find it in
Snoozed, send it back.

**Risk:** a sentinel value is a small hack. The alternative is a new column. I'd take the
sentinel: it reuses hiding, the view, undo and counts.

## 4. Templates

**User sees**
- In the composer, a "Templates" button (icon `file-text` or the nearest one in `Icon.tsx`) next
  to Signature. It opens a menu of templates and "Save this message as a template…".
- Choosing a template fills the subject (if it is empty) and inserts the body at the cursor.
- **Fill-ins** such as `[name]` are highlighted. Tab jumps to the next one, and they are typed
  over.
- Settings · Signatures becomes "Signatures & templates". It lists, edits and deletes templates,
  reusing the signature editor.

**Engine**
- Migration: `templates (id INTEGER PRIMARY KEY, name TEXT NOT NULL, subject TEXT NOT NULL DEFAULT '', html TEXT NOT NULL DEFAULT '')`.
- `db/templates.rs` copies `db/signatures.rs`. `commands/templates.rs` has `list_templates`,
  `save_template` and `delete_template`.
- Saving runs `parse::sanitize_html`, as `commands/signatures.rs:37` does. Templates are sent as
  mail, so they are sanitised the same way.
- Fill-ins are stored as `<span data-fill>name</span>`. The sanitiser must keep `data-fill`. Check
  the allow-list in `parse` and add only that attribute.

**UI**
- `src/state/templates.ts` is a new slice; `compose.ts` is full.
- Insertion uses `RichEditor` (`src/ui/RichEditor.tsx`). Add `insertHtml` and `nextFill` to
  `EditorCommands`, plus a TipTap mark for `data-fill` in `src/ui`.
- `ComposerActions.tsx` (96 lines) gets the button and menu.
- Before sending, any fill-in still unfilled triggers a warning: "[name] is still in the message.
  Send anyway?"

**Sample backend:** two sample templates.

**Tests:** a Rust test that a template's HTML is sanitised and `data-fill` is kept. UI tests:
insert, Tab between fill-ins, warning on send, save from the composer.

## 5. Follow-up reminders

**User sees**
- The composer's Send menu gets "Remind me if no reply…" with 1 day, 3 days, 1 week, or a picked
  date. `SnoozeMenu` is reused with `title`/`verb`. The chosen time shows as a chip over Send.
- On a message in Sent, the … menu offers the same.
- If nobody else has written in the thread by then:
  - A notification: "No reply yet: <subject>".
  - The message appears in a "Follow up" Favorites view with a count.
  - The reader shows a bar on it: "No reply since 3 Dec · Write a follow-up · Done".
- A reply clears the reminder by itself.

**Engine**
- Migration: `follow_ups (id INTEGER PRIMARY KEY, account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE, message_id TEXT NOT NULL, subject TEXT NOT NULL, due_at INTEGER NOT NULL, fired INTEGER NOT NULL DEFAULT 0)`,
  indexed on `due_at`.
- Getting the Message-ID: `send_message` builds the message (`smtp::build`). The sent Message-ID is
  read back from the built bytes, and the row is written when `OutgoingDraft.follow_up_at` is set.
- `send_message` is already in the size baseline (73 lines). Add the call as one line to a helper
  in a new `follow_ups.rs`. Don't grow the command.
- Is there a reply? This is a query, so it does not depend on sync order. Look for a message in
  the account with `in_reply_to` or `refs` containing the id, whose `from_address` is not the
  account's own address.
- Firing: `outbox_worker` already ticks every second and wakes snoozed mail. Add
  `follow_ups::due(conn, now)` there:
  - If a reply has arrived, delete the row.
  - Otherwise set `fired = 1`, send the notification through a new `Events::follow_up_due`, and
    call `mail_changed`.
- View: `ALL_FOLLOW_UP` lists the Sent messages that have a fired row.
- Commands: `set_follow_up(message_id, at | null)` for mail already sent, and
  `dismiss_follow_up`.
- Note: `outbox.rs` is allowed `tauri`. The logic goes in `follow_ups.rs` (pure db plus a decision
  function), and `outbox.rs` stays thin.

**UI**
- `Draft` in `src/types.ts` gets `followUpAt?: number`.
- The composer chip and menu go in `ComposerActions.tsx`, the bar in `features/reading/Notices.tsx`,
  and the view in `FolderNav.tsx`.

**Sample backend:** one sent sample message whose reminder is already due.

**Tests**
- Rust:
  - No reply: it fires once.
  - A reply from someone else clears it.
  - The user's own follow-up does not clear it.
  - A deleted account cascades.
- UI: set it from the composer, see it in the view, dismiss it.

**Risks**
- The app must be running at the due time, or the reminder fires on the next start. That is
  acceptable, and the same as snooze today.
- A reply from an alias of the user's own address counts as a reply. This is rare, and is noted in
  the code.

## 6. Deadlines

**User sees**
- "Set a deadline…" in the menus: Today, Tomorrow, Friday, Next week, or a picked date (the
  `SnoozeMenu` pattern again).
- The row shows a chip, "Due Fri", which turns red when overdue.
- A "Due" Favorites view, sorted by deadline.
- A notification on the morning of the due day, at 9:00 local time.
- "Done" clears the deadline.

**Engine**
- Migration: `ALTER TABLE messages ADD COLUMN due_at INTEGER`, with a partial index
  `WHERE due_at IS NOT NULL`.
- The column must be added to `SUMMARY` in `db/rows.rs` and to `MessageSummary`. `model.rs` is at
  its cap, so a small type must move out to make room. Look before starting.
- Command `set_deadline(ids, at | null)`.
- The notification comes from the `outbox_worker` tick, using a "shown" set the way
  `calendar/reminders.rs` does: once per message per run, and dropped if more than a minute late.

**UI**
- The chip goes in the list row (pattern in `src/patterns`) and the view in `FolderNav.tsx`.
- The Up next bar optionally lists deadlines due today; that is a later step.

**Tests:** Rust tests for the view's order, the morning notification being shown once, and
clearing. A UI test: set, see the chip, see the view, clear.

## 7. Newsletters and Notifications split

**Why:** Spark separates people, newsletters and automated notices. HankoMail lumps newsletters
and notices into Other. Receipts and password resets from no-reply senders without
`List-Unsubscribe` stay in Focused today (`parse.rs:298`), where they compete with people.

**User sees:** the Other tab gets two group headings, "Newsletters" and "Notifications", in place
of day headings. Each has "Mark all read" and "Archive all". An optional setting, off by default,
moves automated mail out of Focused.

**Engine**
- Migration: `ALTER TABLE messages ADD COLUMN kind TEXT`. The values are `person`, `newsletter`
  and `notice`.
- Classification in `parse.rs`, next to `bulk`:
  - `newsletter`: `List-Unsubscribe` or `List-Id`.
  - `notice`: an `Auto-Submitted` header that is not `no`, or a sender local part matching
    `noreply|no-reply|donotreply|notifications?|alerts?|mailer-daemon`, or Precedence `bulk`
    without a list.
  - `person`: everything else.
- Backfill in the migration:
  - `unsubscribe != ''` becomes `newsletter`.
  - Other mail that is not Focused becomes `notice`.
  - The rest stays `person`.
  - The headers aren't kept, so `Auto-Submitted` can't be backfilled. The note says so.
- "Move automated mail out of Focused" (setting `notices_focused = off`) sets `focused = 0` for
  `notice` at arrival. There is **one exception**: one-time codes and sign-in mail stay Focused.
  Reuse the detector the AI uses to hold back one-time codes. Don't write a second one.

**UI:** `rows.ts` `entries()` groups by `kind` when the tab is Other, and the group actions use
the existing bulk paths (`SelectionReview`, `markMany`, `moveMessages`).

**Tests:** Rust classification tests with made-up headers (receipt, newsletter, one-time code,
person), and a test that the backfill classifies older mail. A UI test: Other shows both groups.

**Risk:** misclassification moves mail. Mitigations: the setting is off by default, codes always
stay Focused, and the per-sender Focused override still wins.

## 8. Group by sender

**User sees:** Settings · Mail · "Group mail from the same sender", applied to the Other tab by
default and to Focused optionally.
- One row per sender, showing the name, a count, the latest subject and unread dots.
- Clicking expands the group in place.
- The group's menu offers "Mark all read", "Archive all" and "Delete all" (the last is the
  existing Sweep).

**Engine**
- New query `db/grouped.rs::list_by_sender(folder, focused, only, limit, offset, now)`. It returns
  the latest message per `(account_id, lower(from_address))` with `count` and `unread`, ordered
  by the latest date. It uses the same `listing_where`, which moves to `pub(crate)`.
- New type `SenderGroup` in a new module, not in `model.rs`. New command `list_sender_groups`.
- The group actions reuse `same_sender_in_folder` (Sweep), applied to read, archive and delete.

**UI**
- `rows.ts` gets an entry kind `sender`.
- `VirtualRows.tsx` gets the group row and its expanded children.
- `ListKeys.tsx`: Up and Down move through groups, Right or Enter expands.
- Selection: selecting a group selects its ids for the bulk paths.

**Tests:** Rust tests for counts, order and paging. A UI test: groups show, expand, archive all,
undo.

**Risk:** this has the most interaction work (keyboard, selection, virtual heights). The engine
part is small.

## 9. Gatekeeper (screen new senders)

**User sees**
- Settings · Mail · "Screen people who write to you for the first time", off by default.
- When it is on, a new person's first mail goes to a **Screener** view in Favorites instead of the
  inbox, with no notification.
- Each sender has "Allow" and "Block". Block uses the existing block flow, which moves the mail to
  Junk.
- The inbox shows a slim bar: "3 new senders waiting".

**Engine**
- Migration: `ALTER TABLE messages ADD COLUMN screened INTEGER NOT NULL DEFAULT 0`. `listing_where`
  hides `screened = 1`, except in `ALL_SCREENER`.
- Who is known? This is an explicit list in setting `screen_allowed`. When screening is turned on,
  it is seeded from:
  - Every address in Sent mail's `to_addresses` and `cc_addresses`.
  - Contacts the user wrote to: `remember_contact` gives weight 5 on send and 1 for incoming mail,
    so use `use_count >= 5` or Sent.
  - Priority senders.
  - Senders already in the inbox.
- Why not `contacts` alone: `insert_message` adds every Focused sender to `contacts`
  (`db/mailbox.rs:54`). A stranger who wrote once would count as known.
- At arrival, `NewHeaders::note`: when screening is on, the mail is Focused (newsletters already go
  to Other), and the sender doesn't match `screen_allowed`, the message goes to `to_screen`. It is
  not announced. Rules still run.
- `finish_new_headers` sets `screened = 1`. Sending to someone adds them to `screen_allowed`
  (`outbox.rs:58` already records recipients).
- Commands: `allow_sender(address)` adds to the list and clears `screened` for all mail from that
  address. `block_sender` already exists.

**UI**
- The view goes in `FolderNav.tsx`, and a small screener list in `features/screener/`, one row per
  sender, not per message.
- The inbox bar goes in `features/mail-list`.

**Tests:** Rust tests:
- A first-time sender is screened and not announced.
- A known sender passes.
- Allowing clears all of that sender's mail.
- The first sync screens nothing (`had_mail`).

A UI test: allow and block.

**Risks**
- It only works while HankoMail is running, like blocked senders. The server inbox is unchanged,
  so the phone still shows the mail. The setting says so.
- A missed important first mail is the main danger. Mitigations: off by default, the visible
  waiting bar, and nothing is ever deleted.

## 10. Today page

**User sees:** a "Today" item at the top of the sidebar (`G` then `T`, free in mail). The page
is built from HankoMail's own marks, not generic cards (design: Figma, page "05 · Planned · no
server", section 10):
- A postmark date stamp beside the weekday, echoing the postmark-ring logo, and one line of counts:
  due, your move, their move, set aside.
- **Your day in mail:** a line from 08 to 20 h with a Now marker. Follow-up reminders (5),
  deadlines (6), calendar events and snoozed mail coming back today sit at their times. It takes
  the place of the Up next bar on this page.
- **Your move:** people waiting on you (unread mail from people, priority senders first), each with
  Reply.
- **Their move:** sent mail waiting for an answer, with dots counting the days up to the reminder.
- **The quiet pile:** newsletters, notifications and set-aside mail as counts, with "Open Other".

Each section hides when it is empty, and each item opens the message.

**Engine:** nothing new. It calls existing commands with small limits: `list_messages` on the
views above, `list_pinned`, and the calendar's up-next query.

**UI:** `src/features/today/` with section components from `src/patterns`, a screen in
`app/screens.ts`, and a key in `app/keymap.ts`.

**Tests:** a UI test against sample data: sections show and hide, and clicking opens the message.

## 11. Auto-Drafts

**User sees:** AI & privacy · "Write reply suggestions for new mail", **off** by default, with a
choice of "From priority senders" or "All Focused mail".
- When a message arrives, a suggested reply is waiting in the reader as a card: "Use", "Edit",
  "Discard".
- Each request appears in AI History as "Reply suggestion".

**Constraints, from AGENTS.md and the AI design**
- The same pipeline as Help me write. Masking, the never-send list, one-time codes, encrypted
  mail and warnings hold everything they hold today. **Nothing is sent that a manual reply would
  not send.**
- Mail in Junk, screened mail (9), bulk mail and mail from the user is never drafted.
- If "Preview every AI request" is on, auto-drafts cannot run silently. The setting is then shown
  disabled with "Turn off request previews to use this". Approvals are never queued.
- Suggestions are kept **locally**, never as a server draft, so AI text does not sync to other
  devices before the user chooses it.

**Engine**
- Migration: `ai_suggestions (message_id INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE, html TEXT NOT NULL, request_id INTEGER NOT NULL, created_at INTEGER NOT NULL)`.
- A queue fed from `finish_new_headers`, in the IDs of announced mail. It is run by a background
  task with one request at a time, a cap per hour (setting, default 20), and only for mail
  younger than a day.
- It reports progress through the existing background work (`useWork`).
- Requests go through `ai/agent.rs` only, with `kind = 'auto_reply'` in `ai_requests`.
- Commands: `ai_suggestion(message_id)` and `discard_ai_suggestion`.

**UI:** a card in `features/reading/`, built from `features/ai/AnswerCard.tsx`. "Use" opens the
composer with the text, through the existing reply path.

**Privacy:** PRIVACY.md gets one sentence saying that, when this is on, new mail is sent to *your*
AI endpoint without asking each time. There is no new host.

**Tests**
- Rust, with `ai/fake_model.rs`:
  - Only eligible mail is queued.
  - The never-send list and one-time codes are held.
  - The cap holds.
  - Preview mode blocks it.
- UI: the card shows, Use opens the composer, Discard removes it.

## 12. "Send to…" (one integration instead of many)

**Why:** Spark's Notion, Asana, Slack and Evernote integrations each need their own OAuth and
host. One user-defined webhook reaches all of them through Zapier, n8n, Make or a Slack incoming
webhook. It is the same trust model as the AI endpoint: requests go only where the user pointed
them.

**User sees:** Settings · "Send to…" lets the user add targets: a name and an HTTPS URL. The
reader's … menu gets "Send to <name>", which shows exactly what will be sent: subject, sender,
date and plain text, with an option to include or leave out the text. The user confirms.

**Engine**
- A POST of JSON through the existing HTTP client, with rustls certificate checks unchanged.
- The URL is user-entered, so `scripts/check-hosts.sh` is not affected (it checks hard-coded
  hosts). PRIVACY.md needs a row: "Hosts you add under Send to, only when you choose Send to on a
  message".
- Each send is logged locally like AI History, without content.

**Needs your agreement** (AGENTS.md: a new connection needs your agreement and a PRIVACY.md entry).

**Tests:** a Rust test against a local test server for the body shape and the refusal of bad
certificates. A UI test: the preview shows exactly what is sent.

## 13. Agent access (Spark CLI equivalent, local MCP)

**What:** Claude, ChatGPT and other agents read your mail through a local MCP server. There is no
network involved. It is the riskiest item, so it comes last and needs a yes from you.

**Design**
- The running app opens a local socket: a Unix socket under the app data directory with `0600`
  permissions, or a named pipe restricted to the current user on Windows.
- A small `hankomail mcp` command (stdio) bridges the agent to that socket.
- The app owns every decision. If the app is closed, there is no access.
- Off by default. The first connection from each client asks inside HankoMail ("Claude Desktop
  wants to read your mail: Allow once / Always / Deny").
- Read-only tools: `search_mail` and `read_message`, built from Ask Hanko's tools
  (`ai/tools/`).
- The output goes through **the same masking as AI requests**: names, addresses, phone and card
  numbers replaced. One-time codes, encrypted mail and the never-send list are held. AGENTS.md
  forbids weakening this, and an agent is just another model client.
- Later, write access stops at `create_draft`, a local draft the user opens. Nothing is ever sent
  by an agent.
- Every call goes in AI History as kind `agent`.

**Open questions for you**
1. Does mail going to an agent you run count as "a new connection" under PRIVACY.md? It isn't
   one, but it is a new way for data to leave the app. I'd treat it as one and add a row.
2. Should it be masked always, or should masking be relaxed for local-only models (Ollama)? I'd
   keep it always masked. Relaxing it is the "weakening" AGENTS.md forbids.
3. MCP library or a small hand-written JSON-RPC: this is a new dependency, so it needs a reason
   ("No new dependency without a reason"). Check the current Rust MCP SDK before deciding.

## As built (December 2026)

Items 1 to 12 are built. Item 13 is postponed: nothing of it is in the code.

Where the build differs from this plan:
- **1:** suggested replies (11) are queued for all eligible new mail, not only the mail the
  notification choice announces.
- **5:** the Follow up view sits after Snoozed in the folder list, not before it. A reminder chosen
  in the composer is stored together with the queued message, so it is not lost when the message
  leaves at once.
- **6:** the Due view lists mail by due date. A deadline notice is titled "Deadline", and mail in
  Trash or Junk is neither counted nor announced.
- **4:** "Signatures" in Settings was not renamed; templates are managed on that page.
- **11:** waiting mail is a row in `ai_suggestions` with no text yet, not a separate queue. Mail over
  the hourly cap gets no suggestion, and a held or failed request is not tried again. Background
  suggestions never look things up or change the AI's memory, so each is exactly one request.
- **12:** the place is chosen by its address, which the engine accepts only from its own checked
  list, and the engine sends only if the payload still matches what the preview showed.

## Not recommended

- **Search by meaning:** built and removed on purpose (979477d). Ask Hanko answers the same
  questions without an embedding model, which would also have broken the small installer.
- **Meeting transcription:** this needs audio capture for each system (macOS, Windows and Linux
  each differ), a speech model of tens to hundreds of MB [Inferred], and notes stored against
  events. Summarising a meeting tied to an event conflicts with "Calendar data never goes to the
  AI model server". It is a product of its own, not a feature.
- **Read statuses:** need a tracking server and contradict the app's anti-tracking stance.
- **Teams features:** need a server.

## Checked against the plan's own assumptions

- *"Smart Notifications is missing"* was wrong. It exists. Item 1 only exposes it.
- *"Gatekeeper can use the contacts table"* was wrong. Every Focused sender is added to contacts
  on arrival, so item 9 keeps its own list.
- *"Set Aside needs a new column"*: a sentinel snooze time reuses hiding, the view, undo and
  counts.
- *"Follow-ups can be detected at arrival"* is fragile: replies can sync before the reminder is
  saved, or arrive in another folder. A query at due time is used instead.
- Still open: in item 6, `model.rs` is at its line cap, so adding `due_at` to `MessageSummary`
  needs a small move first. In item 4, the `data-fill` attribute must survive the sanitiser
  without loosening anything else. Check both in the first hour of those PRs.
