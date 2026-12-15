//! An answer written in HTML: what of it is kept, and its words alone.

use std::collections::HashSet;
use std::sync::LazyLock;

use mail_parser::decoders::html::html_to_text;
use regex::Regex;

const KEPT: [&str; 18] = ["p", "br", "ul", "ol", "li", "table", "thead", "tbody", "tr", "th", "td", "h1", "h2", "h3", "h4", "strong", "em", "b"];

/// The answer with its paragraphs, lists and tables, and nothing else. None when it is plain text.
pub(super) fn formatted(answer: &str) -> Option<String> {
    static MARKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?i)<(?:{})(?:\s[^>]*)?/?>", KEPT.join("|"))).expect("a pattern that is tested"));
    let answer = answer.trim();
    let answer = answer.strip_prefix("```html").map_or(answer, |inner| inner.trim_end_matches("```")).trim();
    let clean = || ammonia::Builder::empty().tags(HashSet::from(KEPT)).clean_content_tags(HashSet::from(["script", "style"])).clean(answer).to_string();
    MARKED.is_match(answer).then(clean)
}

/// The words of an answer that `formatted` gave, a line for each paragraph, entry and row.
pub(super) fn plain(html: &str) -> String {
    static LINE_ENDS: LazyLock<Regex> = LazyLock::new(|| Regex::new("</(?:li|tr|h[1-4])>").expect("a pattern that is tested"));
    static CELL_ENDS: LazyLock<Regex> = LazyLock::new(|| Regex::new("</t[hd]>\\s*<t([hd])>").expect("a pattern that is tested"));
    let html = CELL_ENDS.replace_all(html, " | ");
    let html = LINE_ENDS.replace_all(&html, "<br>").replace("<li>", "- ");
    let text = html_to_text(&html);
    text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_tables_and_emphasis_are_kept() {
        let html = "<h3>Paid</h3><p>In <strong>May</strong>:</p><ul><li>Rent [1]</li></ul><table><tbody><tr><th>When</th></tr><tr><td>3 May</td></tr></tbody></table>";
        assert_eq!(formatted(html).as_deref(), Some(html));
        assert_eq!(formatted(&format!("```html\n{html}\n```")).as_deref(), Some(html));
    }

    #[test]
    fn nothing_active_nothing_remote_and_no_link_is_kept() {
        let html = r#"<p onclick="x()" style="position:fixed">Pay <a href="https://bad.example">here</a><img src="https://bad.example/p.png"></p><script>x()</script><style>p{}</style><iframe src="https://bad.example"></iframe><form><input></form>"#;
        assert_eq!(formatted(html).as_deref(), Some("<p>Pay here</p>"));
    }

    #[test]
    fn plain_text_is_none_of_it() {
        for text in ["Due Friday. [1]", "a < b and c > d", "From Omar <omar@mail.example>.", ""] {
            assert_eq!(formatted(text), None, "{text}");
        }
    }

    #[test]
    fn its_words_stand_on_lines_of_their_own() {
        let html = "<h3>Paid</h3><p>Rent &amp; <b>power</b>. [1]</p><ul><li>May</li><li>June [2]</li></ul><table><tbody><tr><th>When</th><th>CHF</th></tr><tr><td>3 May</td><td>900</td></tr></tbody></table>";
        assert_eq!(plain(html), "Paid\nRent & power. [1]\n- May\n- June [2]\nWhen | CHF\n3 May | 900");
    }
}
