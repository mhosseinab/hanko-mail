//! Test real image input on the configured endpoint with no mail. A provider
//! which silently discards images must also fail the check.
use base64::{engine::general_purpose::STANDARD, Engine};

use super::{agent, run::Line};
use crate::error::Result;

const CHECK: &str = "Read the invoice number from this sample invoice. Return only its six digits, including any leading zeroes.";

/// None when declined. A rejected request, unreadable response or failed
/// check leaves all private images on the device.
pub(super) async fn probe(line: &Line<'_>) -> Result<Option<bool>> {
    let mut random = [0u8; 6];
    if getrandom::fill(&mut random).is_err() { return Ok(Some(false)) }
    let code: String = random.iter().map(|b| char::from(b'0' + b % 10)).collect();
    check(line, &code).await
}

async fn check(line: &Line<'_>, code: &str) -> Result<Option<bool>> {
    #[cfg(not(test))]
    let image = line.state.files.draw(std::sync::Arc::new(sample(code)), 1, 1040).await
        .ok().and_then(|r| r.ok()).filter(|page| !page.png.is_empty()).map(|page| STANDARD.encode(page.png));
    #[cfg(test)]
    let image = digits(code);
    let Some(image) = image else { return Ok(Some(false)) };
    let pictures = [image];
    if !line.scan_review("probe", CHECK, &pictures).await? { return Ok(None) }
    let answer = agent::images(line, "Test image support", CHECK, &pictures).await;
    line.stop.or(async { Ok(Some(answer.is_ok_and(|s| s.trim() == code))) }).await
}

/// A made-up invoice in the same print and page format as a real document.
/// Only the six randomly chosen digits vary. No mailbox data goes into it.
fn sample(code: &str) -> Vec<u8> {
    let content = format!("BT /F1 23 Tf 40 700 Td (Test invoice) Tj 0 -45 Td (Invoice number INV-{code}) Tj 0 -45 Td (Amount paid EUR 145.00) Tj ET");
    let stream = format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len());
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 5 0 R /Resources << /Font << /F1 4 0 R >> >> >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        &stream,
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut table = String::from("xref\n0 6\n0000000000 65535 f \n");
    for (i, body) in objects.iter().enumerate() {
        table.push_str(&format!("{:010} 00000 n \n", pdf.len()));
        pdf.push_str(&format!("{} 0 obj\n{body}\nendobj\n", i + 1));
    }
    let at = pdf.len();
    format!("{pdf}{table}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n").into_bytes()
}

// The unit-test executable has no child-process entry point. Render only
// this generated fixture here. Attachments always use the isolated reader.
#[cfg(test)]
fn digits(code: &str) -> Option<String> {
    let page = crate::extract::draw_test_page(sample(code), 1, 1040).ok()?;
    (!page.png.is_empty()).then(|| STANDARD.encode(page.png))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{answer::Told, evaluation::empty, fake_model::{line, model, Says}};
    use crate::state::AppState;

    #[tokio::test]
    async fn image_support_requires_reading_the_actual_pixels_and_the_log_excludes_them() {
        let state = AppState::new(empty());
        let (server, got) = model(|n, _| match n {
            0 => Says::Text("951703".into()),
            1 => Says::Text("yes".into()),
            _ => Says::Refuses("text only"),
        }).await;
        let tell = |event| if let Told::Review(r) = event {
            assert_eq!(r.scan.as_ref().unwrap().stage, "probe");
            state.ai_calls.decide_scan(&r.token, r.number, true);
        };
        let line = line(&state, &server, "vision").telling(&tell);
        for expected in [true,false,false] {
            assert_eq!(check(&line, "951703").await.unwrap(), Some(expected));
        }
        let picture = digits("951703").unwrap();
        let body = got.bodies.lock().unwrap()[0].to_string();
        assert!(body.contains(&format!("data:image/png;base64,{picture}")));
        assert!(!got.texts()[0].contains("951703"));
        let (_, text) = crate::db::ai_request_text(&state.conn(), 1).unwrap().unwrap();
        assert!(!text.contains(&picture));
    }

    #[tokio::test]
    async fn allowing_all_text_requests_cannot_send_even_the_test_image() {
        let state = AppState::new(empty());
        let (server, got) = model(|_, _| Says::Text("111111".into())).await;
        let tell = |event| if let Told::Review(r) = event {
            state.ai_calls.decide_scan(&r.token, r.number, false);
        };
        let line = line(&state, &server, "vision").telling(&tell);
        state.ai_calls.allow("vision", None);
        assert_eq!(probe(&line).await.unwrap(), None);
        assert!(got.texts().is_empty());
    }
}
