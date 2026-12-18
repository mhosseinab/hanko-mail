//! A file is a document in its own right. Never check a value against another
//! file, or against the covering message. Only read through the masked window.
use super::{collect, find, types, BTreeSet, Basis, Period, Mask, Window, Result, json, Value, evidence};
use super::super::{hide, text, MOST};

pub(super) struct Documents {
    pub batches: Vec<collect::Batch>,
    pub opened: Vec<(i64, i64)>,
    pub missing: BTreeSet<i64>,
    pub done: usize,
}

pub(super) fn read(w: &Window, m: &mut Mask, files: bool, ids: &[i64]) -> Result<Documents> {
    let (body, _, _) = collect::batch(w, m, false, ids)?;
    let done = body.done;
    let mut docs = Documents { batches: vec![body], opened: Vec::new(), missing: BTreeSet::new(), done };
    if !files { return Ok(docs) }
    let list = ids[..done].iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let messages = find(w, m, &format!("SELECT id, attachments FROM mail WHERE id IN ({list}) AND attachments IS NOT NULL"), done)?;
    for row in messages.rows {
        let types::Value::Integer(id) = row[0] else { continue };
        let sql = format!("SELECT document, part, name, text, complete FROM files WHERE message = {id} ORDER BY document, part");
        let parts = find(w, m, &sql, 128)?;
        if parts.total > parts.rows.len() || w.met().held.contains(&id) {
            docs.missing.insert(id);
            continue;
        }
        let mut pdfs = 0;
        for pages in parts.rows.chunk_by(|a, b| a[0] == b[0]) {
            let first = &pages[0];
            let types::Value::Integer(part) = first[1] else { continue };
            let name = text(&first[2]);
            pdfs += usize::from(name.to_lowercase().ends_with(".pdf"));
            if first[4] != types::Value::Integer(1) {
                docs.missing.insert(id);
                continue;
            }
            let body = pages.iter().map(|page| text(&page[3])).collect::<Vec<_>>().join("\n");
            let hidden = hide(m, &[name, body]);
            let [name, body] = hidden.as_slice() else { docs.missing.insert(id); continue };
            let line = json!({"message":id,"attachment":name,"text":body}).to_string();
            if line.chars().count() > MOST || body.trim().is_empty() {
                docs.missing.insert(id);
                continue;
            }
            docs.opened.push((id,part));
            docs.batches.push(collect::Batch { partial: Vec::new(), texts: vec![(id,body.clone())], sent: line, done: 1 });
        }
        if pdfs < text(&row[1]).to_lowercase().matches(".pdf").count() {
            docs.missing.insert(id);
        }
    }
    Ok(docs)
}

/// Other-basis dates near a period boundary can corroborate an entry. They
/// cannot put it into the period. Never substitute the delivery date.
pub(super) fn basis(text: &str, requested: Basis) -> Basis {
    if evidence::dates(text, requested).next().is_some() { return requested }
    match requested {
        Basis::Payment => Basis::Invoice,
        Basis::Invoice => Basis::Payment,
    }
}

pub(super) fn select_dates(batch: &mut collect::Batch, p: Period, review: &mut BTreeSet<i64>, mask: &Mask) {
    let mut sent = String::new();
    let mut lines = batch.sent.lines();
    batch.texts.retain_mut(|(id, text)| {
        let Some(line) = lines.next() else { return false };
        if batch.partial.contains(id) {
            return false;
        }
        let masked = text.split_whitespace().collect::<Vec<_>>().join(" ");
        *text = evidence::restore_months(&masked, mask);
        let kind = basis(text, p.basis);
        let all: BTreeSet<_> = evidence::dates(text, kind).collect();
        if all.is_empty() { return false }
        let margin = if kind == p.basis { 0 } else { 45 };
        let eligible: Vec<_> = all.iter().filter(|d| (**d - p.start).num_days() >= -margin && (**d - p.end).num_days() <= margin)
            .map(ToString::to_string).collect();
        if eligible.is_empty() {
            review.remove(id);
            return false;
        }
        let Ok(Value::Object(mut doc)) = serde_json::from_str(line) else { return false };
        doc.remove("date");
        let dates = if *text == masked { json!(eligible) } else { json!(["local"]) };
        doc.insert("basis".into(), json!(kind.title()));
        doc.insert("eligible_dates".into(), dates);
        doc.insert("labelled_totals".into(), json!(evidence::totals(&masked)));
        sent += &Value::Object(doc).to_string();
        sent.push('\n');
        true
    });
    batch.sent = sent;
}
