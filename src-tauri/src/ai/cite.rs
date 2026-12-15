//! The messages an answer names: the model puts their ids in square brackets, and the person sees
//! numbers that lead to the list of sources.

use regex::Regex;

/// Puts numbers in place of the ids in brackets, and gives the ids in the order of their numbers.
/// An id that is not `known` leaves the text.
pub(super) fn numbered(text: &str, known: impl Fn(i64) -> bool) -> (String, Vec<i64>) {
    let named = named();
    let mut ids: Vec<i64> = Vec::new();
    let text = named.replace_all(text, |found: &regex::Captures| {
        let mut numbers = String::new();
        // One too long to be a number is no id either.
        for id in found[2].split(|c: char| !c.is_ascii_digit()).filter_map(|id| id.parse().ok()).filter(|id| known(*id)) {
            let at = ids.iter().position(|other| *other == id).unwrap_or_else(|| {
                ids.push(id);
                ids.len() - 1
            });
            numbers += &format!("[{}]", at + 1);
        }
        if numbers.is_empty() { numbers } else { format!("{}{numbers}", &found[1]) }
    });
    (text.into_owned(), ids)
}

/// The text without the ids it names.
pub(super) fn without_ids(text: &str) -> String {
    named().replace_all(text, "").into_owned()
}

fn named() -> Regex {
    Regex::new(r"(?i)([ \t]*)[\[【]\s*((?:(?:ids?|messages?)?\s*#?\d+\s*[,;]?\s*)+)[\]】]").expect("a pattern that is tested")
}

#[cfg(test)]
mod tests {
    fn numbered(text: &str) -> (String, Vec<i64>) {
        super::numbered(text, |id| id < 100)
    }

    #[test]
    fn ids_become_numbers_in_the_order_they_are_named() {
        assert_eq!(numbered("Two [12]. One [7]. Two again [12]."), ("Two [1]. One [2]. Two again [1].".into(), vec![12, 7]));
        assert_eq!(numbered("Both [12, 7] and [7; 12]."), ("Both [1][2] and [2][1].".into(), vec![12, 7]));
        assert_eq!(numbered("[id 12] [message 7] 【9】 [#3]"), ("[1] [2] [3] [4]".into(), vec![12, 7, 9, 3]));
    }

    #[test]
    fn an_id_nothing_was_read_under_is_left_out() {
        assert_eq!(numbered("Paid [400]. Sent [12, 400]."), ("Paid. Sent [1].".into(), vec![12]));
        assert_eq!(numbered("Nothing [99999999999999999999999]."), ("Nothing.".into(), vec![]));
    }

    #[test]
    fn other_brackets_stay() {
        let text = "[NAME_1] wrote [sic] on [2026-05-01] about [].";
        assert_eq!(numbered(text), (text.into(), vec![]));
    }
}
