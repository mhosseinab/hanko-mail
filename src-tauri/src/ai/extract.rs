//! The table a model fills from mail: each row is checked against the message it names, and the
//! days, the amounts and the sums are worked out here, not by the model.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde_json::{Map, Value};

use super::amount::{amounts_in, currencies_in, currency_code, is_currency, read_amount, read_plain, Decimal};
use super::answer::{Row, Total};
use super::checks::{source_of, Sent};
use super::text::objects;

/// A number in JSON with more digits than this may have lost some on the way.
const DIGITS_OF_A_NUMBER: usize = 15;

/// The rows of an answer, with the placeholders still in them. None when no table can be read.
pub(super) fn read_rows(answer: &str, sent: &Sent) -> Option<Vec<Row>> {
    let objects = objects(answer);
    let tables: Vec<&Vec<Value>> = objects.iter().filter_map(|object| object.get("rows")?.as_array()).collect();
    let lines: Vec<&Map<String, Value>> = if tables.is_empty() {
        // Cut off at the end, or given without the object around the rows.
        objects.iter().filter(|object| object.contains_key("what") || object.contains_key("amount")).collect()
    } else {
        tables.into_iter().flatten().filter_map(Value::as_object).collect()
    };
    if lines.is_empty() && !objects.iter().any(|object| object.contains_key("rows")) {
        return None;
    }
    Some(lines.into_iter().filter_map(|line| read_row(line, sent)).collect())
}

fn read_row(line: &Map<String, Value>, sent: &Sent) -> Option<Row> {
    let text = |name: &str| line.get(name).and_then(Value::as_str).unwrap_or_default().trim().to_string();
    let (what, quote) = (text("what"), text("quote"));
    let said = match line.get("amount") {
        Some(Value::Number(number)) => number.to_string(),
        _ => text("amount"),
    };
    if what.is_empty() && said.is_empty() {
        return None;
    }
    let source = Some(source_of(line.get("source"))).filter(|&source| sent.has(source)).unwrap_or(0);
    let amount = match line.get("amount") {
        Some(Value::Number(_)) if said.len() > DIGITS_OF_A_NUMBER => None,
        Some(Value::Number(_)) => read_plain(&said),
        _ => read_amount(&said),
    };
    let quoted = sent.holds(source, &quote);
    let currency = currency_of(&text("currency"))
        .or_else(|| currency_of(&said))
        .or_else(|| currency_of(&quote).filter(|_| quoted && amount.is_some()));
    let confirmed = quoted
        && (said.is_empty() || amount.is_some_and(|amount| amounts_in(&quote).into_iter().any(|found| found.same(amount))))
        && (said.is_empty() || currency.is_none_or(|code| stands(code, &quote, sent.text(source))));
    Some(Row {
        source,
        what,
        amount: amount.map(Decimal::text),
        currency: currency.map(str::to_string),
        due: read_day(&text("due")),
        quote,
        confirmed,
    })
}

/// The one currency a text names. None when it names none, or several.
fn currency_of(text: &str) -> Option<&'static str> {
    currency_code(text).or_else(|| match currencies_in(text)[..] {
        ["$"] => Some("USD"),
        [code] => Some(code),
        _ => None,
    })
}

/// Whether the quote names this currency or, when it names none, the rest of the message does.
fn stands(code: &str, quote: &str, message: &str) -> bool {
    let mut named = currencies_in(quote);
    if named.is_empty() {
        named = currencies_in(message);
    }
    named.into_iter().any(|named| is_currency(code, named))
}

/// A day as YYYY-MM-DD, with or without a time after it, or as DD.MM.YYYY.
pub(super) fn read_day(text: &str) -> Option<String> {
    let iso = text.split(['T', ' ']).next().unwrap_or_default();
    let day = NaiveDate::parse_from_str(iso, "%Y-%m-%d").or_else(|_| NaiveDate::parse_from_str(text, "%d.%m.%Y")).ok()?;
    Some(day.format("%Y-%m-%d").to_string()).filter(|day| day.len() == 10)
}

/// Rows by due date, those without one last, each once; and the sum of the confirmed ones.
pub(super) fn arrange(rows: Vec<Row>) -> (Vec<Row>, Vec<Total>) {
    let mut kept: Vec<Row> = Vec::new();
    for row in rows {
        // Two rows that name no message cannot be said to be the same one.
        if row.source == 0 || !kept.contains(&row) {
            kept.push(row);
        }
    }
    kept.sort_by(|a, b| (a.due.is_none(), &a.due).cmp(&(b.due.is_none(), &b.due)));
    // A sum that is too large to hold is left out rather than shown wrong.
    let mut sums: BTreeMap<(bool, &str), Option<Decimal>> = BTreeMap::new();
    for row in kept.iter().filter(|row| row.confirmed) {
        let Some(amount) = row.amount.as_deref().and_then(read_plain) else { continue };
        let currency = row.currency.as_deref().unwrap_or_default();
        sums.entry((currency.is_empty(), currency))
            .and_modify(|sum| *sum = sum.and_then(|sum| sum.plus(amount)))
            .or_insert(Some(amount));
    }
    let totals = sums
        .into_iter()
        .filter_map(|((_, currency), sum)| Some(Total { currency: currency.into(), amount: sum?.text() }))
        .collect();
    (kept, totals)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "[1] From: A\nSubject: Rent\n\n";
    const TWO: &str = "[2] From: B\nSubject: Boat\n\n";

    fn rows(answer: &str) -> Option<Vec<Row>> {
        let text = format!("{ONE}The rent is CHF 1'234.50, due on 5 May 2026. A credit of -50.00 CHF is open.\n\n---\n\n{TWO}Please pay 45.00 by Friday. All prices in EUR.");
        read_rows(answer, &Sent::new(&text, &[ONE.into(), TWO.into()], 1))
    }

    fn row(answer: &str) -> (Option<String>, Option<String>, Option<String>, bool) {
        let row = rows(&format!("{{\"rows\": [{answer}]}}")).unwrap().remove(0);
        (row.amount, row.currency, row.due, row.confirmed)
    }

    #[test]
    fn a_row_is_confirmed_by_its_quote_its_amount_and_its_currency() {
        let said = |amount: &str, currency: &str, confirmed| (Some(amount.to_string()), Some(currency.to_string()), None, confirmed);
        let rent = r#""source": 1, "what": "Rent", "quote": "The rent is CHF 1'234.50""#;
        assert_eq!(row(&format!(r#"{{{rent}, "amount": "1'234.50", "currency": "CHF", "due": "2026-05-05"}}"#)), (Some("1234.50".into()), Some("CHF".into()), Some("2026-05-05".into()), true));
        // A number in place of a text, and the currency taken from the quote.
        assert_eq!(row(&format!(r#"{{{rent}, "amount": 1234.5}}"#)), said("1234.50", "CHF", true));
        assert_eq!(row(&format!(r#"{{{rent}, "amount": "1234.60", "currency": "CHF"}}"#)), said("1234.60", "CHF", false));
        assert_eq!(row(&format!(r#"{{{rent}, "amount": "1234.50", "currency": "EUR"}}"#)), said("1234.50", "EUR", false));
        // A quote of another message, and a credit that is made a debt.
        assert_eq!(row(r#"{"source": 2, "amount": "1234.50", "currency": "CHF", "quote": "The rent is CHF 1'234.50"}"#), said("1234.50", "CHF", false));
        assert_eq!(row(r#"{"source": 1, "amount": "50", "currency": "CHF", "quote": "A credit of -50.00 CHF"}"#), said("50.00", "CHF", false));
        assert_eq!(row(r#"{"source": 1, "amount": "-50", "currency": "CHF", "quote": "A credit of -50.00 CHF"}"#), said("-50.00", "CHF", true));
        // The quote names no currency: it has to stand elsewhere in the same message.
        let boat = r#""source": 2, "what": "Boat", "quote": "Please pay 45.00 by Friday", "amount": "45.00""#;
        assert_eq!(row(&format!(r#"{{{boat}, "currency": "EUR"}}"#)), said("45.00", "EUR", true));
        assert_eq!(row(&format!(r#"{{{boat}, "currency": "USD"}}"#)), said("45.00", "USD", false));
        assert_eq!(row(&format!("{{{boat}}}")), (Some("45.00".into()), None, None, true));
    }

    #[test]
    fn what_cannot_be_read_is_left_open() {
        let quote = r#""source": 2, "what": "Boat", "quote": "Please pay 45.00 by Friday""#;
        assert_eq!(row(&format!(r#"{{{quote}, "amount": "forty-five", "due": "Friday"}}"#)), (None, None, None, false));
        assert_eq!(row(&format!(r#"{{{quote}, "amount": 4.5e30}}"#)).0, None);
        // No amount is said: only the quote counts.
        assert_eq!(row(&format!(r#"{{{quote}, "amount": "", "due": "31.12.2026"}}"#)), (None, None, Some("2026-12-31".into()), true));
        assert_eq!(row(&format!(r#"{{{quote}, "amount": null, "due": "2026-02-30"}}"#)), (None, None, None, true));
        // A message that was not sent.
        let made_up = rows(r#"{"rows": [{"source": 9, "what": "Fee", "amount": "45.00", "quote": "Please pay 45.00 by Friday"}]}"#).unwrap();
        assert_eq!((made_up[0].source, made_up[0].confirmed), (0, false));
        assert!(rows("There are no amounts in this mail.").is_none());
        assert_eq!(rows(r#"{"rows": []}"#).unwrap(), []);
        assert_eq!(rows(r#"{"rows": [{"source": 1}]}"#).unwrap(), []);
        // Without the object around it, or cut off at the end.
        assert_eq!(rows(r#"[{"source": 1, "what": "Rent"}, {"source": 2, "what": "Boat"}]"#).unwrap().len(), 2);
        assert_eq!(rows(r#"{"rows": [{"source": 1, "what": "Rent"}, {"source": 2, "wh"#).unwrap().len(), 1);
    }

    #[test]
    fn rows_are_sorted_by_day_and_only_confirmed_ones_are_added_up() {
        let row = |source, amount: Option<&str>, currency: Option<&str>, due: Option<&str>, confirmed| Row {
            source, what: "x".into(), amount: amount.map(Into::into), currency: currency.map(Into::into), due: due.map(Into::into), quote: "q".into(), confirmed,
        };
        let a = row(1, Some("0.10"), Some("CHF"), None, true);
        let b = row(2, Some("0.20"), Some("CHF"), Some("2026-12-01"), true);
        let c = row(3, Some("7.00"), Some("EUR"), Some("2026-11-01"), true);
        let d = row(4, Some("9.00"), Some("CHF"), Some("2026-11-01"), false);
        let e = row(0, Some("5.00"), None, None, false);
        let f = row(5, Some("3.00"), None, None, true);
        let g = row(5, None, Some("USD"), None, true);
        let all = [a.clone(), b.clone(), a.clone(), c.clone(), d.clone(), e.clone(), e.clone(), f.clone(), g.clone()];
        let (rows, totals) = arrange(all.to_vec());
        // The same row of the same message counts once; lines of no known message are all kept.
        assert_eq!(rows, [c, d, b, a, e.clone(), e, f, g]);
        let totals: Vec<(&str, &str)> = totals.iter().map(|t| (t.currency.as_str(), t.amount.as_str())).collect();
        assert_eq!(totals, [("CHF", "0.30"), ("EUR", "7.00"), ("", "3.00")]);
    }
}
