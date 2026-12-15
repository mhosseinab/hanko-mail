//! Attribute values the sanitiser rewrites or drops.

/// An inline style without `position`. Comments are removed first, and declarations
/// whose name is not plain letters and dashes (CSS escapes such as `p\osition`) are dropped.
pub fn without_positioning(style: &str) -> String {
    let mut text = String::with_capacity(style.len());
    let mut rest = style;
    while let Some(start) = rest.find("/*") {
        text.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .find("*/")
            .map_or("", |end| &rest[start + 2 + end + 2..]);
    }
    text.push_str(rest);
    text.split(';')
        .filter(|declaration| {
            let name = declaration
                .split(':')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            name.is_empty()
                || (name.chars().all(|c| c.is_ascii_lowercase() || c == '-') && name != "position")
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// The value, unless it is a `data:` URL other than a picture in an `<img src>`: a link or
/// frame to a `data:` page could pass for a real site.
pub fn kept_url<'a>(element: &str, attribute: &str, value: &'a str) -> Option<&'a str> {
    let data = value.trim_start().get(..5).is_some_and(|s| s.eq_ignore_ascii_case("data:"));
    (!data || (element == "img" && attribute == "src" && is_picture_data(value))).then_some(value)
}

/// A picture written into the mail as a `data:` URL: a common picture type, base64.
/// It makes no network request, so it shows as Outlook and Apple Mail show it.
fn is_picture_data(url: &str) -> bool {
    ["png", "jpeg", "jpg", "gif", "webp"]
        .iter()
        .any(|kind| url.starts_with(&format!("data:image/{kind};base64,")))
}
