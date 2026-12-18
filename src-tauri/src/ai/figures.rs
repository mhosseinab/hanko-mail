//! Whether the figures of an answer stand in what the model read.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::amount::{amounts_in, amounts_written, read_plain, Decimal};
use super::cite::without_ids;

/// The figures of an answer, as it writes them, that nothing in `read` gives.
#[cfg(test)]
fn unproven(answer: &str, read: &str) -> Vec<String> {
    unsupported(answer, read, &Default::default())
}

/// Exact evidence survives eviction of the text that supplied it.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Evidence(std::collections::HashSet<Decimal>);

impl Evidence {
    pub(super) fn add(&mut self, text: &str) {
        self.0.extend(text.lines().flat_map(in_line));
    }
}

pub(super) fn unsupported(answer: &str, given: &str, evidence: &Evidence) -> Vec<String> {
    static LISTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*[0-9]{1,2}[.)]\s").expect("a pattern that is tested"));
    let proven: Vec<Decimal> = given.lines().flat_map(in_line).collect();
    let mut unproven: Vec<String> = Vec::new();
    for (written, figure) in amounts_written(&LISTED.replace_all(&without_ids(answer), "")) {
        if !unproven.contains(&written) && !proven.iter().chain(&evidence.0).any(|exact| figure.rounds(*exact)) {
            unproven.push(written);
        }
    }
    unproven
}

/// The figures of one line that a tool gave back. A row of a table is a list in JSON.
fn in_line(line: &str) -> Vec<Decimal> {
    let in_text = |text: &str| [amounts_in(text), in_dates(text)].concat();
    let Ok(row) = serde_json::from_str::<Vec<Value>>(line) else {
        return in_text(line);
    };
    let in_cell = |cell: &Value| match cell {
        Value::Number(number) => read_plain(&number.to_string()).into_iter().collect(),
        cell => in_text(cell.as_str().unwrap_or_default()),
    };
    row.iter().flat_map(in_cell).collect()
}

/// The day, month and year of every date in digits.
fn in_dates(text: &str) -> Vec<Decimal> {
    static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([0-9]+)[-./]([0-9]+)[-./]([0-9]+)").expect("a pattern that is tested"));
    DATE.captures_iter(text).flat_map(|date| [1, 2, 3].map(|part| read_plain(&date[part]))).flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_that_was_read_nowhere_is_named_once() {
        let read = "[\"id\",\"total\"]\n[12,1234.5]\n[13,\"paid 900\"]\n2 rows.";
        assert_eq!(unproven("In all CHF 1'234.50 and 900 francs [12]. Not 777.10, and not 777.10 [13].", read), ["777.10"]);
        assert_eq!(unproven("Nothing is owed.", ""), [""; 0]);
    }

    #[test]
    fn a_figure_may_be_rounded_and_have_another_sign() {
        let read = "[\"sum\",\"low\"]\n[1234.5600000000001,-50]";
        assert!(unproven("1'234.56, about 1'235, and a loss of 50", read).is_empty());
        assert_eq!(unproven("1'234.57 or 1'234", read), ["1'234.57", "1'234"]);
    }

    #[test]
    fn the_parts_of_a_date_are_read_from_it() {
        assert!(unproven("On 3 May 2026, not 12 June 2025.", "2026-05-03T10:00:00Z and 12.06.2025").is_empty());
        assert_eq!(unproven("On 4 May 2026.", "2026-05-03"), ["4"]);
    }

    #[test]
    fn ids_and_placeholders_are_no_figures() {
        assert!(unproven("Paid [400]. By [NAME_1].", "").is_empty());
    }

    #[test]
    fn the_cells_of_a_row_are_figures_of_their_own() {
        let read = "[3,12]\n[123.456]";
        assert!(unproven("3 of 12, and 123.46", read).is_empty());
        assert_eq!(unproven("3.12 and 123456", read), ["3.12", "123456"]);
    }

    #[test]
    fn the_numbers_of_a_list_are_no_figures() {
        assert!(unproven("1. Pay the rent\n 2) Call back", "").is_empty());
        assert_eq!(unproven("7 are open.", ""), ["7"]);
    }
}
