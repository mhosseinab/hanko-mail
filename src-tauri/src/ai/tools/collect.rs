//! The tool that lets the model read every message a query finds, in batches, and puts what it
//! finds there into a table for SQL. So hundreds of messages can be counted and added up without
//! one of them being left out.

use std::collections::HashSet;

use chrono::NaiveDate;
use rusqlite::types;
use serde::Deserialize;
use serde_json::{json, Value};

use super::super::agent::{ask_once, Task, Tool};
use super::super::amount::{amounts_in, read_amount, read_plain, Decimal};
use super::super::checks::{broke_off, source_of};
use super::super::prompts::ABOUT_THE_MAIL;
use super::super::text::{clip, objects};
use super::sql::shown;
use super::{find, hide, read, text, Tools, MOST};
use crate::db::{Table, Window};
use crate::error::{Error, Result};
use crate::guard::Mask;

/// The most messages one call reads.
const CEILING: usize = 600;
/// The most messages in one request.
pub(super) const BATCH: usize = 12;
/// The most letters of one message.
const LONGEST: usize = 8_000;

pub(super) fn tool() -> Tool {
    Tool {
        name: "collect",
        about: format!(
            "Reads every message a query finds and fills a new table with the facts you name, such as an amount, a company or a date, one row or more for each message. Then count and add up in that table with sql. \
             Use it when the answer needs a fact from many messages and that fact stands only inside their texts or attached files, not in a column of mail. \
             It takes a request to the model for every {BATCH} messages, so narrow the query with sql first, and never use it only to count messages or to read a few: sql and open do that. At most {CEILING} messages can be read at once."
        ),
        inputs: json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "One SELECT, as for sql, whose first column is the id of the messages to read." },
                "fields": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 8,
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string", "description": "The column: letters, digits and _ only, such as amount_paid." },
                            "about": { "type": "string", "description": "What to look for, exactly, and when to leave it empty." },
                            "kind": { "type": "string", "enum": ["text", "number", "date"], "description": "number for what is added up or compared; text for invoice numbers and other codes." },
                        },
                        "required": ["name", "about", "kind"],
                    },
                },
            },
            "required": ["query", "fields"],
        }),
    }
}

#[derive(Deserialize)]
struct Inputs {
    query: String,
    fields: Vec<Field>,
}

#[derive(Deserialize, serde::Serialize)]
struct Field {
    name: String,
    about: String,
    kind: Kind,
}

#[derive(Deserialize, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Text,
    Number,
    Date,
}

/// Some messages as they go to the model.
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Batch {
    /// Text missing or cut short before extraction.
    pub(super) partial: Vec<i64>,
    /// Each message with its subject and text, the details still hidden.
    pub(super) texts: Vec<(i64, String)>,
    /// All of them, one JSON object for each, so that no mail can pass for another.
    pub(super) sent: String,
    /// How many of the ids this took care of.
    pub(super) done: usize,
}

/// What was found so far.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Found {
    #[serde(with = "crate::db::cells")]
    rows: Vec<Vec<types::Value>>,
    /// The messages that gave a row.
    from: HashSet<i64>,
    /// Messages with incomplete text or rejected values.
    partial: HashSet<i64>,
    /// Values that do not stand in their message, or cannot be read.
    emptied: usize,
    shortened: usize,
    without_text: usize,
}

pub(super) async fn run(tools: &Tools<'_>, inputs: Value) -> Result<String> {
    let Inputs { query, fields } = read(inputs)?;
    check(&fields)?;
    let ids = tools.look(move |window, mask, _| matching(window, mask, &query)).await?;
    if ids.is_empty() {
        return Ok("No message matches the query, so there is nothing to collect.".into());
    }
    let signature = serde_json::to_string(&(&ids, &fields))?;
    let previous = tools.desk().plan.completed.get(&signature).cloned();
    if let Some(said) = previous {
        tools.line.status("Reusing verified results…");
        return Ok(said);
    }
    tools.desk().uncollected.extend(&ids);
    Progress { ids, fields, signature, found: Found::default(), at: 0, limit: BATCH }.finish(tools).await
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Progress {
    ids: Vec<i64>,
    fields: Vec<Field>,
    signature: String,
    found: Found,
    at: usize,
    pub(super) limit: usize,
}

impl Progress {
    pub(super) fn refresh_names(&mut self, mask: &mut Mask) {
        // The batch itself is read afresh, but its instructions are saved.
        for field in &mut self.fields {
            field.about = mask.hide_names(&field.about);
        }
    }

    async fn read(&mut self, tools: &Tools<'_>) -> Result<()> {
        let instruction = instruction(&self.fields);
        let hiding = || tools.hidden();
        while self.at < self.ids.len() {
            tools.reading(self.at, self.ids.len());
            let next = self.ids[self.at..self.ids.len().min(self.at + self.limit)].to_vec();
            let (batch, shortened, without_text) = tools.look(move |window, mask, files| batch(window, mask, files, &next)).await?;
            if !batch.texts.is_empty() {
                if batch.done > 1 && !tools.fits(&instruction, &batch.sent) {
                    self.limit = tools.smaller_batch(batch.done);
                    continue;
                }
                let task = Task { kind: "ask", subject: tools.subject, instruction: &instruction, question: &batch.sent, tools: Vec::new(), review: tools.review.then_some(&hiding), live: None };
                match ask_once(tools.line, task).await {
                    Ok(answer) => self.found.add(&answer, &batch, &self.fields, &tools.desk().mask),
                    Err(error) if batch.done > 1 && crate::ai::agent::context_error(&error) => {
                        self.limit = tools.smaller_batch(batch.done);
                        continue;
                    }
                    Err(error) if crate::ai::agent::context_error(&error) => {
                        tools.desk().plan.oversized += 1;
                        self.found.partial.extend(batch.texts.iter().map(|(id, _)| *id));
                    }
                    Err(error) => return Err(error),
                }
            }
            self.found.shortened += shortened;
            self.found.without_text += without_text;
            self.found.partial.extend(batch.partial);
            self.at += batch.done;
            tools.checkpoint(Some(super::checkpoint::Cursor::Collection(self)), self.at as i64).await?;
        }
        Ok(())
    }

    pub(super) async fn finish(mut self, tools: &Tools<'_>) -> Result<String> {
        let stopped = match self.read(tools).await {
            Ok(()) => None,
            Err(error) if tools.desk().can_pause => return Err(tools.pause(super::resume::Pending::Collection(self), error)),
            Err(error) if self.found.rows.is_empty() => return Err(error),
            Err(error) => Some(error.0),
        };
        let Self { at, ids, fields, found, signature, .. } = self;
        tools.step(|step, _| (step.read, step.total) = (at as i64, ids.len() as i64));
        tools.checking();
        let mut desk = tools.desk();
        for id in found.from.difference(&found.partial) {
            desk.uncollected.remove(id);
        }
        let columns: Vec<String> = std::iter::once("message".to_string()).chain(fields.into_iter().map(|field| field.name)).collect();
        let name = format!("collected_{}", desk.tables.len() + 1);
        let said = found.told(&name, &columns, ids.len(), stopped);
        if found.from.len() == ids.len() && found.partial.is_empty() {
            desk.plan.completed.insert(signature, said.clone());
        }
        if !found.rows.is_empty() {
            desk.tables.push(Table { name, columns, rows: found.rows });
        }
        Ok(said)
    }
}

/// The names become columns, so they have to be plain ones.
fn check(fields: &[Field]) -> Result<()> {
    if !(1..=8).contains(&fields.len()) {
        return Err(Error("Name 1 to 8 fields.".into()));
    }
    for (n, Field { name, .. }) in fields.iter().enumerate() {
        let plain = name.len() <= 40 && name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        let taken = name.eq_ignore_ascii_case("message") || fields[..n].iter().any(|other| other.name.eq_ignore_ascii_case(name));
        if !plain || taken {
            return Err(Error(format!("\"{name}\" cannot be the name of a field. Use letters, digits and _, each name once, and not \"message\".")));
        }
    }
    Ok(())
}

/// The messages a query finds, each once.
fn matching(window: &Window, mask: &mut Mask, query: &str) -> Result<Vec<i64>> {
    let found = find(window, mask, &shown(query, mask)?, CEILING * 10)?;
    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    for row in &found.rows {
        let types::Value::Integer(id) = row[0] else {
            return Err(Error("The first column has to be the id of a message in mail.".into()));
        };
        if seen.insert(id) {
            ids.push(id);
        }
    }
    if found.total > found.rows.len() || ids.len() > CEILING {
        let many = if found.total > found.rows.len() { found.total } else { ids.len() };
        return Err(Error(format!("{many} messages match, and at most {CEILING} can be read at once. Narrow the query, or collect them in parts, such as year by year.")));
    }
    Ok(ids)
}

/// The next messages, as many as fit into one request; how many of them were shortened, and how
/// many have no text.
pub(super) fn batch(window: &Window, mask: &mut Mask, files: bool, ids: &[i64]) -> Result<(Batch, usize, usize)> {
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(", ");
    let mail = find(window, mask, &format!("SELECT id, from_name, from_address, date, subject, text FROM mail WHERE id IN ({list})"), BATCH)?.rows;
    let parts = match files {
        true => find(window, mask, &format!("SELECT message, name, text FROM files WHERE message IN ({list}) ORDER BY message, part"), usize::MAX)?.rows,
        false => Vec::new(),
    };
    let (mut batch, mut shortened, mut without_text) = (Batch { texts: Vec::new(), sent: String::new(), done: 0, partial: Vec::new() }, 0, 0);
    for id in ids {
        if let Some(row) = mail.iter().find(|row| row[0] == types::Value::Integer(*id)) {
            let mut body = text(&row[5]);
            let mut long = false;
            for part in parts.iter().filter(|part| part[0] == row[0]) {
                // Only whole parts are left out here: the end of a cut one could show half a name.
                long = body.chars().count() > LONGEST;
                if long {
                    break;
                }
                body += &format!("\n\nAttached file {}:\n{}", text(&part[1]), text(&part[2]));
            }
            let hidden = hide(mask, &[format!("{} <{}>", text(&row[1]), text(&row[2])), text(&row[4]), body]);
            let [from, subject, body] = &hidden[..] else { return Err(Error(format!("Message {id} could not be read."))) };
            long |= body.chars().count() > LONGEST;
            let body = if long { clip(body, LONGEST, usize::MAX) + "… (cut)" } else { body.clone() };
            let line = json!({ "message": id, "from": from, "date": text(&row[3]), "subject": subject, "text": body }).to_string();
            if !batch.texts.is_empty() && batch.sent.chars().count() + line.chars().count() > MOST {
                break;
            }
            batch.sent += &line;
            batch.sent.push('\n');
            batch.texts.push((*id, format!("{subject}\n{body}")));
            shortened += usize::from(long);
            without_text += usize::from(row[5] == types::Value::Null);
            if long || row[5] == types::Value::Null {
                batch.partial.push(*id);
            }
        }
        batch.done += 1;
    }
    Ok((batch, shortened, without_text))
}

fn instruction(fields: &[Field]) -> String {
    let wanted: Vec<String> = fields
        .iter()
        .map(|Field { name, about, kind }| {
            let form = match kind {
                Kind::Text => "text, in the words of the message",
                Kind::Number => "number with a point for the decimals and nothing else, as it stands in the message and never calculated",
                Kind::Date => "date as YYYY-MM-DD",
            };
            format!("\"{name}\" ({form}): {about}")
        })
        .collect();
    format!(
        "You read messages from a person's mail and write down facts from them. Each line is one message, as a JSON object. \
         Answer with one JSON object and nothing else, in this form: {{\"rows\": [{{\"message\": 1, \"{}\": …}}]}}. \
         Give at least one row for every message, with its number in \"message\", and several when it holds several such facts. Use null for what a message does not say; never guess.\n\n{}\n\n{ABOUT_THE_MAIL}",
        fields[0].name,
        wanted.join("\n")
    )
}

impl Found {
    /// Takes the rows out of an answer. One that broke off is left out whole, since nobody can
    /// tell what was still to come.
    fn add(&mut self, answer: &str, batch: &Batch, fields: &[Field], mask: &Mask) {
        if broke_off(answer, "rows") {
            return;
        }
        let shown: Vec<(i64, Vec<Decimal>)> = batch.texts.iter().map(|(id, text)| (*id, amounts_in(&mask.show(text)))).collect();
        for object in objects(answer) {
            let rows = object.get("rows").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object);
            for row in rows {
                let source = source_of(row.get("message")) as i64;
                let Some((id, amounts)) = shown.iter().find(|(id, _)| *id == source) else { continue };
                let mut cells = vec![types::Value::Integer(*id)];
                for field in fields {
                    let said = match row.get(&field.name) {
                        None | Some(Value::Null) => String::new(),
                        Some(Value::String(text)) => mask.show(text.trim()),
                        Some(other) => other.to_string(),
                    };
                    let cell = cell(field.kind, &said, amounts);
                    if !said.is_empty() && cell == types::Value::Null {
                        self.emptied += 1;
                        self.partial.insert(*id);
                    }
                    cells.push(cell);
                }
                self.from.insert(*id);
                self.rows.push(cells);
            }
        }
    }

    /// What the model is told of it.
    fn told(&self, name: &str, columns: &[String], matched: usize, stopped: Option<String>) -> String {
        let messages = |count: usize, one: &str, many: &str| match count {
            1 => format!("1 message {one}"),
            _ => format!("{count} messages {many}"),
        };
        let silent = matched - self.from.len();
        let mut said = match self.rows.len() {
            0 => vec![format!("No message gave a row, of {matched} that match, so there is no table. Look at some of them with open, and say more exactly what to look for.")],
            rows => vec![format!(
                "The table {name} ({}) has {rows} rows from {} of {matched} messages. message is the id in mail. Read it with sql; add up with round(sum(x), 2).",
                columns.join(", "),
                self.from.len()
            )],
        };
        if silent > 0 && !self.rows.is_empty() {
            said.push(format!("{}. To read what is missing, call collect again with id NOT IN (SELECT message FROM {name}) in the query.", messages(silent, "gave no row", "gave no row")));
        }
        match self.emptied {
            0 => {}
            1 => said.push("1 value was left empty, because it does not stand in its message or could not be read.".into()),
            many => said.push(format!("{many} values were left empty, because they do not stand in their message or could not be read.")),
        }
        if self.shortened > 0 {
            said.push(format!("{}.", messages(self.shortened, "was too long and was read only in part", "were too long and were read only in part")));
        }
        if self.without_text > 0 {
            said.push(format!("{} yet; remote_search can download it.", messages(self.without_text, "has no text on this computer", "have no text on this computer")));
        }
        said.extend(stopped.map(|why| format!("The reading stopped early: {why}")));
        said.join("\n")
    }
}

/// A value as the table holds it. A number has to stand in its message.
fn cell(kind: Kind, said: &str, amounts: &[Decimal]) -> types::Value {
    let value = match kind {
        Kind::Text => Some(said.to_string()).filter(|said| !said.is_empty()).map(types::Value::Text),
        Kind::Date => read_day(said).map(types::Value::Text),
        Kind::Number => [read_plain(said), read_amount(said)]
            .into_iter()
            .flatten()
            .find(|amount| amounts.iter().any(|there| there.same(*amount)))
            .and_then(|amount| amount.text().parse().ok())
            .map(types::Value::Real),
    };
    value.unwrap_or(types::Value::Null)
}

/// A day as YYYY-MM-DD, with or without a time after it, or as DD.MM.YYYY.
fn read_day(text: &str) -> Option<String> {
    let iso = text.split(['T', ' ']).next().unwrap_or_default();
    let day = NaiveDate::parse_from_str(iso, "%Y-%m-%d").or_else(|_| NaiveDate::parse_from_str(text, "%d.%m.%Y")).ok()?;
    Some(day.format("%Y-%m-%d").to_string()).filter(|day| day.len() == 10)
}

#[cfg(test)]
mod tests {
    use super::super::super::question::known;
    use super::super::super::evaluation::{add, attach, empty, mailbox, Mail, LENA};
    use super::super::super::fake_model::{line, model, Got, Says};
    use super::super::super::question::{answer, Question};
    use super::super::{tests::said, Desk};
    use super::*;
    use crate::db;
    use crate::state::AppState;
    use crate::sync::Silent;

    /// So many messages of Lena, each about an amount: 1.50 francs, 2.50 francs and so on.
    fn bills(count: i64) -> AppState {
        let conn = empty();
        for id in 1..=count {
            let body = format!("You paid {id}.50 francs on 2 May.");
            add(&conn, Mail { id, thread: &id.to_string(), day: "2026-05-02", from: LENA, to: "Katy Reid", subject: "Bill", body: &body, folder: 10 });
        }
        AppState::new(conn)
    }

    fn every(query: &str) -> Value {
        json!({ "query": query, "fields": [
            { "name": "amount", "about": "What was paid.", "kind": "number" },
            { "name": "day", "about": "When it was paid.", "kind": "date" },
            { "name": "who", "about": "Who wrote.", "kind": "text" },
        ] })
    }

    /// What a good model answers: the amount before "francs" of each message.
    fn rows(text: &str) -> Vec<Value> {
        let amount = |text: &str| text.split(" francs").next().unwrap().rsplit(' ').next().unwrap().to_string();
        objects(text)
            .iter()
            .map(|mail| json!({ "message": mail["message"], "amount": amount(mail["text"].as_str().unwrap()), "day": "2026-05-02", "who": mail["from"].as_str().unwrap().split(" <").next() }))
            .collect()
    }

    fn all(text: &str) -> Says {
        Says::Text(json!({ "rows": rows(text) }).to_string())
    }

    /// What the calls gave, one after the other, for a model that answers the batches so.
    async fn called(state: &AppState, says: impl Fn(usize, &str) -> Says + Send + Sync + 'static, calls: &[(&str, Value)]) -> (Vec<Result<String>>, Got) {
        let (server, got) = model(says).await;
        let line = line(state, &server, "t");
        let tools = Tools::new(&line, "How much?", Desk::new(known((&*state.conn()).into()).unwrap(), None), &Silent, false);
        let mut done = Vec::new();
        for (name, inputs) in calls {
            done.push(tools.call(name.to_string(), inputs.clone()).await);
        }
        (done, got)
    }

    fn sql(query: &str) -> (&'static str, Value) {
        ("sql", json!({ "query": query }))
    }

    #[tokio::test]
    async fn a_failed_collection_pauses_instead_of_answering_from_a_partial_table() {
        let state = bills(160);
        let (server, _) = model(|n, text| match n {
            0 => Says::Calls("collect", every("SELECT id FROM mail ORDER BY id")),
            1 | 2 => all(text),
            3 => Says::Fails("busy"),
            _ => Says::Text("Partial.".into()),
        }).await;
        let asked = Question { question: "How much?".into(), ..Question::default() };
        let result = answer(&line(&state, &server, "paused"), asked, &Silent).await;
        assert!(result.is_err_and(|e| e.0.contains("busy")));
    }

    #[tokio::test]
    async fn resumes_collection_and_the_final_answer_without_repeating_a_successful_batch() {
        use crate::ai::question::ask;
        use crate::ai::answer::Told;
        let state = bills(160);
        db::set_setting(&state.conn(), "ai_preview", "on").unwrap();
        let (server, got) = model(|n, text| match n {
            0 => Says::Calls("collect", every("SELECT id FROM mail ORDER BY id")),
            3 | 16 => Says::Fails("busy"),
            1..=15 => all(text),
            17 => Says::Calls("sql", json!({"query":"SELECT sum(amount) FROM collected_1"})),
            _ => Says::Text("The total is 12960 francs.".into()),
        }).await;
        let reviewed = std::sync::Mutex::new(Vec::new());
        let tell = |told| {
            if let Told::Review(review) = told {
                state.ai_calls.allow(&review.token, None);
                reviewed.lock().unwrap().push(review.token);
            }
        };
        let q = || Question { question: "How much?".into(), ..Question::default() };
        assert!(answer(&line(&state, &server, "a").telling(&tell), q(), &Silent).await.is_err());
        assert!(ask(&line(&state, &server, "b").telling(&tell), q(), &Silent, Some("a".into())).await.is_err());
        let result = ask(&line(&state, &server, "c").telling(&tell), q(), &Silent, Some("b".into())).await.unwrap();
        assert!(result.incomplete.is_none() && result.unproven.is_empty());
        assert_eq!(*reviewed.lock().unwrap(), ["a", "b", "c"]);
        let prompts = got.texts();
        assert_eq!(prompts.len(), 19);
        assert!(prompts[17].contains("collected_1") && !prompts[17].contains("You paid"));
        let ids = prompts[1..3].iter().chain(&prompts[4..16]).flat_map(|text| objects(text))
            .map(|r| r["message"].as_i64().unwrap()).collect::<Vec<_>>();
        assert_eq!(ids, (1..=160).collect::<Vec<_>>());
        assert!(!state.ai_calls.paused.contains("a") && !state.ai_calls.paused.contains("b"));
    }

    #[tokio::test]
    async fn resume_rechecks_access_and_stopping_discards_progress_before_sending() {
        use crate::ai::question::ask;
        for stop in [false, true] {
            let state = bills(16);
            let (server, got) = model(|n, text| match n {
                0 => Says::Calls("collect", every("SELECT id FROM mail ORDER BY id")),
                1 => all(text),
                _ => Says::Fails("busy"),
            }).await;
            let q = || Question { question: "How much?".into(), ..Question::default() };
            assert!(answer(&line(&state, &server, "a"), q(), &Silent).await.is_err());
            assert!(state.ai_calls.paused.contains("a"));
            if stop {
                state.ai_calls.stop("a");
            } else {
                state.conn().execute("DELETE FROM message_folders WHERE message_id=1", []).unwrap();
            }
            let result = ask(&line(&state, &server, "b"), q(), &Silent, Some("a".into())).await;
            assert!(result.is_err_and(|e| e.0.contains("start over")));
            assert_eq!(got.texts().len(), 3);
            assert!(!state.ai_calls.paused.contains("a"));
        }
    }

    #[tokio::test]
    async fn monthly_subscriptions_across_accounts_use_the_latest_status_and_separate_annual_costs() {
        let conn = empty();
        for (id, day, body) in [
            (1, "2026-10-10", "Music subscription paid EUR 9.50 monthly."),
            (2, "2026-11-10", "Music subscription paid EUR 9.50 monthly."),
            (3, "2026-11-11", "Storage subscription paid EUR 4.00 monthly."),
            (4, "2026-02-11", "Maps subscription paid EUR 120 annually."),
            (5, "2026-10-14", "Video subscription paid EUR 8 monthly."),
            (6, "2026-11-14", "Video subscription cancelled."),
        ] {
            add(&conn, Mail { id, thread: "bills", day, from: LENA, to: "Katy Reid", subject: "Subscription", body, folder: 10 });
        }
        conn.execute_batch("INSERT INTO accounts (id, address, display_name, kind) VALUES (2, 'work@example.org', 'Katy Reid', 'imap');
            INSERT INTO folders (id, account_id, path, name, role) VALUES (20, 2, 'Archive', 'Archive', 'archive');
            UPDATE messages SET account_id = 2 WHERE id = 3;
            UPDATE message_folders SET folder_id = 20 WHERE message_id = 3;").unwrap();
        let state = AppState::new(conn);
        let (server, got) = model(|n, _| match n {
            0 => Says::Calls("collect", json!({ "query": "SELECT id FROM mail WHERE words MATCH 'subscription'", "fields": [
                {"name":"service","about":"Which service","kind":"text"},
                {"name":"amount","about":"Price in EUR","kind":"number"},
                {"name":"period","about":"monthly, annual or cancelled","kind":"text"}
            ]})),
            1 => Says::Text(json!({"rows": [
                {"message":1,"service":"Music","amount":9.50,"period":"monthly"},
                {"message":2,"service":"Music","amount":9.50,"period":"monthly"},
                {"message":3,"service":"Storage","amount":4,"period":"monthly"},
                {"message":4,"service":"Maps","amount":120,"period":"annual"},
                {"message":5,"service":"Video","amount":8,"period":"monthly"},
                {"message":6,"service":"Video","period":"cancelled"}
            ]}).to_string()),
            2 => Says::Calls("sql", json!({"query": "WITH latest AS (SELECT service, period, amount, max(date) FROM collected_1 JOIN mail ON id = message GROUP BY service, account)
                SELECT round(sum(CASE WHEN period = 'monthly' THEN amount END), 2), round(sum(CASE WHEN period = 'annual' THEN amount / 12.0 END), 2) FROM latest"})),
            _ => Says::Text("EUR 13.50 monthly. Annual plans average another EUR 10 per month.".into()),
        }).await;
        let asked = Question { question: "HOW MUSH I PAY FOR MY SUBSCRIPTIONS EVERY MONTH".into(), ..Question::default() };
        let result = answer(&line(&state, &server, "t"), asked, &Silent).await.unwrap();
        assert!(got.bodies.lock().unwrap()[3].to_string().contains("[13.5,10.0]"));
        assert!(result.incomplete.is_none() && result.unproven.is_empty());
        let instruction = &got.requests.lock().unwrap()[0].0;
        assert!(instruction.contains("annual renewals") && instruction.contains("per currency"));
    }

    #[tokio::test]
    async fn monthly_subscriptions_warn_if_the_model_ignores_a_missing_receipt() {
        let state = bills(2);
        let (server, _) = model(|n, _| match n {
            0 => Says::Calls("collect", every("SELECT id FROM mail")),
            1 => Says::Text(json!({"rows":[{"message":1,"amount":1.50}]}).to_string()),
            2 => Says::Calls("sql", json!({"query":"SELECT sum(amount) FROM collected_1"})),
            _ => Says::Text("You pay 1.50 francs monthly.".into()),
        }).await;
        let asked = Question { question: "What do I pay for subscriptions each month?".into(), ..Question::default() };
        let result = answer(&line(&state, &server, "t"), asked, &Silent).await.unwrap();
        assert!(result.incomplete.is_some());
    }

    #[tokio::test]
    async fn monthly_subscriptions_give_the_model_one_chance_to_recover_a_missing_charge() {
        let state = bills(2);
        let (server, got) = model(|n, text| match n {
            0 | 4 => Says::Calls("collect", every("SELECT id FROM mail")),
            1 => Says::Text(json!({"rows":[{"message":1,"amount":1.50},{"message":2,"amount":99}]}).to_string()),
            2 => Says::Calls("sql", json!({"query":"SELECT sum(amount) FROM collected_1"})),
            3 => Says::Text("You pay 1.50 francs monthly.".into()),
            5 => all(text),
            6 => Says::Calls("sql", json!({"query":"SELECT sum(amount) FROM collected_2"})),
            _ => Says::Text("You pay 4.00 francs monthly.".into()),
        }).await;
        let asked = Question { question: "What do I pay for subscriptions each month?".into(), ..Question::default() };
        let result = answer(&line(&state, &server, "t"), asked, &Silent).await.unwrap();
        assert_eq!(result.text, "You pay 4.00 francs monthly.");
        assert!(result.incomplete.is_none() && result.unproven.is_empty());
        assert!(got.bodies.lock().unwrap()[4].to_string().contains("partial"));
    }

    #[tokio::test]
    async fn every_message_is_read_in_batches_into_a_table_that_sql_adds_up() {
        let state = bills(30);
        let calls = [
            ("collect", every("SELECT id, subject FROM mail")),
            sql("SELECT count(*), round(sum(amount), 2), min(day) FROM collected_1 WHERE amount IS NOT NULL"),
            sql("SELECT count(*) FROM mail JOIN collected_1 ON collected_1.message = mail.id WHERE mail.id = collected_1.amount - 0.5 AND 'Lena Vogt' = collected_1.who"),
            sql("SELECT who FROM collected_1 WHERE message = 1"),
        ];
        let (done, got) = called(&state, |_, text| all(text), &calls).await;
        let done: Vec<String> = done.into_iter().map(said).collect();
        assert!(done[0].starts_with("The table collected_1 (message, amount, day, who) has 30 rows from 30 of 30 messages."), "{}", done[0]);
        assert!(done[1].contains("[30,480,\"2026-05-02\"]") || done[1].contains("[30,480.0,\"2026-05-02\"]"), "{}", done[1]);
        assert!(done[2].contains("\n[30]\n"), "{}", done[2]);
        assert!(done[3].contains("[NAME_") && !done[3].contains("Lena"), "{}", done[3]);
        let texts = got.texts();
        assert_eq!(texts.iter().map(|text| objects(text).len()).collect::<Vec<_>>(), [12, 12, 6]);
        assert!(!texts.concat().contains("Lena") && !got.bodies.lock().unwrap()[0].to_string().contains("\"tools\""));
        let listed: i64 = state.conn().query_row("SELECT count(*) FROM ai_requests WHERE kind = 'ask' AND subject = 'How much?'", [], |row| row.get(0)).unwrap();
        assert_eq!(listed, 3);
    }

    #[tokio::test]
    async fn a_value_that_is_not_in_its_message_is_left_empty_and_a_row_of_no_message_is_dropped() {
        let state = bills(4);
        let answer = json!({ "rows": [
            { "message": 1, "amount": 2.5, "day": "soon", "who": " " }, // the amount of another message
            { "message": "2", "amount": "2.50 francs", "day": "02.05.2026" },
            { "message": 4711, "amount": 1.5 },
            { "message": 3, "amount": null, "day": null, "who": null },
        ] });
        let calls = [("collect", every("SELECT id FROM mail")), sql("SELECT * FROM collected_1 ORDER BY message")];
        let (done, _) = called(&state, move |_, _| Says::Text(answer.to_string()), &calls).await;
        let done: Vec<String> = done.into_iter().map(said).collect();
        assert!(done[0].contains("has 3 rows from 3 of 4 messages."), "{}", done[0]);
        assert!(done[0].contains("1 message gave no row") && done[0].contains("id NOT IN (SELECT message FROM collected_1)"), "{}", done[0]);
        assert!(done[0].contains("2 values were left empty"), "{}", done[0]);
        assert!(done[1].contains("[1,null,null,null]\n[2,2.5,\"2026-05-02\",null]\n[3,null,null,null]\n"), "{}", done[1]);
    }

    #[tokio::test]
    async fn what_was_read_stays_when_a_request_fails_or_an_answer_breaks_off() {
        let says = |n: usize, text: &str| match n {
            0 => Says::Text(format!("{{\"rows\": [{}, {{\"message\": 2", rows(text)[0])),
            1 => all(text),
            _ => Says::Fails("busy"),
        };
        let (done, _) = called(&bills(30), says, &[("collect", every("SELECT id FROM mail ORDER BY id")), sql("SELECT min(message), max(message) FROM collected_1")]).await;
        let done: Vec<String> = done.into_iter().map(said).collect();
        assert!(done[0].contains("has 12 rows from 12 of 30 messages.") && done[0].contains("18 messages gave no row"), "{}", done[0]);
        assert!(done[0].contains("The reading stopped early: The model server answered 500"), "{}", done[0]);
        assert!(done[1].contains("[13,24]"), "{}", done[1]);
        let (done, _) = called(&bills(3), |_, _| Says::Fails("busy"), &[("collect", every("SELECT id FROM mail")), sql("SELECT * FROM collected_1")]).await;
        assert!(done[0].as_ref().unwrap_err().0.contains("It said: busy"));
        assert!(done[1].is_err());
    }

    #[tokio::test]
    async fn stopping_it_ends_the_question() {
        let state = bills(30);
        let (server, got) = model(|n, text| match n {
            0 => Says::Calls("collect", every("SELECT id FROM mail")),
            1 => all(text),
            _ => Says::Nothing,
        })
        .await;
        let line = line(&state, &server, "t");
        let stop = async {
            got.until(|got| got.texts().len() == 3).await;
            state.ai_calls.stop("t");
        };
        let (answered, ()) = tokio::join!(answer(&line, Question { question: "how much?".into(), ..Question::default() }, &Silent), stop);
        assert!(answered.is_err());
        assert_eq!(got.texts().len(), 3); // nothing was sent after it
    }

    #[tokio::test]
    async fn a_call_that_cannot_work_says_why_and_sends_nothing() {
        let field = |name: &str| json!({ "name": name, "about": "", "kind": "text" });
        let with = |query: &str, fields: Vec<Value>| ("collect", json!({ "query": query, "fields": fields }));
        let one = "SELECT id FROM mail";
        let calls = [
            with(one, vec![]),
            with(one, vec![field("a b")]),
            with(one, vec![field("message")]),
            with(one, vec![field("who"), field("Who")]),
            with("SELECT subject FROM mail", vec![field("who")]),
            with("DELETE FROM messages", vec![field("who")]),
            with("SELECT id FROM mail WHERE id = 4711", vec![field("who")]),
        ];
        let (done, got) = called(&bills(601), |_, text| all(text), &calls).await;
        let words = ["Name 1 to 8 fields.", "\"a b\" cannot be", "\"message\" cannot be", "\"Who\" cannot be", "The first column has to be the id", "Only a single SELECT", "No message matches"];
        for (done, words) in done.into_iter().zip(words) {
            let said = done.unwrap_or_else(|error| error.0);
            assert!(said.contains(words), "{words}: {said}");
        }
        assert!(got.texts().is_empty());
        let (done, got) = called(&bills(601), |_, text| all(text), &[with(one, vec![field("who")])]).await;
        assert!(done[0].as_ref().unwrap_err().0.contains("601 messages match, and at most 600"));
        assert!(got.texts().is_empty());
    }

    #[tokio::test]
    async fn mail_that_may_not_be_sent_and_files_without_the_setting_stay_here() {
        for files in [false, true] {
            let conn = mailbox();
            attach(&conn, 5, "contract.pdf", Some(1), "The rent is 900 francs.");
            db::set_setting(&conn, "ai_files", if files { "on" } else { "off" }).unwrap();
            let (done, got) = called(&AppState::new(conn), |_, _| Says::Text("{\"rows\": []}".into()), &[("collect", every("SELECT id FROM mail"))]).await;
            let done = said(done.into_iter().next().unwrap());
            assert!(done.contains("No message gave a row"), "{done}");
            assert!(done.contains("1 message has no text on this computer"), "{done}");
            let text = got.texts().concat();
            let ids: Vec<i64> = objects(&text).iter().map(|mail| mail["message"].as_i64().unwrap()).collect();
            assert!(ids.contains(&5) && ![9, 14, 11, 12].iter().any(|id| ids.contains(id)), "{ids:?}");
            assert_eq!(text.contains("The rent is 900 francs."), files);
        }
    }

    #[tokio::test]
    async fn a_long_message_is_cut_and_the_model_is_told() {
        let conn = empty();
        for id in 1..=4 {
            let body = format!("{}\nYou paid 7 francs.", "a word ".repeat(1500));
            add(&conn, Mail { id, thread: "t", day: "2026-05-02", from: LENA, to: "Katy Reid", subject: "Long", body: &body, folder: 10 });
        }
        let says = |_: usize, text: &str| Says::Text(json!({ "rows": objects(text).iter().map(|mail| json!({ "message": mail["message"], "amount": 7 })).collect::<Vec<_>>() }).to_string());
        let (done, got) = called(&AppState::new(conn), says, &[("collect", every("SELECT id FROM mail"))]).await;
        let done = said(done.into_iter().next().unwrap());
        assert!(done.contains("4 messages were too long and were read only in part"), "{done}");
        assert!(done.contains("4 values were left empty"), "{done}"); // the amount stands in the part that was cut
        assert!(got.texts().iter().all(|text| text.chars().count() < 26_000) && got.texts().len() == 2);
    }
}
