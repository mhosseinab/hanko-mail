//! A period report from permitted mail. The model classifies documents. The client
//! verifies the evidence, selects the period, reconciles copies and does the arithmetic.

mod documents;
mod evidence;
mod reconcile;
mod scans;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use chrono::NaiveDate;
use rusqlite::types;
use serde::Deserialize;
use serde_json::{json, Value};

use super::super::agent::{ask_once, Task, Tool};
use super::super::prompts::ABOUT_THE_MAIL;
use super::super::text::objects;
use super::{collect, find, read, Tools, FINANCIAL};
use crate::db::Window;
use crate::error::{Error, Result};
use crate::guard::Mask;

pub(super) fn tool() -> Tool {
    Tool {
        name: FINANCIAL,
        about: "Final English income, expenses and stated tax report for all allowed mail, grouped by currency and category. Use alone. Pass year and quarter for a calendar quarter, otherwise start and end for any date range. No tax liability or filing advice. Use sql instead for narrower searches.".into(),
        inputs: json!({"type":"object","properties":{
            "year":{"type":"integer","description":"Calendar year for a quarter"},
            "quarter":{"type":"integer","minimum":1,"maximum":4},
            "start":{"type":"string","description":"First day inclusive, YYYY-MM-DD"},
            "end":{"type":"string","description":"Last day inclusive, YYYY-MM-DD"},
            "basis":{"type":"string","enum":["payment","invoice"],"description":"Use payment unless invoice dates were requested."}
        },"required":["basis"]}),
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Basis {
    Payment,
    Invoice,
}

impl Basis {
    fn title(self) -> &'static str {
        match self {
            Self::Payment => "Payment dates",
            Self::Invoice => "Invoice dates",
        }
    }
}

#[derive(Deserialize)]
struct Request {
    start: Option<String>,
    end: Option<String>,
    year: Option<i32>,
    quarter: Option<u32>,
    basis: Basis,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Period {
    start: NaiveDate,
    end: NaiveDate,
    basis: Basis,
}

fn period(inputs: Value) -> Result<Period> {
    let Request { start, end, year, quarter, basis } = read(inputs)?;
    let invalid = || Error("Give a year and quarter (1 to 4), or a start and end in YYYY-MM-DD format.".into());
    let day = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| invalid());
    let (start, end) = match (year, quarter, start, end) {
        (Some(y @ 1..=9999), Some(q @ 1..=4), None, None) => {
            let start = NaiveDate::from_ymd_opt(y, 3 * q - 2, 1).ok_or_else(invalid)?;
            let end = start.checked_add_months(chrono::Months::new(3)).and_then(|d| d.pred_opt()).ok_or_else(invalid)?;
            (start, end)
        }
        (None, None, Some(a), Some(b)) => (day(&a)?, day(&b)?),
        _ => return Err(invalid()),
    };
    if end < start {
        return Err(Error("The last day must be on or after the first.".into()));
    }
    Ok(Period { start, end, basis })
}

const WORDS: &str = "invoice* OR receipt* OR payment* OR paid OR refund* OR credit* OR VAT OR tax OR payout* OR rechnung* OR zahlung* OR bezahlt OR quittung* OR erstatt* OR gutschrift* OR mwst OR umsatzsteuer";
const LIMIT: usize = 240;
type Currency = &'static str;

/// The envelope date only narrows discovery. A late invoice can still belong to the period.
fn candidates(window: &Window, mask: &mut Mask, files: bool, p: Period) -> Result<(Vec<i64>, bool)> {
    let range = format!("date >= date('{}','-45 days') AND date < date('{}','+46 days')", p.start, p.end);
    let mut ids = format!("SELECT id FROM mail WHERE words MATCH '{WORDS}'");
    if files {
        ids += &format!(" UNION SELECT message FROM files WHERE words MATCH '{WORDS}' UNION SELECT id FROM mail WHERE {range} AND pdf_status IS NOT NULL");
    }
    let sql = format!("SELECT id FROM mail WHERE {range} AND id IN ({ids}) ORDER BY date, id");
    let found = find(window, mask, &sql, LIMIT)?;
    let missing = format!("SELECT id FROM mail WHERE {range} AND text IS NULL LIMIT 1");
    let partial = found.total > LIMIT || find(window, mask, &missing, 1)?.total > 0;
    let ids = found.rows.iter().filter_map(|row| match row[0] {
        types::Value::Integer(id) => Some(id),
        _ => None,
    }).collect();
    Ok((ids, partial))
}

const EXTRACT: &str = r#"Read one masked mail record per line. Return JSON only:
{"rows":[{"message":1,"flow":"expense","category":"Software","date":"2026-07-02","gross":"EUR 120.00","tax":"EUR 20.00","reference":"AB-123"}],"review":[2],"ignore":[3]}.
Cover every message exactly once. Use one of its eligible_dates for that line's basis. Treat each attachment independently. If the date is "local", return "local" for that date. Use the supplied labelled_totals and stated_tax whenever present. A $ amount followed by USD is USD. For invoices include all issued bills even if payment is not recorded. Use the date in eligible_dates, never the due date. Prefer labelled_totals for confirmed payments, including ticket purchases and ticket changes in any currency. These are document dates verified locally. Payment receipts from merchants and processors for money the user paid are expenses. A completed card debit on booking counts as a payment. A successful refund to the user is an expense_refund. For airline tickets use the total charged, never cancellation penalties or examples. Never classify airline fees as VAT. Choose the stated date as YYYY-MM-DD. For payments use completed transaction dates including refund dates. For invoices require an invoice or credit note date. Copy the gross total and stated tax as separate strings with one currency each, for example "EUR 12.30". Keep a bare dollar sign unless the document states the currency. Prefer the shared invoice or order number over a processor ID. Copy it verbatim only if unambiguous. For tables use the final gross including additional charges and stated VAT amount. For German invoices distinguish net, VAT (Umsatzsteuer) and gross. Never calculate. Omit tax or reference if absent. Never use the email date, order date, due date, tax rate, subtotal or a future charge.
Flow from the mailbox owner's perspective: income for money received, expense for purchases, expense_refund for money returned to them, income_refund for money returned to their customer. Use short consistent alphabetical categories such as Sales, Software, Travel, Office or Other.
Include copies with the same reference. Use review for missing or ambiguous evidence, multiple transactions or unclear direction. Ignore unrelated mail, offers, reminders and cancelled orders. For payment dates require a completed transaction. For invoice dates use issued invoices and credit notes."#;

pub(super) async fn run(tools: &Tools<'_>, inputs: Value) -> Result<String> {
    let p = period(inputs)?;
    let (ids, partial) = tools.look(move |window, mask, files| candidates(window, mask, files, p)).await?;
    Progress { ids, partial, p, ledger: Ledger::default(), at: 0, group: 0, batches: VecDeque::new(), limit: collect::BATCH }.finish(tools).await
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Progress {
    ids: Vec<i64>,
    partial: bool,
    p: Period,
    ledger: Ledger,
    at: usize,
    group: usize,
    batches: VecDeque<collect::Batch>,
    pub(super) limit: usize,
}

impl Progress {
    pub(super) fn refresh_names(&mut self, mask: &mut Mask) {
        for batch in &mut self.batches {
            batch.sent = mask.hide_names(&batch.sent);
        }
    }

    async fn load(&mut self, tools: &Tools<'_>) -> Result<()> {
        let next = self.ids[self.at..self.ids.len().min(self.at + collect::BATCH)].to_vec();
        let mut docs = tools.look(move |w, m, files| documents::read(w, m, files, &next)).await?;
        let mut refresh = false;
        for id in docs.waiting() {
            let fetch = crate::extract::backfill::for_report(tools.line.state, id);
            // An offline mailbox leaves the missing-file warning in the report.
            refresh |= tools.line.stop.or(async { Ok(fetch.await.unwrap_or(false)) }).await?;
        }
        if refresh {
            let same = self.ids[self.at..self.at + docs.done].to_vec();
            docs = tools.look(move |w, m, files| documents::read(w, m, files, &same)).await?;
        }
        self.group = docs.done;
        for (reason, ids) in docs.issues {
            self.ledger.issues.entry(reason).or_default().extend(ids);
        }
        for mut batch in docs.batches {
            documents::select_dates(&mut batch, self.p, &mut self.ledger.issues, &tools.desk().mask);
            if !batch.texts.is_empty() { self.batches.push_back(batch) }
        }
        for (id, part) in docs.opened {
            tools.desk().opened.entry(id).or_default().insert(part);
        }
        Ok(())
    }

    async fn read(&mut self, tools: &Tools<'_>) -> Result<()> {
        let instruction = format!("{EXTRACT}\n{ABOUT_THE_MAIL}");
        let hiding = || tools.hidden();
        while self.at < self.ids.len() {
            tools.reading(self.at, self.ids.len());
            if self.batches.is_empty() { self.load(tools).await? }
            while let Some(batch) = self.batches.front_mut() {
                if batch.texts.len() > 1 && batch.texts.len() <= self.limit && !tools.fits(&instruction, &batch.sent) {
                    self.limit = tools.smaller_batch(batch.texts.len());
                }
                if batch.texts.len() > self.limit {
                    let texts = batch.texts.split_off(self.limit);
                    let offset = batch.sent.match_indices('\n').nth(self.limit - 1)
                        .ok_or_else(|| Error("The document rows could not be separated.".into()))?.0 + 1;
                    let sent = batch.sent.split_off(offset);
                    self.batches.insert(1, collect::Batch { partial: Vec::new(), done: texts.len(), texts, sent });
                    continue;
                }
                let task = Task { kind: "ask", subject: tools.subject, instruction: &instruction, question: &batch.sent, tools: Vec::new(), review: tools.review.then_some(&hiding), live: None };
                match ask_once(tools.line, task).await {
                    Err(error) if batch.texts.len() > 1 && crate::ai::agent::context_error(&error) => {
                        self.limit = tools.smaller_batch(batch.texts.len());
                        continue;
                    }
                    Err(error) if crate::ai::agent::context_error(&error) => {
                        tools.desk().plan.oversized += 1;
                        self.ledger.review.insert(batch.texts[0].0);
                    }
                    result => self.ledger.add(self.p, batch, &result?),
                }
                self.batches.pop_front();
                if !self.batches.is_empty() {
                    tools.checkpoint(Some(super::checkpoint::Cursor::Report(self)), self.at as i64).await?;
                }
            }
            self.at += self.group;
            tools.checkpoint(Some(super::checkpoint::Cursor::Report(self)), self.at as i64).await?;
        }
        Ok(())
    }

    pub(super) async fn finish(mut self, tools: &Tools<'_>) -> Result<String> {
        if let Err(error) = self.read(tools).await {
            return Err(tools.pause(super::resume::Pending::Report(self), error));
        }
        tools.checking();
        scans::read(tools, self.p, &mut self.ledger).await?;
        self.ledger.reconcile();
        tools.step(|step, _| step.read = self.at as i64);
        if self.partial || !self.ledger.review.is_empty() || !self.ledger.issues.is_empty() {
            tools.desk().incomplete.insert(Vec::new(), "Some documents were missing, exceeded the search limit or need review. Report totals are partial.".into());
        }
        Ok(self.ledger.report(self.p))
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Flow {
    Income,
    Expense,
    IncomeRefund,
    ExpenseRefund,
}

#[derive(Deserialize)]
struct Row {
    message: i64,
    flow: Flow,
    category: String,
    date: String,
    gross: String,
    tax: Option<String>,
    reference: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Transaction {
    id: i64,
    date: NaiveDate,
    flow: Flow,
    category: String,
    #[serde(deserialize_with = "super::saved::currency")]
    currency: Currency,
    gross: i64,
    tax: Option<i64>,
    references: BTreeSet<String>,
    sources: BTreeSet<i64>,
    counterpart: Option<NaiveDate>,
    conflict: bool,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Ledger {
    transactions: Vec<Transaction>,
    review: BTreeSet<i64>,
    copies: usize,
    confirmed_scans: BTreeSet<i64>,
    supporting: Vec<Transaction>,
    issues: documents::Issues,
}

impl Ledger {
    fn add(&mut self, p: Period, batch: &collect::Batch, answer: &str) {
        let mut pending: BTreeSet<_> = batch.texts.iter().map(|(id, _)| *id).collect();
        let reason = "Documents the model could not verify";
        let Some(response) = objects(answer).into_iter().find(|o| o.get("rows").is_some_and(Value::is_array)) else {
            self.issues.entry(reason.into()).or_default().extend(pending);
            return;
        };
        let ids = |key| response.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect::<BTreeSet<_>>();
        let (ignore, review) = (ids("ignore"), ids("review"));
        let rows: Vec<Row> = response["rows"].as_array().unwrap().iter().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect();
        for (id, text) in &batch.texts {
            if batch.partial.contains(id) || review.contains(id) {
                continue;
            }
            let mut matching = rows.iter().filter(|row| row.message == *id);
            let Some(row) = matching.next() else { continue };
            if matching.next().is_some() || ignore.contains(id) {
                continue;
            }
            let basis = documents::basis(text, p.basis);
            let Some(transaction) = evidence::verified(row, text, basis) else { continue };
            pending.remove(id);
            if basis != p.basis {
                self.supporting.push(transaction);
            } else if (p.start..=p.end).contains(&transaction.date) {
                self.record(transaction);
            }
        }
        if !pending.is_empty() {
            self.issues.entry(reason.into()).or_default().extend(pending);
        }
    }

    fn report(self, p: Period) -> String {
        let mut lines = vec![format!("{} from {} through {}", p.basis.title(), p.start, p.end)];
        let mut groups = BTreeMap::<_, BTreeMap<_, Totals>>::new();
        for t in self.transactions.iter().filter(|t| !t.conflict) {
            if let Some(other) = t.counterpart {
                let (invoice, payment) = match p.basis {
                    Basis::Invoice => (t.date, other),
                    Basis::Payment => (other, t.date),
                };
                lines.push(format!("Reconciled {} · invoice {invoice} · payment {payment} {}", money(t.currency, t.gross.into()), citations(&t.sources)));
            }
            let income = matches!(t.flow, Flow::Income | Flow::IncomeRefund);
            let category = groups.entry(t.currency).or_default().entry((income, &t.category)).or_default();
            category.add(t);
        }
        if groups.is_empty() {
            lines.push("No verified transactions for this period.".into());
        }
        for (code, categories) in groups {
            let (mut income, mut expenses) = (Totals::default(), Totals::default());
            let mut details = Vec::new();
            for ((incoming, category), total) in categories {
                let (side, subtotal) = if incoming { ("Income", &mut income) } else { ("Expenses", &mut expenses) };
                subtotal.gross += total.gross;
                subtotal.tax += total.tax;
                subtotal.missing |= total.missing;
                let tax = total.stated(code);
                details.push(format!("• {side} / {category}  {} · stated tax {tax} {}", money(code, total.gross), total.sources));
            }
            lines.push(format!("Income {} · Expenses {} · Balance {}\nTax on income {} · Tax on expenses {}\n{}",
                money(code, income.gross), money(code, expenses.gross), money(code, income.gross - expenses.gross),
                income.stated(code), expenses.stated(code), details.join("\n")));
        }
        let unmatched: BTreeSet<_> = self.transactions.iter().filter(|t| !t.conflict && t.counterpart.is_none())
            .flat_map(|t| t.sources.iter().copied()).collect();
        if !unmatched.is_empty() {
            let other = if p.basis == Basis::Payment { "invoice" } else { "payment" };
            lines.push(format!("Included by the selected date, without a separate matched {other} {}", citations(&unmatched)));
        }
        if !self.confirmed_scans.is_empty() {
            lines.push(format!("AI-read scans you confirmed {}", citations(&self.confirmed_scans)));
        }
        for (reason, ids) in self.issues {
            lines.push(format!("Review · {reason} {}", citations(&ids)));
        }
        if !self.review.is_empty() {
            lines.push(format!("Review · conflicting or ambiguous matches {}", citations(&self.review)));
        }
        lines.push(format!("{} duplicate copies excluded. Gross amounts include stated tax. Refunds reduce their original category. Based on locally available mail sent within 45 days of the period or during it. Tax liability and deductibility are outside this report.", self.copies));
        lines.join("\n\n")
    }
}

#[derive(Default)]
struct Totals {
    gross: i128,
    tax: i128,
    missing: bool,
    sources: String,
}

impl Totals {
    fn stated(&self, code: &str) -> String {
        match (self.tax, self.missing) {
            (0, true) => "unknown".into(),
            (n, true) => format!("{} plus unknown amounts", money(code, n)),
            (n, false) => money(code, n),
        }
    }

    fn add(&mut self, t: &Transaction) {
        let sign = if matches!(t.flow, Flow::IncomeRefund | Flow::ExpenseRefund) { -1 } else { 1 };
        self.gross += sign * i128::from(t.gross);
        self.tax += sign * i128::from(t.tax.unwrap_or_default());
        self.missing |= t.tax.is_none();
        self.sources += &citations(&t.sources);
    }
}

fn money(code: &str, cents: i128) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    format!("{code} {sign}{}.{:02}", cents.abs() / 100, cents.abs() % 100)
}

fn citations(ids: &BTreeSet<i64>) -> String {
    ids.iter().map(|id| format!("[{id}]")).collect()
}
