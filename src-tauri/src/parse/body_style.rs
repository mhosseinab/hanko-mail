//! The look a mail sets on `<body>`: its font, colour and width. The sanitiser drops the
//! `<body>` tag, so this style is carried onto a wrapper around the content instead.

use std::borrow::Cow;
use std::sync::OnceLock;

use regex::Regex;

fn body_tag() -> &'static Regex {
    static BODY: OnceLock<Regex> = OnceLock::new();
    BODY.get_or_init(|| {
        Regex::new(r#"(?is)<body\b[^>]*?\bstyle\s*=\s*(?:"([^"]*)"|'([^']*)')[^>]*>"#).unwrap()
    })
}

/// The mail with a `<div>` carrying the body's style opened right after `<body>`, for the
/// sanitiser to clean like any other element (the parser closes it at the end of the body).
pub fn with_body_style(html: &str) -> Cow<'_, str> {
    let Some(caps) = body_tag().captures(html) else {
        return Cow::Borrowed(html);
    };
    let style = caps.get(1).or(caps.get(2)).map_or("", |m| m.as_str());
    let end = caps.get(0).unwrap().end();
    Cow::Owned(format!(
        "{}<div style=\"{}\">{}",
        &html[..end],
        style.replace('"', "&quot;"),
        &html[end..]
    ))
}

#[cfg(test)]
mod tests {
    use super::super::sanitize_html;

    #[test]
    fn the_style_on_body_wraps_the_content() {
        let html = r#"<html><head></head><body style="font-family: Arial, sans-serif; font-size: 15px; color: #1a1a1a; max-width: 560px;"><p>Hi</p><p>Bye</p></body></html>"#;
        assert_eq!(
            sanitize_html(html),
            r#"<div style="font-family: Arial, sans-serif; font-size: 15px; color: #1a1a1a; max-width: 560px;"><p>Hi</p><p>Bye</p></div>"#
        );
    }

    #[test]
    fn a_body_style_loses_its_positioning_and_cannot_break_out() {
        let html = r#"<body style='position:fixed;color:red' onload="x()"><p>Hi</p></body>"#;
        assert_eq!(
            sanitize_html(html),
            r#"<div style="color:red"><p>Hi</p></div>"#
        );
    }

    #[test]
    fn a_body_without_style_adds_nothing() {
        assert_eq!(
            sanitize_html("<body bgcolor=\"#fff\"><p>Hi</p></body>"),
            "<p>Hi</p>"
        );
    }
}
