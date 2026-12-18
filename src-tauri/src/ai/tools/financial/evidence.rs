//! Check interpreted fields against the masked document, allowing different ways
//! of writing the same date and amount. Envelope dates are never evidence.
use std::sync::LazyLock;

use chrono::NaiveDate;
use regex::Regex;

use super::{money, Basis, Row, Transaction};
use crate::guard::Mask;
use crate::ai::amount::{amounts_with_currency, read_amount};

fn label(basis: Basis) -> &'static Regex {
    static PAYMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?ix)\b(paid|date\s+paid|payment\s+(received|sent|date)|refund\s+(received|issued|date)
        |transaction\s+(?:id\b.{1,55}?)?date|transaktionsdatum|refunded|charged
        |bezahlt|zahlungseingang|zahlungsdatum|erstattet)\s*(on|am)?\s*[:\-]?\s*$"
    ).unwrap());
    static INVOICE: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)\b(invoice(?: date)?|invoiced|invoice issued|date of issue|credit note date|rechnungsdatum|gutschriftsdatum)\s*(on|am)?\s*[:\-]?\s*$"
    ).unwrap());
    match basis {
        Basis::Payment => &PAYMENT,
        Basis::Invoice => &INVOICE,
    }
}

fn parse_date(raw: &str) -> Option<NaiveDate> {
    let normalized = raw.trim().to_lowercase().replace(". ", " ")
        .replace("jänner", "january").replace("januar ", "january ").replace("februar ", "february ")
        .replace("märz", "march").replace("mai ", "may ").replace("juni", "june").replace("juli", "july")
        .replace("oktober", "october").replace("okt ", "oct ").replace("dezember", "december").replace("dez ", "dec ");
    if normalized.contains('/') {
        let eu = NaiveDate::parse_from_str(&normalized, "%d/%m/%Y").ok();
        let us = NaiveDate::parse_from_str(&normalized, "%m/%d/%Y").ok();
        return match (eu, us) {
            (Some(a), Some(b)) if a != b => None,
            _ => eu.or(us),
        };
    }
    ["%Y-%m-%d", "%d.%m.%Y", "%B %d, %Y", "%b %d, %Y", "%d %B %Y", "%d %b %Y"]
        .iter().find_map(|fmt| NaiveDate::parse_from_str(&normalized, fmt).ok())
}

pub(super) fn dates(text: &str, basis: Basis) -> impl Iterator<Item = NaiveDate> + '_ {
    static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?ix)(?:\d{4}-\d{1,2}-\d{1,2}|\d{1,2}[./]\d{1,2}[./]\d{4}
        |\d{1,2}\.?\s+\p{L}{3,10}\.?\s+\d{4}|\p{L}{3,10}\s+\d{1,2},\s+\d{4})\b"
    ).unwrap());
    static NEGATED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(not|never|will be|to be|nicht)\s+$").unwrap());
    DATE.find_iter(text).filter_map(move |found| {
        let before = &text[..found.start()];
        // A booking alone does not establish a payment. A receipt can also
        // explicitly confirm that the card was debited on booking.
        let booking = before.trim_end_matches([' ', ':']).to_lowercase().ends_with("booking date");
        if matches!(basis, Basis::Payment) && booking && text.to_lowercase().contains("we have debited") {
            return parse_date(found.as_str());
        }
        if matches!(basis, Basis::Payment) && before.trim_end_matches([' ', ':']).to_lowercase().ends_with("buchungsdatum")
            && text.to_lowercase().contains("belastet") {
            return parse_date(found.as_str());
        }
        // Some PDF tables export all column titles before the row of dates.
        // A date is unambiguous only when the entire row agrees.
        if matches!(basis, Basis::Invoice) {
            static TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bshipping date invoice date\s*.{0,24}$").unwrap());
            if TABLE.is_match(before) {
                let first = parse_date(found.as_str())?;
                let row: String = text[found.start()..].chars().take(35).collect();
                let cells: Vec<_> = DATE.find_iter(&row).map(|d| parse_date(d.as_str())).collect();
                return (cells.len() >= 2 && cells.iter().all(|d| *d == Some(first))).then_some(first);
            }
        }
        let start = label(basis).find(before)?.start();
        if NEGATED.is_match(&before[..start]) {
            return None;
        }
        parse_date(found.as_str())
    })
}

type Price = (&'static str, i64);

fn price(value: &str) -> Option<Price> {
    match amounts_with_currency(value).as_slice() {
        [one] if read_amount(value).is_some() => Some(*one),
        _ => None,
    }
}

/// In "Total $3.50 USD" the explicit currency wins. Do not convert an
/// unqualified dollar amount using the currency of a different line.
fn explicit_currency(text: &str, (code, cents): Price) -> &'static str {
    static DOLLAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"\$\s*(\d+(?:[.,]\d+)*)\s*(USD|CAD|AUD|NZD|HKD|SGD)\b"
    ).unwrap());
    if code == "$" {
        for found in DOLLAR.captures_iter(text) {
            if let Some((explicit, amount)) = price(&format!("{} {}", &found[2], &found[1])) {
                if amount == cents {
                    return explicit;
                }
            }
        }
    }
    code
}

/// Only a literal month inside a date is restored for local checking. Never put
/// the restored value back into the JSON sent to the model.
pub(super) fn restore_months(text: &str, mask: &Mask) -> String {
    static HIDDEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"\b\d{1,2}\.?\s+(\[NAME_\d+\])\.?\s+\d{4}\b"
    ).unwrap());
    HIDDEN.replace_all(text, |m: &regex::Captures| {
        let local = mask.show(&m[0]);
        if parse_date(&local).is_some() { local } else { m[0].to_string() }
    }).into_owned()
}

pub(super) fn totals(text: &str) -> Vec<String> {
    static TOTAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)\b(?:total|amount paid|invoice amount|gesamtbetrag(?: brutto)?)\s*:?\s*((?:[€$£]|[a-z]{3}\b)\s*\d+(?:[.,]\d+)*|\d+(?:[.,]\d+)*\s*(?:[€$£]|[a-z]{3}\b))"
    ).unwrap());
    if let Some((_, gross, _)) = bill(text) {
        return vec![money("EUR", gross.into())];
    }
    let mut totals = Vec::new();
    for m in TOTAL.captures_iter(text) {
        if let Some(p) = price(&m[1]) {
            let shown = money(explicit_currency(text, p), i128::from(p.1));
            if !totals.contains(&shown) {
                totals.push(shown);
            }
        }
    }
    totals
}

/// A rate following "VAT" is not a tax amount. Accept only a stated currency amount.
fn taxes(text: &str) -> Vec<Price> {
    static TAX: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?ix)\b(?:vat|tax|mwst|ust|umsatzsteuer)\.?\s*(?:charged\s*)?(?:at\s*)?(?:-\s*(?:\p{L}{2,25}|\[NAME_\d+\])\s*)?
        (?:\(?\d{1,2}(?:[.,]\d+)?\s*%\)?\s*)?:?\s*
        ((?:[€$£]|[a-z]{3}\b)\s*\d+(?:[.,]\d+)*|\d+(?:[.,]\d+)*\s*(?:[€$£]|[a-z]{3}\b))"
    ).unwrap());
    TAX.captures_iter(text).filter(|m| {
        let before = text[..m.get(0).unwrap().start()].trim_end().to_lowercase();
        !before.ends_with("excluding") && !before.ends_with("before")
    }).filter_map(|m| price(&m[1])).collect()
}

pub(super) fn verified(row: &Row, text: &str, basis: Basis) -> Option<Transaction> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut found = dates(&text, basis);
    let date = if row.date == "local" {
        let first = found.next()?;
        if found.any(|d| d != first) { return None }
        first
    } else {
        let date = parse_date(&row.date)?;
        if !found.any(|d| d == date) { return None }
        date
    };
    let (currency, gross, tax) = amounts(row, &text)?;
    let category = row.category.trim();
    if category.is_empty() || category.len() > 48 || !category.chars().all(|c| c.is_alphabetic() || " -&/".contains(c)) {
        return None;
    }
    if row.reference.as_ref().is_some_and(|r| r.len() < 3 || !text.contains(r)) {
        return None;
    }
    Some(Transaction { id: row.message, flow: row.flow, category: category.into(), date, currency, gross, tax, references: references(&text, row),
        sources: [row.message].into(), counterpart: None, conflict: false })
}

fn amounts(row: &Row, text: &str) -> Option<(&'static str, i64, Option<i64>)> {
    let value = price(&row.gross)?;
    let (currency, mut gross) = (explicit_currency(text, value), value.1);
    let summary = bill(text);
    if let Some((subtotal, payable, _)) = summary {
        if currency == "EUR" && gross == subtotal { gross = payable }
    }
    let totals = totals(text);
    if !totals.is_empty() && !totals.contains(&money(currency, gross.into())) { return None }
    let mut stated = match summary {
        Some((_, _, tax)) => vec![("EUR", tax)],
        None => taxes(text),
    };
    if let Some(tax) = total_vat(text, currency, gross) {
        stated = vec![(currency, tax)];
    }
    stated.extend(table_tax(text, currency, gross));
    let available = amounts_with_currency(text);
    let supported = !totals.is_empty() || available.iter().any(|&p| p.1 == gross && explicit_currency(text, p) == currency);
    if gross == 0 || !supported || stated.contains(&value) {
        return None;
    }
    let table = balanced_tax(text, currency, gross);
    if let Some(tax) = table {
        // In a table the first price after VAT can be the tax base.
        stated.retain(|p| p.1 != gross - tax);
        stated.push((currency, tax));
    }
    for (code, _) in &mut stated {
        if *code == "$" && currency != "$" && explicit_currency(text, ("$", gross)) == currency {
            *code = currency;
        }
    }
    stated.sort_unstable();
    stated.dedup();
    let tax = match &row.tax {
        None => match stated.as_slice() {
            [(code, amount)] if *code == currency && *amount < gross => Some(*amount),
            _ => None,
        },
        Some(value) => {
            let (code, cents) = price(value)?;
            // A model sometimes fills a missing tax field with zero. Keep the
            // independently verified gross, without claiming VAT was zero.
            if cents == 0 && code == currency && stated.is_empty() {
                return Some((currency, gross, None));
            }
            if (code != currency && !(code == "$" && explicit_currency(text, ("$", gross)) == currency)) || cents > gross || !stated.contains(&(currency, cents)) {
                return None;
            }
            Some(cents)
        }
    };
    Some((currency, gross, tax))
}

/// Flattened tables put the VAT heading before several columns. Require
/// an explicit amount in the tax position and check net + VAT = gross.
fn table_tax(text: &str, currency: &'static str, gross: i64) -> Option<Price> {
    static VAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bvat amount\b").unwrap());
    static AMOUNT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d+[.,]\d{2}\b").unwrap());

    let mut matched = None;
    for label in VAT.find_iter(text) {
        let section: String = text[label.end()..].chars().take(180).collect();
        let cells = AMOUNT.find_iter(&section).filter(|m| !section[m.end()..].trim_start().starts_with('%'))
            .filter_map(|m| price(&format!("{currency} {}", m.as_str())).map(|p| p.1)).collect::<Vec<_>>();
        let tax = cells.windows(3).find(|a| a[0] == gross && a[1].checked_add(a[2]) == Some(gross)).map(|a| a[2]);
        if let Some(tax) = tax {
            if matched.is_some_and(|t| t != tax) { return None }
            matched = Some(tax);
        }
    }
    matched.map(|tax| (currency, tax))
}

fn references(text: &str, row: &Row) -> std::collections::BTreeSet<String> {
    static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)\b(?:invoice|order|receipt|rechnung|bestellung)(?:\s+(?:number|id|no\.?|nr\.?))?[: #]+([a-z0-9][a-z0-9-]{4,60})\b"
    ).unwrap());
    let mut codes = CODE.captures_iter(text).map(|m| m[1].to_ascii_uppercase())
        .map(|code| code.strip_suffix("DOCUMENT").unwrap_or(&code).to_owned())
        .filter(|s| s.contains(|c: char| c.is_ascii_digit()) && (s.len() >= 6 || s.contains(|c: char| c.is_ascii_alphabetic())))
        .collect::<std::collections::BTreeSet<_>>();
    if let Some(code) = row.reference.as_ref().filter(|r| r.len() <= 64 && r.contains(|c: char| c.is_ascii_digit())
        && r.contains(|c: char| c.is_ascii_alphabetic()) && !r.contains(['[', ']'])) {
        codes.insert(code.to_ascii_uppercase());
    }
    codes
}

/// A VAT breakdown may give net and tax side by side, with the gross
/// repeated elsewhere. Check both cells and the currency before using it.
fn balanced_tax(text: &str, currency: &str, gross: i64) -> Option<i64> {
    static ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)\bVAT\b[^€$£]{0,50}([€$£]\s*\d+(?:[.,]\d+)*)\s*\)?\s+([€$£]\s*\d+(?:[.,]\d+)*)"
    ).unwrap());
    let mut taxes = std::collections::BTreeSet::new();
    for row in ROW.captures_iter(text) {
        let (a, net) = price(&row[1])?;
        let (b, tax) = price(&row[2])?;
        if a == b && explicit_currency(text, (a, gross)) == currency && net.checked_add(tax) == Some(gross) {
            taxes.insert(tax);
        }
    }
    (taxes.len() == 1).then(|| *taxes.first().unwrap())
}

/// Only replace an intermediate subtotal when both printed sums reconcile.
/// Other layouts go through normal document verification.
fn bill(text: &str) -> Option<(i64, i64, i64)> {
    static BILL: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)\bumsatzsteuer\b.{0,30}?€\s*(\d+[.,]\d{2})\s+(\d+[.,]\d{2})\s+rechnungsbetrag\s+inkl\.?\s+ust\.?\s*(\d+[.,]\d{2}).{0,95}?\s(\d+[.,]\d{2}).{0,36}?\bbetrag\s*€\s*(\d+[.,]\d{2})\b"
    ).unwrap());
    let mut matches = BILL.captures_iter(text);
    let cells = matches.next()?;
    if matches.next().is_some() { return None }
    let cents = |n: usize| price(&format!("EUR {}", &cells[n])).map(|p| p.1);
    let (net, tax, subtotal, fee, payable) = (cents(1)?, cents(2)?, cents(3)?, cents(4)?, cents(5)?);
    (net.checked_add(tax)? == subtotal && subtotal.checked_add(fee)? == payable).then_some((subtotal, payable, tax))
}

/// The VAT for the entire booking follows the grand total. Individual tickets
/// can each have their own VAT line earlier in the document.
fn total_vat(text: &str, currency: &str, gross: i64) -> Option<i64> {
    static TOTAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r"(?i)\bgesamtbetrag\s*:?\s*€\s*(\d+[.,]\d{2})\s+inkl\.?\s+ust\.?[^€]{0,12}€\s*(\d+[.,]\d{2})\b"
    ).unwrap());
    let found = TOTAL.captures(text)?;
    let tax = price(&format!("EUR {}", &found[2]))?.1;
    (currency == "EUR" && price(&format!("EUR {}", &found[1]))?.1 == gross && tax < gross).then_some(tax)
}
