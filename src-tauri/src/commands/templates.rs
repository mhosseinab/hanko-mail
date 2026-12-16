//! The template commands. A template's HTML is cleaned like a signature's, because it is
//! sent as mail; fill-ins are <mark> elements, which cleaning keeps.

use tauri::State;

use crate::db::{self, Template};
use crate::error::{Error, Result};
use crate::parse;
use crate::state::AppState;

#[tauri::command]
pub async fn list_templates(state: State<'_, AppState>) -> Result<Vec<Template>> {
    state.read(db::list_templates).await
}

#[tauri::command]
pub async fn save_template(state: State<'_, AppState>, template: Template) -> Result<i64> {
    let clean = cleaned(template)?;
    state.write(move |conn| db::save_template(conn, &clean)).await
}

#[tauri::command]
pub async fn delete_template(state: State<'_, AppState>, id: i64) -> Result<()> {
    state.write(move |conn| db::delete_template(conn, id)).await
}

/// A template as stored: named, its subject on one line, its HTML cleaned.
fn cleaned(t: Template) -> Result<Template> {
    let name = t.name.trim().to_string();
    if name.is_empty() {
        return Err(Error("Give the template a name.".into()));
    }
    let subject = t.subject.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(Template { name, subject, html: parse::sanitize_html(&t.html), ..t })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_is_cleaned_and_keeps_its_fill_ins() {
        let t = Template {
            id: 0,
            name: "  Weekly status ".into(),
            subject: " Status\n update ".into(),
            html: r#"<p onclick="x()">Hi <mark>name</mark></p><script>alert(1)</script>"#.into(),
        };
        let c = cleaned(t).unwrap();
        assert_eq!(c.name, "Weekly status");
        assert_eq!(c.subject, "Status update");
        assert!(c.html.contains(r#"<mark>name</mark>"#), "{}", c.html);
        assert!(!c.html.contains("onclick") && !c.html.contains("script"), "{}", c.html);
    }

    #[test]
    fn a_template_needs_a_name() {
        let t = Template { id: 0, name: " ".into(), subject: String::new(), html: String::new() };
        assert!(cleaned(t).is_err());
    }
}
