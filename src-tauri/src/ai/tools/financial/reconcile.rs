//! Match on evidence in the documents. Equal prices alone cannot settle invoices.
use super::{Ledger, Transaction};

impl Transaction {
    fn same_reference(&self, other: &Self) -> bool {
        !self.references.is_disjoint(&other.references) && self.flow == other.flow
    }

    /// Some processors append a settlement suffix to the merchant's order ID.
    /// Require a long mixed code and independent agreement on date and money.
    fn order_match(&self, other: &Self) -> bool {
        if self.flow != other.flow || self.date != other.date || !self.consistent(other) { return false }
        self.references.iter().any(|a| other.references.iter().any(|b| {
            let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
            short.len() >= 10 && short.contains(|c: char| c.is_ascii_alphabetic())
                && short.contains(|c: char| c.is_ascii_digit()) && long.bytes().all(|c| c.is_ascii_alphanumeric())
                && long.strip_prefix(short).is_some_and(|suffix| (1..=8).contains(&suffix.len()))
        }))
    }

    fn consistent(&self, other: &Self) -> bool {
        let currencies_match = self.currency == other.currency
            || matches!((self.currency, other.currency), ("$", "USD" | "CAD" | "AUD" | "NZD" | "HKD" | "SGD")
                | ("USD" | "CAD" | "AUD" | "NZD" | "HKD" | "SGD", "$"));
        currencies_match && self.gross == other.gross
            && self.tax.zip(other.tax).is_none_or(|(a, b)| a == b)
    }

    fn link(&mut self, other: &Self) {
        self.sources.extend(&other.sources);
        self.references.extend(other.references.iter().cloned());
        if self.currency == "$" { self.currency = other.currency }
        self.tax = self.tax.or(other.tax);
    }
}

impl Ledger {
    pub(super) fn record(&mut self, item: Transaction) {
        for old in &mut self.transactions {
            if old.same_reference(&item) {
                if old.date == item.date && old.consistent(&item) {
                    old.link(&item);
                    self.copies += 1;
                } else {
                    old.conflict = true;
                    self.review.insert(item.id);
                }
                return;
            }
            if old.date == item.date && old.currency == item.currency && old.flow == item.flow
                && old.gross == item.gross && (old.references.is_empty() || item.references.is_empty()) {
                if old.id == item.id && old.consistent(&item) {
                    old.link(&item);
                    self.copies += 1;
                } else {
                    self.review.insert(item.id);
                }
                return;
            }
        }
        self.transactions.push(item);
    }

    pub(super) fn reconcile(&mut self) {
        let unique: Vec<_> = self.supporting.iter().map(|other| {
            self.transactions.iter().filter(|t| t.order_match(other)).count() == 1
        }).collect();
        for t in &mut self.transactions {
            for (other, &unique) in self.supporting.iter().zip(&unique) {
                if t.same_reference(other) || (unique && t.order_match(other)) {
                    if t.consistent(other) && t.counterpart.is_none_or(|date| date == other.date) {
                        t.counterpart = Some(other.date);
                        t.link(other);
                    } else {
                        t.conflict = true;
                        self.review.insert(other.id);
                    }
                }
            }
            if t.conflict {
                self.review.extend(&t.sources);
            }
        }
        self.review.extend(&self.failed);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{evidence::verified, Basis, Flow, Ledger, Row};

    #[test]
    fn processor_references_can_append_a_suffix_to_the_order_and_zero_tax_needs_proof() {
        let payment = Row { message: 1, date: "2026-07-14".into(), category: "Books".into(), flow: Flow::Expense,
            gross: "EUR 12.00".into(), tax: Some("EUR 0.00".into()), reference: Some("PP-133".into()) };
        let text = "Paid 2026-07-14. Transaction PP-133. Invoice ID AB3CD456XY9A10. Total EUR 12.00.";
        let paid = verified(&payment, text, Basis::Payment).unwrap();
        assert_eq!(paid.tax, None);
        let invoice = Row { message: 2, reference: None, tax: Some("EUR 2.00".into()), ..payment };
        let bill = "Invoice date 2026-07-14. Order ID AB3CD456XYDocument No. 1234567. VAT EUR 2.00. Total EUR 12.00.";
        let mut ledger = Ledger::default();
        ledger.record(paid);
        ledger.supporting.push(verified(&invoice, bill, Basis::Invoice).unwrap());
        ledger.reconcile();
        assert_eq!(ledger.transactions[0].tax, Some(200));
        assert_eq!(ledger.transactions[0].sources.len(), 2);
    }
}
