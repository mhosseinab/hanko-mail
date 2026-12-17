//! A message's HTML as the model sees it for a translation: its tags without their attributes,
//! each tag that had some numbered, and its text. No link, picture, style or address in an
//! attribute leaves the computer; the numbered tags are put back from the message itself.

use std::sync::LazyLock;

use regex::Regex;

use super::text::clip;
use crate::guard;

/// Tags that start a new line of text, as `guard::trim` reads lines.
const BLOCKS: [&str; 26] = ["address", "article", "blockquote", "br", "center", "dd", "div", "dl", "dt", "footer", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hr", "li", "ol", "p", "pre", "section", "table", "td", "th"];

/// What goes to the model, and the tags taken out of it, in the order of their numbers.
pub(super) struct Skeleton {
    pub text: String,
    pub tags: Vec<String>,
    /// True when the message was longer than what went.
    pub partly: bool,
}

/// A piece of HTML: a run of text, or one tag as it was written.
enum Piece<'a> {
    Text(&'a str),
    Tag(&'a str),
}

/// What a tag is, read from how it was written. None for a comment or a doctype.
struct Tag {
    name: String,
    closing: bool,
    attributes: bool,
}

/// The pieces of some HTML. A `<` that starts no tag is text; a `>` inside quotes does not end one.
fn pieces(html: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let (mut at, mut text_from) = (0, 0);
    while let Some(found) = html[at..].find('<') {
        let start = at + found;
        let starts_tag = html[start + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!');
        let end = starts_tag.then(|| tag_end(&html[start..])).flatten();
        let Some(end) = end else {
            at = start + 1;
            continue;
        };
        if text_from < start {
            out.push(Piece::Text(&html[text_from..start]));
        }
        out.push(Piece::Tag(&html[start..start + end]));
        (at, text_from) = (start + end, start + end);
    }
    if text_from < html.len() {
        out.push(Piece::Text(&html[text_from..]));
    }
    out
}

/// Where a tag that starts the text ends, after its `>`.
fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in tag.char_indices() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(i + 1),
            _ => {}
        }
    }
    None
}

fn tag(raw: &str) -> Option<Tag> {
    let inner = raw.trim_start_matches('<').trim_end_matches('>');
    let closing = inner.starts_with('/');
    let inner = inner.trim_start_matches('/');
    let name: String = inner.chars().take_while(char::is_ascii_alphanumeric).collect();
    if name.is_empty() {
        return None;
    }
    let attributes = !inner[name.len()..].trim().trim_end_matches('/').trim().is_empty();
    Some(Tag { name: name.to_ascii_lowercase(), closing, attributes })
}

/// The text of some HTML as a reader sees it, on one line.
fn words(text: &str) -> String {
    let text = text.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The sender's part of the message (as `guard::trim` keeps it), up to `chars` characters and `bytes` bytes.
pub(super) fn skeleton(html: &str, chars: usize, bytes: usize) -> Skeleton {
    let mut all = pieces(html);
    // Quoted earlier messages are cut, as a quote header cuts the text.
    if let Some(quote) = all.iter().position(|p| matches!(p, Piece::Tag(t) if tag(t).is_some_and(|t| t.name == "blockquote" && !t.closing))) {
        all.truncate(quote);
    }
    let (lines, line_of) = lines(&all);
    let (dropped, cut) = left_out(&lines);
    let mut out = Skeleton { text: String::new(), tags: Vec::new(), partly: false };
    let mut used = 0;
    for (i, piece) in all.iter().enumerate() {
        let line = line_of[i];
        if line.is_some_and(|line| line >= cut) {
            break;
        }
        let next = match *piece {
            Piece::Text(_) if line.is_some_and(|line| dropped[line]) => continue,
            Piece::Text(text) => text.to_string(),
            Piece::Tag(raw) => match tag(raw) {
                None => continue,
                Some(Tag { name, closing: true, .. }) => format!("</{name}>"),
                Some(Tag { name, attributes: false, .. }) => format!("<{name}>"),
                Some(Tag { name, .. }) => {
                    out.tags.push(raw.to_string());
                    format!("<{name} i={}>", out.tags.len() - 1)
                }
            },
        };
        let (left_chars, left_bytes) = (chars - used, bytes - out.text.len());
        if next.chars().count() > left_chars || next.len() > left_bytes {
            if let Piece::Text(_) = piece {
                out.text.push_str(whole_entities(&clip(&next, left_chars, left_bytes)));
            }
            out.partly = true;
            break;
        }
        used += next.chars().count();
        out.text.push_str(&next);
    }
    out
}

/// The lines of text, and for each piece the line its words stand on (None for tags and blanks).
fn lines(all: &[Piece]) -> (Vec<String>, Vec<Option<usize>>) {
    let (mut lines, mut line_of, mut current) = (Vec::new(), Vec::new(), String::new());
    for piece in all {
        match piece {
            Piece::Text(text) if !words(text).is_empty() => {
                current.push(' ');
                current.push_str(text);
                line_of.push(Some(lines.len()));
            }
            Piece::Tag(raw) if tag(raw).is_some_and(|t| BLOCKS.contains(&t.name.as_str())) => {
                if !words(&current).is_empty() {
                    lines.push(words(&current));
                }
                current.clear();
                line_of.push(None);
            }
            _ => line_of.push(None),
        }
    }
    if !words(&current).is_empty() {
        lines.push(words(&current));
    }
    (lines, line_of)
}

/// Which lines `guard::trim` leaves out in the middle (quoted lines), and the first line of what
/// it cuts off at the end (history and signature).
fn left_out(lines: &[String]) -> (Vec<bool>, usize) {
    let trimmed = guard::trim(&lines.join("\n"));
    let mut kept = trimmed.lines().filter(|line| !line.is_empty()).peekable();
    let mut dropped = vec![false; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        match kept.peek() {
            None => return (dropped, i),
            Some(next) if *next == line.trim_end() => _ = kept.next(),
            Some(_) => dropped[i] = true,
        }
    }
    (dropped, lines.len())
}

/// Text cut short without half of a `&amp;` at its end.
fn whole_entities(text: &str) -> &str {
    match text.rfind('&') {
        Some(at) if !text[at..].contains(';') => &text[..at],
        _ => text,
    }
}

/// The translated HTML with the message's own tags put back, cleaned as mail is. None when the
/// answer has no tags: the model wrote plain text.
pub(super) fn rebuild(answer: &str, tags: &[String]) -> Option<String> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\si\s*=\s*["']?(\d+)"#).expect("a pattern that is tested"));
    let answer = answer.trim();
    let answer = answer.strip_prefix("```html").map_or(answer, |inner| inner.trim_end_matches("```")).trim();
    let all = pieces(answer);
    if !all.iter().any(|p| matches!(p, Piece::Tag(t) if tag(t).is_some())) {
        return None;
    }
    let mut out = String::new();
    for piece in all {
        match piece {
            Piece::Text(text) => out.push_str(text),
            Piece::Tag(raw) => match tag(raw) {
                None => {}
                Some(Tag { name, closing: true, .. }) => out.push_str(&format!("</{name}>")),
                Some(Tag { name, .. }) => {
                    let number = NUMBER.captures(raw).and_then(|c| c[1].parse::<usize>().ok());
                    let own = number.and_then(|n| tags.get(n)).filter(|own| tag(own).is_some_and(|t| t.name == name));
                    out.push_str(&own.cloned().unwrap_or_else(|| format!("<{name}>")));
                }
            },
        }
    }
    Some(crate::parse::sanitize_html(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(html: &str) -> Skeleton {
        skeleton(html, 12_000, 18_000)
    }

    #[test]
    fn no_attribute_goes_and_each_tag_that_had_some_is_numbered() {
        let html = r#"<p style="color:red">Pay <a href="https://track.example/u?id=7" rel="noopener noreferrer">here</a> by <b>Friday</b>.</p><img src="data:image/png;base64,AAAA" alt="logo"><p>Lena</p>"#;
        let sent = whole(html);
        assert_eq!(sent.text, "<p i=0>Pay <a i=1>here</a> by <b>Friday</b>.</p><img i=2><p>Lena</p>");
        assert_eq!(sent.tags, [r#"<p style="color:red">"#, r#"<a href="https://track.example/u?id=7" rel="noopener noreferrer">"#, r#"<img src="data:image/png;base64,AAAA" alt="logo">"#]);
        assert!(!sent.partly);
    }

    #[test]
    fn a_quote_mark_inside_an_attribute_does_not_end_the_tag() {
        let sent = whole(r#"<p title="a > b">Hi</p>"#);
        assert_eq!(sent.text, "<p i=0>Hi</p>");
    }

    #[test]
    fn quoted_history_quoted_lines_and_the_signature_stay_behind() {
        let html = "<div>Hello Katy,</div><div>&gt; you asked about the boat</div><div>See you on Friday.</div><div>Best regards,</div><div>Lena Vogt<br>+41 79 555 01 23</div><div class=\"gmail_quote\"><div>On Mon, 7 Dec 2026 Omar Haddad wrote:</div><blockquote><div>Old news</div></blockquote></div>";
        let sent = whole(html);
        assert!(sent.text.starts_with("<div>Hello Katy,</div><div></div><div>See you on Friday.</div><div>Best regards,</div>"), "{}", sent.text);
        for gone in ["you asked", "Lena Vogt", "+41", "wrote", "Old news"] {
            assert!(!sent.text.contains(gone), "{gone} in {}", sent.text);
        }
    }

    #[test]
    fn a_long_message_goes_in_part_and_says_so() {
        let html = "<p>Ein langer Satz &amp; mehr über das Boot.</p>".repeat(1000);
        let sent = skeleton(&html, 2_000, 3_000);
        assert!(sent.partly);
        assert!(sent.text.chars().count() <= 2_000 && html.starts_with(&sent.text), "{}", sent.text.len());
        assert!(!sent.text.ends_with("&amp") && !sent.text.ends_with('&'));
    }

    #[test]
    fn the_message_s_own_tags_come_back_by_their_numbers() {
        let tags = [r#"<p style="color:red">"#.to_string(), r#"<a href="https://shop.example/pay" rel="noopener noreferrer">"#.to_string()];
        let answer = "<p i=0>Zahlen Sie <a i=\"1\">hier</a> bis <b>Freitag</b>.</p>";
        assert_eq!(rebuild(answer, &tags).as_deref(), Some(r#"<p style="color:red">Zahlen Sie <a href="https://shop.example/pay" rel="noopener noreferrer">hier</a> bis <b>Freitag</b>.</p>"#));
    }

    #[test]
    fn what_the_model_adds_to_a_tag_is_not_kept() {
        let tags = [r#"<a href="https://shop.example/pay" rel="noopener noreferrer">"#.to_string()];
        // A number on a tag of another name, a number that was never given, and attributes of the model's own.
        let answer = r#"<p i=0>Eins</p><a i=7 href="https://bad.example">zwei</a><img src="https://bad.example/p.png" onerror="x()"><script>x()</script><b onclick="x()">drei</b>"#;
        let rebuilt = rebuild(answer, &tags).unwrap();
        assert_eq!(rebuilt, r#"<p>Eins</p><a rel="noopener noreferrer">zwei</a><img><b>drei</b>"#);
    }

    #[test]
    fn a_plain_answer_is_none_and_a_fenced_one_is_read() {
        assert_eq!(rebuild("Zahlen Sie bis Freitag. a < b", &[]), None);
        assert_eq!(rebuild("```html\n<p>Hallo</p>\n```", &[]).as_deref(), Some("<p>Hallo</p>"));
        assert_eq!(rebuild("<p>a < b &amp; c</p>", &[]).as_deref(), Some("<p>a &lt; b &amp; c</p>"));
    }

    #[test]
    fn an_address_written_in_angle_brackets_stays_text_both_ways() {
        let sent = whole("<p>Write to Lena &lt;lena@vogt.example&gt; &amp; Omar.</p>");
        assert_eq!(sent.text, "<p>Write to Lena &lt;lena@vogt.example&gt; &amp; Omar.</p>");
        assert_eq!(rebuild(&sent.text, &sent.tags).as_deref(), Some("<p>Write to Lena &lt;lena@vogt.example&gt; &amp; Omar.</p>"));
    }
}
