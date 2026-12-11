//! Text a mail hides with a class rule in its `<style>`, such as the preheader shown only
//! as the inbox preview. The sanitiser drops `<style>` and `class`, which would reveal it.

use std::collections::HashSet;

/// The class an element keeps when the mail's style sheet hides it; the reading frame hides it too.
pub const HIDDEN_CLASS: &str = "hanko-hidden";

/// The classes the mail's `<style>` blocks hide with `display: none`, outside `@media` and
/// other at-rules, from selectors of one class (`.preheader` or `span.preheader`).
pub fn hidden_classes(html: &str) -> HashSet<String> {
    let lower = html.to_ascii_lowercase();
    let mut classes = HashSet::new();
    let mut rest = 0;
    while let Some(open) = lower[rest..].find("<style") {
        let from = rest + open;
        let Some(body) = lower[from..].find('>').map(|end| from + end + 1) else {
            break;
        };
        let end = lower[body..]
            .find("</style")
            .map_or(html.len(), |end| body + end);
        add_hidden(&without_comments(&html[body..end]), &mut classes);
        rest = end;
    }
    classes
}

/// The class attribute to keep: the hidden marker when any of its classes is hidden.
pub fn class_attribute(value: &str, hidden: &HashSet<String>) -> Option<&'static str> {
    value
        .split_whitespace()
        .any(|class| hidden.contains(class))
        .then_some(HIDDEN_CLASS)
}

fn without_comments(css: &str) -> String {
    let mut text = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        text.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .find("*/")
            .map_or("", |end| &rest[start + 2 + end + 2..]);
    }
    text + rest
}

fn add_hidden(css: &str, classes: &mut HashSet<String>) {
    let (mut depth, mut in_at_rule, mut start, mut selectors) = (0usize, false, 0, "");
    for (i, c) in css.char_indices() {
        if c == '{' {
            selectors = &css[start..i];
            if depth == 0 {
                in_at_rule = selectors.trim_start().starts_with('@');
            }
            depth += 1;
        } else if c == '}' {
            depth = depth.saturating_sub(1);
            if depth == 0 && !in_at_rule && hides(&css[start..i]) {
                classes.extend(selectors.split(',').filter_map(single_class));
            }
        } else {
            continue;
        }
        start = i + 1;
    }
}

fn hides(declarations: &str) -> bool {
    let compact: String = declarations
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    compact.to_ascii_lowercase().contains("display:none")
}

fn single_class(selector: &str) -> Option<String> {
    let selector = selector.trim();
    let (_, class) = selector.split_once('.')?;
    let tag = &selector[..selector.len() - class.len() - 1];
    let word = |s: &str, extra: &[char]| {
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(&c))
    };
    (word(tag, &[]) && !class.is_empty() && word(class, &['-', '_'])).then(|| class.to_string())
}

#[cfg(test)]
mod tests {
    use crate::parse::sanitize_html;

    #[test]
    fn a_class_hidden_by_the_style_sheet_stays_hidden() {
        let clean = sanitize_html(
            "<style>/* x */ .preheader, span.pre { display: none !important; } .lead{color:red}\
             @media (max-width:600px){ .desktop{display:none} }</style>\
             <span class=\"preheader x\">Preheader</span><p class=\"lead\">Hello</p><div class=\"desktop\">Wide</div>",
        );
        assert!(
            clean.contains(r#"<span class="hanko-hidden">Preheader</span>"#),
            "{clean}"
        );
        assert!(clean.contains("<p>Hello</p>"), "{clean}");
        assert!(clean.contains("<div>Wide</div>"), "{clean}");
    }
}
