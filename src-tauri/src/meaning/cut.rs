//! Cuts a text into passages short enough for the model.

use std::cmp::Reverse;

/// The longest passage, in characters. A Chinese, Japanese or Korean one counts as two: 1,000 of
/// those are up to 730 tokens, and the models read 512.
const SIZE: usize = 1000;
/// How far a passage may reach back into the one before, so a thought on the border is whole in one.
const OVERLAP: usize = 150;

/// The text in passages of at most `SIZE` characters that overlap a little. They start and end
/// between lines or sentences, else between words, else anywhere.
pub fn passages(text: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let byte = |at: usize| chars.get(at).map_or(text.len(), |c| c.0);
    let mut found = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let mut room = SIZE;
        let fits = chars[start..].iter().map_while(|c| room.checked_sub(width(c.1)).map(|left| room = left)).count();
        let mut end = start + fits;
        if end < chars.len() {
            end = (start + fits / 2..=end).max_by_key(|at| border(&chars, *at)).unwrap_or(end);
        }
        let passage = text[byte(start)..byte(end)].trim();
        if !passage.is_empty() {
            found.push(passage);
        }
        if end == chars.len() {
            break;
        }
        // Of equal borders the first: the most overlap.
        start = (end - OVERLAP..end).min_by_key(|at| Reverse(border(&chars, *at))).unwrap_or(end);
    }
    found
}

fn width(c: char) -> usize {
    match c {
        '\u{2e80}'..='\u{d7ff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}' => 2,
        _ => 1,
    }
}

/// How good a place to cut is in front of this character.
fn border(chars: &[(usize, char)], at: usize) -> u8 {
    let before = |n: usize| at.checked_sub(n).map_or(' ', |i| chars[i].1);
    match before(1) {
        '\n' => 3,
        '。' | '！' | '？' => 2,
        c if c.is_whitespace() && matches!(before(2), '.' | '!' | '?' | '…' | '؟' | '۔') => 2,
        c if c.is_whitespace() => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every passage is at most SIZE long, and together they leave out only white space.
    fn check(text: &str) -> Vec<&str> {
        let all = passages(text);
        let mut covered = 0;
        for piece in &all {
            assert!(piece.chars().count() <= SIZE);
            let start = piece.as_ptr() as usize - text.as_ptr() as usize;
            assert!(start <= covered || text[covered..start].trim().is_empty());
            assert!(start + piece.len() > covered, "a passage adds nothing");
            covered = start + piece.len();
        }
        assert!(text[covered..].trim().is_empty());
        all
    }

    #[test]
    fn a_short_text_is_one_passage_and_an_empty_one_none() {
        assert_eq!(passages("  Lunch at noon?\n"), ["Lunch at noon?"]);
        assert!(passages("").is_empty());
        assert!(passages(" \n\u{3000} ").is_empty());
    }

    #[test]
    fn passages_end_at_a_line_before_a_sentence() {
        let text = "One short sentence here. ".repeat(30) + "\n" + &"Another one there. ".repeat(60);
        assert!(check(&text)[0].ends_with("sentence here."));
        assert!(check(&text)[0].len() < 750);
    }

    #[test]
    fn passages_start_and_end_between_sentences() {
        for (sentence, end) in [
            ("The invoice for June is attached. ", '.'),
            ("فاکتور ماه ژوئن پیوست شده است؟ ", '؟'),
            ("六月分の請求書を添付しました。", '。'),
        ] {
            let text = sentence.repeat(300);
            let all = check(&text);
            assert!(all.len() > 3);
            for piece in all {
                assert!(piece.ends_with(end), "{piece}");
                assert!(piece.starts_with(&sentence[..6]), "{piece}");
            }
        }
    }

    #[test]
    fn chinese_japanese_and_korean_passages_are_half_as_long() {
        for sentence in ["六月分の請求書を添付しました。", "六月份的发票已附上，请查收。", "유월 청구서를 첨부했습니다. "] {
            let text = sentence.repeat(300);
            let all = check(&text);
            let longest = all.iter().map(|p| p.chars().count()).max().unwrap();
            assert!((SIZE / 2 - 30..=SIZE / 2 + 120).contains(&longest), "{longest}");
        }
        assert_eq!(check(&"漢".repeat(1200))[0].chars().count(), SIZE / 2);
    }

    #[test]
    fn neighbours_overlap_a_little() {
        let text: String = (0..400).map(|n| format!("Item {n} is here. ")).collect();
        for pair in check(&text).windows(2) {
            let start = pair[1].as_ptr() as usize;
            let end = pair[0].as_ptr() as usize + pair[0].len();
            assert!((20..=OVERLAP).contains(&(end - start)), "{}", end - start);
        }
    }

    #[test]
    fn a_number_is_not_the_end_of_a_sentence() {
        let text = "total 1234.50 paid ".repeat(100);
        assert!(check(&text).iter().all(|p| !p.ends_with("1234.")));
    }

    #[test]
    fn any_unicode_is_cut_without_harm() {
        for unit in ["a", "é", "漢", "👩‍👩‍👧‍👦", "e\u{301}", "\u{200f}س", "\r\n", "\u{0}", "\u{2028}", "x\u{a0}", "。", ". "] {
            for count in [1, 499, 500, 501, 999, 1000, 1001, 3333] {
                check(&unit.repeat(count));
            }
        }
    }
}
