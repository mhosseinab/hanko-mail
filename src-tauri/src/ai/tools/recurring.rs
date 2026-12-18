//! Current subscription costs. A model groups receipts and picks price positions.
//! Only the computer reads amounts, chooses the latest entry and adds them up.

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use chrono::Local;
use regex::Regex;
use rusqlite::types;
use serde::Deserialize;
use serde_json::{json, Value};

use super::super::agent::{ask_once, Task, Tool};
use super::super::amount::prices;
use super::super::prompts::ABOUT_THE_MAIL;
use super::super::text::{clip, objects};
use super::{find, hide, read, text, Tools, MOST, RECURRING};
use crate::db::Window;
use crate::error::Result;
use crate::guard::Mask;

pub(super) fn tool() -> Tool {
    Tool {
        name: RECURRING,
        about: "Final answer for an English question about the current monthly cost of all subscriptions across all mailboxes. Call this alone, before sql or collect. Searches receipts and cancellations in multiple languages, groups plans, verifies prices and computes cited subtotals locally. Not for historical spending, a specific merchant, account or conversation.".into(),
        inputs: json!({"type":"object","properties":{"terms":{"type":"array","maxItems":12,"items":{"type":"string"},
            "description":"Extra billing or renewal words to include in the local search. Use [] for the standard search."}},"required":["terms"]}),
    }
}

#[derive(Deserialize)]
struct Search {
    terms: Vec<String>,
}

const SEARCH: &str = "subscription* OR membership* OR renew* OR invoice* OR receipt* OR payment* OR paid OR billing OR recurring OR monthly OR annual* OR cancel* OR trial OR abo OR abonn* OR rechnung* OR zahlung* OR bezahlt OR verläng* OR monat* OR jähr* OR kündig* OR gekündigt OR kaufbeleg* OR buchung*";
const LIMIT: usize = 2000;
const BATCHES: usize = 12;

type Price = (&'static str, i64);

#[derive(serde::Serialize, serde::Deserialize)]
struct Receipt {
    id: i64,
    age: i64,
    account: String,
    strong: bool,
    monthly: bool,
    annual: bool,
    #[serde(deserialize_with = "super::saved::prices")]
    prices: Vec<Price>,
    sent: String,
}

static MONTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(monthly|per month|every month|each month|monatlich\w*|pro monat|je monat|1 monat)\b|/\s*(month|monat)\b").unwrap());
static YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(annual\w*|yearly|per year|every year|each year|1 year|jährlich\w*|pro jahr|1 jahr)\b|/\s*(year|jahr)\b").unwrap());
static STATUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(cancelled|canceled|cancellation|will not renew|won.t renew|expired|gekündigt|kündigung|beendet|nicht verlängert)\b").unwrap());
static PLAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(subscription|membership|renew|abo\b|abonnement|verlänger)").unwrap());

/// A monthly price in an offer, a terms update or an agreement need not be a charge.
/// Require a receipt or payment marker as well as the interval selected by the model.
fn payment(excerpt: &str) -> bool {
    static PAID: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?ix)\b(receipt|invoice|rechnung|kaufbeleg|bezahlt|abgebucht|zahlung\s+erhalten
        |payment\s+(received|successful|confirmed)|you\s+(paid|were\s+charged)
        |paid\s*[:\-]?\s*(?:[0-9$€£]|[a-z]{3}\s+[0-9]))"
    ).unwrap());
    static FREE: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)\b(free trial|trial is free|after your trial|kostenloses probeabo|amount paid\s*[$€£]?0[.,]00)\b"
    ).unwrap());
    PAID.is_match(excerpt) && !FREE.is_match(excerpt)
}

/// Preserve the beginning and the billing details even after a long header.
/// Only shorten text that has already gone through the mask.
fn excerpt(body: &str) -> String {
    static PRICE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[$€£]|\b(?:USD|EUR|GBP|CHF)\b").unwrap());
    let Some(price) = PRICE.find(body) else { return clip(body, 900, usize::MAX) };
    let before = body[..price.start()].chars().count();
    if before < 550 {
        return clip(body, 900, usize::MAX);
    }
    let near: String = body.chars().skip(before - 340).take(730).collect();
    format!("{} … {near}", clip(body, 170, usize::MAX))
}

fn scan(window: &Window, mask: &mut Mask, search: Search) -> Result<(Vec<Receipt>, bool)> {
    let mut terms = SEARCH.to_string();
    for term in search.terms.iter().take(12) {
        if (2..=40).contains(&term.len()) && term.chars().all(char::is_alphanumeric) {
            terms += &format!(" OR \"{term}\"");
        }
    }
    let sql = format!("SELECT id, date, subject, text, account FROM mail
        WHERE date >= date('now','-13 months') AND words MATCH '{terms}' ORDER BY date DESC, id DESC");
    let found = find(window, mask, &sql, LIMIT)?;
    let missing = "SELECT id FROM mail WHERE date >= date('now','-13 months') AND text IS NULL LIMIT 1";
    let partial = found.total > LIMIT || find(window, mask, missing, 1)?.total > 0;
    let today = Local::now().date_naive();
    let mut receipts = Vec::new();
    for row in found.rows {
        let types::Value::Integer(id) = row[0] else { continue };
        let Ok(date) = chrono::NaiveDateTime::parse_from_str(&text(&row[1]), "%Y-%m-%d %H:%M:%S") else { continue };
        let day = date.date();
        let age = (today - day).num_days();
        let body = format!("{}\n{}", text(&row[2]), text(&row[3]));
        let status = STATUS.is_match(&body);
        if !status && (prices(&body).is_empty() || age > 45 && !YEAR.is_match(&body) && !PLAN.is_match(&body)) {
            continue;
        }
        let hidden = hide(mask, &[text(&row[4]), body]);
        let body = hidden[1].split_whitespace().collect::<Vec<_>>().join(" ");
        let prices = prices(&body);
        let choices: Vec<_> = prices.iter().copied().map(money).collect();
        let excerpt = excerpt(&body);
        let paid = payment(&excerpt);
        let monthly = paid && MONTH.is_match(&excerpt);
        let annual = paid && YEAR.is_match(&excerpt);
        let strong = (monthly && age <= 45 || annual && !monthly) && PLAN.is_match(&excerpt) && !prices.is_empty();
        if age > 45 && monthly && !status && !annual {
            continue;
        }
        let sent = json!({"id":id, "date":day.to_string(), "account":hidden[0], "prices":choices, "excerpt":excerpt}).to_string();
        receipts.push(Receipt { id, age, account: hidden[0].clone(), strong, monthly, annual, prices, sent });
    }
    Ok((receipts, partial))
}

const RULES: &str = r#"Build selection rules for current subscriptions. Each input line is a masked receipt or notice.
Return one JSON object only: {"rules":[{"plan":"Acme Music","ids":[3,7],"kind":"monthly","price":2}],"ignore":[2,8]}.
Cover every input id exactly once. Use the exact id beside each excerpt. Keep distinct product names even when the billing company is the same. Group ids with the same plan, kind and 1-based position in their prices list. For monthly, annual and possible always set price to the list index (1 for the first). Choose the paid gross price, never tax, net, a date or an offer. Never calculate. Keep the same short plan name across receipts and cancellations, distinguish separate paid accounts. Use only these kinds:
monthly or annual: actual paid fixed subscription with explicit billing interval. A footer about how to cancel does not cancel a plan.
possible: payment to a subscription service like streaming with no explicit period. No shops, variable usage bills, domain purchases, instalments or one-off charges.
cancelled: ended, refunded or auto-renewal stopped, even if access remains. trial: free now or future charge. copy: duplicate payment processor receipt. Omit price for these three kinds.
Use ignore for unrelated mail, marketing, reminders, variable or one-time purchases. Do not ignore a real subscription receipt just because it is old."#;

pub(super) async fn run(tools: &Tools<'_>, inputs: Value) -> Result<String> {
    let search: Search = read(inputs)?;
    let (receipts, partial) = tools.look(move |window, mask, _| scan(window, mask, search)).await?;
    Progress::new(receipts, partial).finish(tools).await
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Progress {
    receipts: Vec<Receipt>,
    entries: BTreeMap<i64, Entry>,
    order: Vec<usize>,
    at: usize,
    retry: Vec<usize>,
    retrying: bool,
    partial: bool,
    pub(super) limit: usize,
}

impl Progress {
    fn new(receipts: Vec<Receipt>, partial: bool) -> Self {
        // Keep the original search limit even when a small model needs more requests.
        let mut order = (0..receipts.len()).collect::<Vec<_>>();
        order.sort_by_key(|&i| !receipts[i].strong);
        let all = order.iter().map(|&i| &receipts[i]).collect::<Vec<_>>();
        let mut end = 0;
        for _ in 0..BATCHES { end += batch(&all[end..]).len() }
        order.truncate(end);
        Self { receipts, partial, order, entries: BTreeMap::new(), at: 0, retry: Vec::new(), retrying: false, limit: 16 }
    }

    async fn read(&mut self, tools: &Tools<'_>) -> Result<()> {
        while self.at < self.order.len() {
            if !self.retrying {
                tools.reading(self.at, self.receipts.len());
            }
            let indices = &self.order[self.at..self.order.len().min(self.at + self.limit)];
            let pending = indices.iter().map(|&i| &self.receipts[i]).collect::<Vec<_>>();
            let next = batch(&pending);
            let missing = match select(tools, next).await {
                Err(error) if next.len() > 1 && crate::ai::agent::context_error(&error) => {
                    self.limit = tools.smaller_batch(next.len());
                    continue;
                }
                Err(error) if crate::ai::agent::context_error(&error) => {
                    tools.desk().plan.oversized += 1;
                    Vec::new()
                }
                result => apply(&result?, next, &mut self.entries),
            };
            if self.retrying {
                self.partial |= !missing.is_empty();
            } else {
                self.retry.extend(indices[..next.len()].iter().copied().filter(|&i| missing.iter().any(|r| r.id == self.receipts[i].id)));
            }
            self.at += next.len();
            let read = if self.retrying { tools.desk().step.read } else { self.at as i64 };
            tools.checkpoint(Some(super::checkpoint::Cursor::Receipts(self)), read).await?;
        }
        Ok(())
    }

    pub(super) async fn finish(mut self, tools: &Tools<'_>) -> Result<String> {
        if let Err(error) = self.read(tools).await {
            return Err(tools.pause(super::resume::Pending::Receipts(self), error));
        }
        if !self.retrying {
            tools.step(|step, _| step.read = self.at as i64);
            tools.checking();
            self.partial |= self.at != self.receipts.len();
            // One logical batch of skipped receipts and invalid choices.
            let retry = self.retry.iter().map(|&i| &self.receipts[i]).collect::<Vec<_>>();
            let count = batch(&retry).len();
            self.partial |= count != retry.len();
            self.order = self.retry[..count].to_vec();
            self.retrying = true;
            self.at = 0;
            if let Err(error) = self.read(tools).await {
                return Err(tools.pause(super::resume::Pending::Receipts(self), error));
            }
        }
        if self.partial {
            tools.desk().incomplete.insert(Vec::new(), "Some receipts were missing, unreadable or could not be verified. These subtotals may be incomplete.".into());
        }
        Ok(report(latest(&self.receipts, self.entries)))
    }
}

/// Compare in original date order, independent of how the model grouped batches.
/// A second payment notice on the same day can be in a different mailbox.
fn latest(receipts: &[Receipt], mut entries: BTreeMap<i64, Entry>) -> Vec<Entry> {
    let mut plans: BTreeMap<_, (i64, Entry)> = BTreeMap::new();
    for receipt in receipts {
        let Some(entry) = entries.remove(&receipt.id) else { continue };
        let key = entry.plan.to_lowercase().replace([' ', '-', '.'], "");
        // On the same day prefer a cancellation, then the receipt with the interval.
        let plan = (key, &receipt.account);
        if plans.get(&plan).is_none_or(|(age, old)| *age == receipt.age && entry.rank() > old.rank()) {
            plans.insert(plan, (receipt.age, entry));
        }
    }
    let mut unique: BTreeMap<_, Entry> = BTreeMap::new();
    for ((key, _), (age, entry)) in plans {
        let charge = (key, age, entry.price);
        if unique.get(&charge).is_none_or(|old| entry.rank() > old.rank()) {
            unique.insert(charge, entry);
        }
    }
    unique.into_values().collect()
}

fn batch<'a>(pending: &'a [&Receipt]) -> &'a [&'a Receipt] {
    let limit = if pending.first().is_some_and(|r| r.strong) { MOST / 3 } else { MOST };
    let mut size = 0;
    for (i, receipt) in pending.iter().enumerate() {
        size += receipt.sent.len() + 1;
        if i > 0 && (size > limit || i == 16) {
            return &pending[..i];
        }
    }
    pending
}

async fn select(tools: &Tools<'_>, batch: &[&Receipt]) -> Result<String> {
    let hiding = || tools.hidden();
    let instruction = format!("{RULES}\nToday is {}.\n{ABOUT_THE_MAIL}", Local::now().date_naive());
    let question = batch.iter().map(|r| r.sent.as_str()).collect::<Vec<_>>().join("\n");
    if batch.len() > 1 && !tools.fits(&instruction, &question) {
        return Err(crate::error::Error("context_length_exceeded".into()));
    }
    let task = Task { kind: "ask", subject: tools.subject, instruction: &instruction, question: &question, tools: Vec::new(), review: tools.review.then_some(&hiding), live: None };
    ask_once(tools.line, task).await
}

#[derive(Deserialize, PartialEq, Eq, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Monthly, Annual, Possible, Cancelled, Trial, Copy,
}

#[derive(Deserialize)]
struct Rule {
    plan: String,
    ids: Vec<i64>,
    kind: Kind,
    price: Option<usize>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Entry {
    plan: String,
    id: i64,
    kind: Kind,
    #[serde(deserialize_with = "super::saved::price")]
    price: Option<Price>,
    ambiguous: bool,
}

impl Entry {
    fn rank(&self) -> u8 {
        match self.kind {
            Kind::Cancelled | Kind::Trial => 3,
            Kind::Monthly | Kind::Annual => 2,
            Kind::Possible | Kind::Copy => 1,
        }
    }
}

/// Allow the name placeholders from this receipt. Other brackets could introduce
/// a citation which does not belong to the calculation.
fn valid_plan(plan: &str, receipt: &Receipt) -> bool {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[NAME_[0-9]+\]").unwrap());
    !plan.is_empty() && plan.len() <= 100 && !plan.contains(char::is_control)
        && !NAME.replace_all(plan, "").contains(['<', '>', '[', ']', '【', '】'])
        && NAME.find_iter(plan).all(|name| receipt.sent.contains(name.as_str()))
        && prices(plan).is_empty()
}

/// Apply each rule only to inputs it saw. Return unresolved receipts for a bounded retry.
fn apply<'a>(answer: &str, batch: &[&'a Receipt], entries: &mut BTreeMap<i64, Entry>) -> Vec<&'a Receipt> {
    let Some(object) = objects(answer).into_iter().find(|o| o.get("rules").is_some_and(Value::is_array)) else { return batch.to_vec() };
    let ignored: HashSet<i64> = object.get("ignore").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect();
    let rules: Vec<Rule> = object["rules"].as_array().unwrap().iter().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect();
    let mut retry = Vec::new();
    for &receipt in batch {
        let id = receipt.id;
        let mut matches = rules.iter().filter(|rule| rule.ids.contains(&id));
        let Some(rule) = matches.next() else {
            if !ignored.contains(&id) || receipt.strong {
                retry.push(receipt);
            }
            continue;
        };
        let plan = rule.plan.trim();
        if matches.next().is_some() || ignored.contains(&id) || !valid_plan(plan, receipt) {
            retry.push(receipt);
            continue;
        }
        let mut kind = rule.kind;
        if kind == Kind::Copy {
            if receipt.strong {
                retry.push(receipt);
            }
            continue;
        }
        let price = rule.price.and_then(|n| n.checked_sub(1)).and_then(|i| receipt.prices.get(i)).copied();
        if matches!(kind, Kind::Monthly | Kind::Annual | Kind::Possible) && price.is_none() {
            retry.push(receipt);
            continue;
        }
        if kind == Kind::Monthly && !receipt.monthly || kind == Kind::Annual && !receipt.annual {
            kind = Kind::Possible;
        }
        if (matches!(kind, Kind::Monthly | Kind::Possible) && receipt.age > 45) || (kind == Kind::Annual && receipt.age > 366) {
            continue;
        }
        let ambiguous = kind == Kind::Possible && receipt.prices.len() > 1;
        entries.insert(id, Entry { plan: plan.to_string(), id, kind, price, ambiguous });
    }
    retry
}

fn money((currency, cents): Price) -> String {
    format!("{currency} {}.{:02}", cents / 100, cents % 100)
}

fn report(plans: Vec<Entry>) -> String {
    let mut lines = Vec::new();
    for (kind, title) in [
        (Kind::Monthly, "Confirmed monthly"),
        (Kind::Annual, "Annual plans"),
        (Kind::Possible, "Possible subscriptions, frequency unverified"),
    ] {
        let mut totals: BTreeMap<&str, i128> = BTreeMap::new();
        let mut items = Vec::new();
        for entry in plans.iter().filter(|e| e.kind == kind) {
            let Some(price) = entry.price else { continue };
            if kind != Kind::Possible {
                *totals.entry(price.0).or_default() += i128::from(price.1);
            }
            let shown = if entry.ambiguous { "amount unclear".into() } else { money(price) };
            items.push(format!("• {}  {shown} [{}]", entry.plan, entry.id));
        }
        if items.is_empty() {
            if kind == Kind::Monthly {
                lines.push("No confirmed monthly subtotal.".into());
            }
            continue;
        }
        let sums = totals.into_iter().map(|(currency, cents)| {
            let cents = if kind == Kind::Annual { (cents + 6) / 12 } else { cents };
            format!("{currency} {}.{:02}", cents / 100, cents % 100)
        }).collect::<Vec<_>>().join(", ");
        let heading = match kind {
            Kind::Annual => format!("{title} (equivalent to {sums} per month)"),
            Kind::Possible => format!("{title} (excluded)"),
            _ => format!("{title} subtotal  {sums}"),
        };
        lines.push(format!("{heading}\n{}", items.join("\n")));
    }
    lines.push("Based on 13 months of locally available mail across all allowed accounts. Monthly payments must be from the last 45 days. Trials, cancellations and variable charges are excluded.".into());
    lines.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masked_plan_names_are_valid_but_forged_citations_are_not() {
        let receipt = Receipt {
            id: 8, account: "[EMAIL_1]".into(), age: 100, monthly: false, annual: true,
            strong: true, prices: vec![("EUR", 12000)], sent: "[NAME_3] annual plan".into(),
        };
        for (plan, accepted) in [("[NAME_3] annual", true), ("Bad [345]", false), ("[NAME_4]", false)] {
            let rule = json!({"rules":[{"plan":plan, "ids":[8], "kind":"annual", "price":1}]});
            let mut entries = BTreeMap::new();
            apply(&rule.to_string(), &[&receipt], &mut entries);
            assert_eq!(entries.contains_key(&8), accepted);
        }
    }
}

#[cfg(test)]
mod uncertain_prices {
    use super::*;

    #[test]
    fn ambiguous_payment_links_to_the_receipt_without_showing_an_unconfirmed_price() {
        let receipt = Receipt {
            id: 8, account: "[EMAIL_1]".into(), age: 3, monthly: false, annual: false,
            strong: false, prices: vec![("EUR", 750), ("EUR", 900)], sent: "Music payment".into(),
        };
        let rule = json!({"rules":[{"plan":"Music", "ids":[8], "kind":"monthly", "price":1}]});
        let mut entries = BTreeMap::new();
        apply(&rule.to_string(), &[&receipt], &mut entries);
        let text = report(latest(&[receipt], entries));
        assert!(text.contains("Music") && text.contains("[8]") && !text.contains("EUR"));
    }
}

#[cfg(test)]
mod payment_evidence {
    use super::*;
    use crate::ai::evaluation::{add, empty, Mail, LENA};

    #[test]
    fn future_prices_and_terms_are_not_proof_of_a_payment_even_if_the_model_says_monthly() {
        let conn = empty();
        let today = Local::now().date_naive().to_string();
        for (id, body) in [
            (1, "Starting next month your monthly plan will cost EUR 10.00. Terms of use for paid subscriptions."),
            (2, "Music monthly plan paid EUR 4.00."),
            (3, "Your trial is free. After your trial you will be charged EUR 6 monthly."),
        ] {
            add(&conn, Mail { id, thread: "bills", day: &today, from: LENA, to: "Katy Reid", subject: "Subscription", body, folder: 10 });
        }
        let window = Window::open(&conn, vec![], false, None, &[]).unwrap();
        let (receipts, _) = scan(&window, &mut Mask::default(), Search { terms: vec![] }).unwrap();
        let rules = json!({"rules":[
            {"plan":"Maps","ids":[1],"kind":"monthly","price":1},
            {"plan":"Music","ids":[2],"kind":"monthly","price":1},
            {"plan":"Video","ids":[3],"kind":"monthly","price":1}
        ]});
        let mut entries = BTreeMap::new();
        apply(&rules.to_string(), &receipts.iter().collect::<Vec<_>>(), &mut entries);
        let text = report(latest(&receipts, entries));
        assert!(text.contains("Confirmed monthly subtotal  EUR 4.00"), "{text}");
    }
}
